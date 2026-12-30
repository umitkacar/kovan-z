#!/usr/bin/env bash
# Requires bash, jq, tmux and a built Kovan binary. Run from the project root.
# A server dies with agents in it. Recovery says who sat where and how to get each one back, starts nothing and types nothing.
set -euo pipefail
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE KOVAN_CHECKPOINTS KOVAN_LANGUAGE
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 64 ]]; then base=/tmp; fi
root=$(mktemp -d "$base/kv-res.XXXXXX")
root=$(cd "$root" && pwd -P)
export HOME="$root" XDG_STATE_HOME="$root/state" SHELL=/bin/bash TERM=xterm-256color XDG_RUNTIME_DIR="$root"
sock="$root/s"
state="$root/state/kovan"
trap 'if [[ -S $sock ]]; then for s in team guest fresh first second third plain other; do tmux -S "$sock" kill-session -t "=$s" 2>/dev/null || true; done; fi' EXIT
trap 'echo "resume offer: stopped at line $LINENO" >&2' ERR
fail() {
    echo "resume offer: $*" >&2
    exit 1
}
# Programs with the names of the agents: whoever starts one leaves a trace.
mkdir -p "$root/bin" "$root/api" "$root/both" "$root/in fra \$(touch x)" "$root/gone"
for agent in claude codex; do
    printf '#!/bin/sh\necho %s >> "%s/started"\nexec /bin/cat\n' "$agent" "$root" > "$root/bin/$agent"
    chmod 0755 "$root/bin/$agent"
done
export PATH="$root/bin:$PATH"

# What stands in for an agent here is a program that is no shell and no pager, with the label that `kovan launch` sets.
work=(python3 -c 'import time; time.sleep(600)')
tmux -S "$sock" -f /dev/null new-session -d -s team -n api -x 160 -y 40 -c "$root/api" "${work[@]}"
tmux -S "$sock" split-window -d -h -t '=team:0' -c "$root/api" "${work[@]}"
tmux -S "$sock" new-window -d -t '=team:3' -n infra -c "$root/in fra \$(touch x)" "${work[@]}"
tmux -S "$sock" new-window -d -t '=team:4' -n old -c "$root/gone" "${work[@]}"
tmux -S "$sock" new-window -d -t '=team:5' -n ended -c "$root/api" /bin/sh
tmux -S "$sock" new-window -d -t '=team:6' -n both -c "$root/both" "${work[@]}"
# Another session, without a sidebar and so without a checkpoint, has a claude in the folder of the last one.
tmux -S "$sock" new-session -d -s guest -c "$root/both" "${work[@]}"
tmux -S "$sock" set-option -pt '=guest:' @kovan-agent claude
# Neither a codex beside a claude nor one window that two sessions show makes two of a kind.
other=$(tmux -S "$sock" new-window -d -P -F '#{pane_id}' -t '=guest:' -c "$root/gone" "${work[@]}")
tmux -S "$sock" set-option -pt "$other" @kovan-agent codex
tmux -S "$sock" link-window -d -s '=team:3' -t '=guest:9'
"$bin" -S "$sock" -t team open
saved=
for _ in $(seq 100); do
    # The folder comes with the first save.
    saved=$(find "$state" -name 'workspace-v1-auto-*-team.json' 2>/dev/null | head -1) || true
    # The file beside it is written right after it.
    [[ -z $saved || ! -e ${saved%.json}.agents ]] || break
    sleep 0.1
done
[[ -n $saved ]] || fail 'no automatic checkpoint'
[[ $(jq -c '.agents' "${saved%.json}.agents") == '[]' ]] || fail 'an agent is named where none sits'
before=$(cksum < "$saved")

# Agents come without a change of the layout.
panes=()
while read -r pane; do panes+=("$pane"); done < <(tmux -S "$sock" list-panes -s -t '=team:' -F '#{?@kovan-sidebar,,#{pane_id}}' | grep .)
[[ ${#panes[@]} == 6 ]] || fail "expected six work panes: ${panes[*]}"
# The fifth has the label, but its agent has ended and a shell stands there.
for seat in 0:claude 1:claude 2:codex 3:claude 4:claude 5:claude; do
    tmux -S "$sock" set-option -pt "${panes[${seat%%:*}]}" @kovan-agent "${seat#*:}"
done
# What a Claude Code keeps about itself, for the first two panes. The second one has open what a pane of the other session has, too.
one=0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9 two=1b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9
told() { # PANE FOLDER ID
    local pid start
    pid=$(tmux -S "$sock" display-message -p -t "$1" '#{pane_pid}')
    mkdir -p "$root/.claude/sessions" "$root/.claude/projects/${2//[^a-zA-Z0-9]/-}"
    echo '{}' > "$root/.claude/projects/${2//[^a-zA-Z0-9]/-}/$3.jsonl"
    if [[ -r /proc/$pid/stat ]]; then
        start=$(sed 's/.*) //' "/proc/$pid/stat" | cut -d' ' -f20)
    else
        start=$(TZ=UTC LC_ALL=C /bin/ps -o lstart= -p "$pid" | sed 's/ *$//')
    fi
    jq -n --argjson pid "$pid" --arg start "$start" --arg id "$3" --arg cwd "$2" \
        '{pid: $pid, procStart: $start, sessionId: $id, cwd: $cwd, status: "idle"}' > "$root/.claude/sessions/$pid.json"
}
told "${panes[0]}" "$root/api" "$one"
told "${panes[1]}" "$root/api" "$two"
told "$(tmux -S "$sock" display-message -p -t '=guest:0' '#{pane_id}')" "$root/api" "$two"
known="claude --resume $one the conversation that was open here"
for _ in $(seq 400); do
    # All six labels, and not a save in their middle.
    [[ $(jq '.agents | length' "${saved%.json}.agents" 2>/dev/null) != 5 ]] || break
    sleep 0.1
done
[[ $(jq -c '[.agents[] | [.window, .pane, .agent, .alone]]' "${saved%.json}.agents") == \
    '[[0,0,"claude",false],[0,1,"claude",false],[3,0,"codex",true],[4,0,"claude",true],[6,0,"claude",false]]' ]] ||
    fail "$(cat "${saved%.json}.agents" 2>/dev/null || echo 'no file beside the checkpoint')"
[[ $(jq -c 'keys' "${saved%.json}.agents") == '["agents","layout","made","session"]' ]] || fail 'something more is in the file'
[[ $(cksum < "$saved") == "$before" ]] || fail 'the checkpoint itself has changed'
[[ $(jq -r '.agents[] | .conversation // "-"' "${saved%.json}.agents" | tr '\n' ' ') == "$one - - - - " ]] ||
    fail "$(cat "${saved%.json}.agents")"
# An older KOVAN refuses a field that it does not know. The folders are left out: a person can have an agent in the name of one.
rest=$(jq -c 'del(.[].panes[].dir)' "$saved") || fail 'the checkpoint cannot be read'
[[ $rest == *'"panes"'* && ! $rest =~ claude|codex|agent ]] || fail "an older KOVAN could not read this checkpoint: $rest"
echo 'PASS  the agents are noted beside the checkpoint, which stays as it was'

rmdir "$root/gone"
kill -9 "$(tmux -S "$sock" display-message -p '#{pid}')"
name=
for _ in $(seq 50); do
    name=$("$bin" -S "$sock" start --detach fresh 2>&1 | grep -o 'recover-workspace auto-[^ ]*-team ' | cut -d' ' -f2) || true
    [[ -z $name ]] || break
    sleep 0.1
done
[[ -n $name ]] || fail 'the new server names no checkpoint'
"$bin" -S "$sock" recover-workspace "$name" first > "$root/said"
ids=()
while read -r pane; do ids+=("$pane"); done < <(tmux -S "$sock" list-panes -s -t '=first:' -F '#{?@kovan-sidebar,,#{pane_id}}' | grep .)
sed -n '/^Agents that sat here/,$p' "$root/said" > "$root/offer"
cat > "$root/expected" <<E
Agents that sat here. None was started. To get one back, type its line in its pane:
  ${ids[0]}  0:api  $root/api
      $known
  ${ids[1]}  0:api  $root/api
      claude --resume      more than one sat in this folder, choose from its list
  ${ids[2]}  3:infra  $root/in fra \$(touch x)
      codex resume         check the folder, then choose from the list
  ${ids[3]}  4:old  $root/gone
      claude sat here. This pane is not in its folder, and its conversations belong to that folder
  ${ids[5]}  6:both  $root/both
      claude --resume      more than one sat in this folder, choose from its list
E
diff -u "$root/expected" "$root/offer" || fail 'another offer'
sleep 1
[[ ! -e $root/started ]] || fail "an agent was started: $(cat "$root/started")"
for pane in "${ids[@]}"; do
    screen=$(tmux -S "$sock" capture-pane -p -t "$pane")
    [[ $screen != *claude* && $screen != *codex* ]] || fail "something was typed in $pane: $screen"
done
echo 'PASS  each agent is named with its pane, folder and line, nothing is started and nothing is typed'

# A folder was gone, so both files are kept. When it is back, the recovery is whole and both go.
[[ -e $saved && -e ${saved%.json}.agents ]] || fail 'the files are gone although a folder was missing'
# The record of the conversation is gone, as when its time has run out: the number would open nothing.
kept=$root/.claude/projects/${root//[^a-zA-Z0-9]/-}-api/$one.jsonl
mv "$kept" "$root/put-away"
"$bin" -S "$sock" recover-workspace "$name" third > "$root/said"
if grep -qF "$one" "$root/said"; then fail "a conversation that is gone is offered: $(cat "$root/said")"; fi
grep -qF 'claude --resume      its conversation is not there any more, choose from the list' "$root/said" ||
    fail "no word that it is gone: $(cat "$root/said")"
mv "$root/put-away" "$kept"
mkdir "$root/gone"
# Meanwhile somebody has opened the conversation in another session: nobody is asked to open it twice.
told "$(tmux -S "$sock" new-window -d -P -F '#{pane_id}' -t '=fresh:' -c "$root/api" "${work[@]}")" "$root/api" "$one"
"$bin" -S "$sock" recover-workspace "$name" second > "$root/said"
if grep -qF "$one" "$root/said"; then fail "an open conversation is offered a second time: $(cat "$root/said")"; fi
grep -qF 'claude --resume      check the folder, then choose from the list' "$root/said" || fail "$(cat "$root/said")"
[[ ! -e $saved && ! -e ${saved%.json}.agents ]] || fail 'a used checkpoint was kept'

# By hand: noted as well. Without the file, or with the one of another save, recovery is what it was before.
tmux -S "$sock" respawn-pane -k -t '=second:3' "${work[@]}"
tmux -S "$sock" set-option -pt '=second:3' @kovan-agent codex
"$bin" -S "$sock" -t second save-workspace hand > /dev/null
[[ $(jq -r '.agents[0].agent' "$state/workspace-v1-hand.agents") == codex ]] || fail 'a save by hand notes no agent'
tmux -S "$sock" set-option -pt '=second:3' @kovan-task 'Another layout'
"$bin" -S "$sock" -t second save-workspace later > /dev/null
cp -p "$state/workspace-v1-hand.agents" "$state/workspace-v1-later.agents"
"$bin" -S "$sock" recover-workspace later other > "$root/said"
if grep -q 'Agents that sat here' "$root/said"; then fail 'the file of another save was believed'; fi
mv "$state/workspace-v1-hand.agents" "$root/hand.agents"
"$bin" -S "$sock" recover-workspace hand plain > "$root/said"
grep -q '^Restored 5 windows in plain' "$root/said" || fail "$(cat "$root/said")"
if grep -q 'Agents that sat here' "$root/said"; then fail 'an offer out of nothing'; fi
[[ ! -e $root/started ]] || fail "an agent was started: $(cat "$root/started")"
echo 'PASS  the file goes with its checkpoint, and without it a recovery is what it was before'
