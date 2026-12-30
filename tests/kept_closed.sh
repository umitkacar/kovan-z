#!/usr/bin/env bash
# Requires bash, jq, tmux and a built Kovan binary. Run from the project root.
# What a person has closed is not named after a crash, and what was lost is: a shell that a signal has ended, an agent that has gone,
# and whatever was open. It takes a little more than a minute, since a sidebar looks every 30 seconds.
set -euo pipefail
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE KOVAN_CHECKPOINTS KOVAN_LANGUAGE
export KOVAN_LANGUAGE=en
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 64 ]]; then base=/tmp; fi
root=$(mktemp -d "$base/kv-closed.XXXXXX")
root=$(cd "$root" && pwd -P)
export HOME="$root" XDG_STATE_HOME="$root/state" XDG_RUNTIME_DIR="$root/run" TMUX_TMPDIR="$root" SHELL=/bin/sh TERM=xterm-256color
mkdir -p "$root/run" "$root/work"
cd "$root/work"
state="$root/state/kovan"
all='open byhand bycode closed killed agent line'
fail() {
    echo "kept_closed: $*" >&2
    exit 1
}
t() { tmux -N -S "$sock" "$@"; }
trap 'for s in $all gap; do tmux -N -S "${sock:-$root/none}" kill-session -t "=$s" 2>/dev/null || true; done' EXIT
trap 'echo "kept_closed: stopped at line $LINENO" >&2' ERR
work_pane() { t list-panes -s -t "=$1:" -F '#{?@kovan-sidebar,,#{pane_id}}' | grep .; }
saved() { find "$state" -name "workspace-v1-auto-*-$1.json" 2>/dev/null | grep -q .; }

for s in $all; do "$bin" start --detach "$s" > /dev/null 2>&1; done
sock=$("$bin" -L kovan kept --json | jq -r .socket)
[[ $sock == "$root"/* ]] || fail "a server of somebody else: $sock"
until_saved() {
    for _ in $(seq 400); do
        local missing=
        for s in "$@"; do saved "$s" || missing=$s; done
        [[ -n $missing ]] || return 0
        sleep 0.1
    done
    fail "no save of $missing"
}
# shellcheck disable=SC2086
until_saved $all
# A program that carries the name of an agent and is no shell. The next look notes it.
pane=$(work_pane agent)
t respawn-pane -k -t "$pane" "exec python3 -c 'import os, time
while not os.path.exists(\"$root/leave\"): time.sleep(0.1)'"
t set-option -pt "$pane" @kovan-agent claude
for _ in $(seq 400); do
    ! grep -qs '"agent":"claude"' "$state"/workspace-v1-auto-*-agent.agents || break
    sleep 0.1
done
grep -qs '"agent":"claude"' "$state"/workspace-v1-auto-*-agent.agents || fail 'the agent was not noted'

t send-keys -t "$(work_pane byhand)" 'exit' Enter
t send-keys -t "$(work_pane bycode)" 'exit 3' Enter
t send-keys -t "$(work_pane line)" 'exit 255' Enter   # as an ssh ends when its line breaks
t kill-pane -t "$(work_pane closed)"
kill -9 "$(t display-message -p -t "$(work_pane killed)" '#{pane_pid}')"
: > "$root/leave"
for _ in $(seq 400); do
    if ! saved byhand && ! saved bycode && ! saved closed; then break; fi
    sleep 0.1
done
for s in byhand bycode closed; do ! saved "$s" || fail "$s was closed, and its save is still there"; done
for s in open killed agent line; do saved "$s" || fail "the save of $s has gone"; done
[[ $(t show-options -qv -t '=killed:' @kovan-ends) == lost ]] || fail 'nobody has seen the signal'
echo 'PASS  what a person has closed gives its save back; a signal, an agent and an open shell keep theirs'

# The server ends before a sidebar has looked again. One question too many, and no layout is lost.
"$bin" start --detach gap > /dev/null 2>&1
until_saved gap
t send-keys -t "$(work_pane gap)" 'exit' Enter
sleep 0.5
kill -9 "$(t display-message -p '#{pid}')"
for _ in $(seq 50); do
    said=$("$bin" -L kovan kept --json)
    [[ $(jq '.running or any(.sessions[]; .why == "running")' <<<"$said") != false ]] || break
    sleep 0.1
done
[[ $(jq -c '[.without_closed, ([.sessions[] | select(.why == null) | .name] | sort)]' <<<"$said") == '[true,["agent","gap","killed","line","open"]]' ]] ||
    fail "after the crash: $said"
echo 'PASS  after a crash the closed ones are not named, and what nobody could look at any more still is'
