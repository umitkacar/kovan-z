#!/usr/bin/env bash
# An agent whose window was opened with a shell command is an agent, on Linux and on macOS. Stand-ins on a private server.
set -euo pipefail
source "$(dirname "$0")/stand-in.sh"
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
bin=$(realpath "${KOVAN_BIN:-"$PWD/target/debug/kovan"}")
dir=$(mktemp -d "${TMPDIR:-/tmp}/kv-shell.XXXXXX")
export HOME="$dir" SHELL=/bin/sh XDG_RUNTIME_DIR="$dir"
socket="$dir/s"
trap 'if [[ -S $socket ]]; then tmux -S "$socket" kill-session -t "=behind" 2>/dev/null || true; fi' EXIT

mkdir "$dir/bin"
stand_in "$dir/bin/claude" "$dir/bin/codex" "$dir/bin/helper"
# It says that it is there, and waits.
cat > "$dir/wait.sh" <<'E2'
: > "$1"
while IFS= read -r _; do :; done
E2
tmux -S "$socket" -f /dev/null new-session -d -s behind -n first -x 100 -y 30 /bin/sh
open() { # WINDOW SHELL PROGRAM: more commands follow, so the shell stays and the program is its child
    tmux -S "$socket" new-window -d -t behind: -n "$1" "$2" -c "'$dir/bin/$3' '$dir/wait.sh' '$dir/$1.up'; sleep 60"
    for _ in {1..200}; do [[ -e $dir/$1.up ]] && return 0; sleep 0.02; done
    fail "$1 did not start"
}
agent() { "$bin" -S "$socket" snapshot --names | jq -r --arg w "$1" '.panes[] | select(.window | endswith(" " + $w)) | .agent'; }
is() { # WINDOW AGENT
    local seen=""
    for _ in {1..40}; do seen=$(agent "$1"); [[ $seen == "$2" ]] && return 0; sleep 0.05; done
    fail "$1: '$seen' and not '$2'"
}
for shell in sh bash zsh dash; do
    path=$(PATH=/bin:/usr/bin command -v "$shell") || continue
    open "$shell-claude" "$path" claude
    is "$shell-claude" claude
done
open codex /bin/sh codex
is codex codex
# Another program at the same place is none.
open other /bin/sh helper
is other null
# Two at once in one job: nobody can tell which one is meant.
tmux -S "$socket" new-window -d -t behind: -n two /bin/sh -c "'$dir/bin/claude' '$dir/wait.sh' '$dir/a.up' < /dev/tty & '$dir/bin/codex' '$dir/wait.sh' '$dir/two.up'; sleep 60"
for _ in {1..200}; do [[ -e $dir/two.up && -e $dir/a.up ]] && break; sleep 0.02; done
is two null
# A script with the name of an agent forks itself for each $(…): the same agent before, meanwhile and after.
for shell in sh bash; do
    path=$(PATH=/bin:/usr/bin command -v "$shell") || continue
    mkdir "$dir/$shell"
    cat > "$dir/$shell/claude" <<E2
#!$path
: > '$dir/$shell/before'
while [ ! -e '$dir/$shell/on' ]; do sleep 0.02; done
x=\$(: > '$dir/$shell/inside'; while [ ! -e '$dir/$shell/out' ]; do sleep 0.02; done; echo)
: > '$dir/$shell/after'
while :; do sleep 1; done
E2
    chmod +x "$dir/$shell/claude"
    tmux -S "$socket" new-window -d -t behind: -n "own-$shell" "exec '$dir/$shell/claude'"
    for step in before:on inside:out after:end; do
        for _ in {1..200}; do [[ -e $dir/$shell/${step%:*} ]] && break; sleep 0.02; done
        [[ -e $dir/$shell/${step%:*} ]] || fail "own-$shell did not get to ${step%:*}"
        "$bin" -S "$socket" snapshot --names | jq -e --arg w "own-$shell" 'any(.panes[]; (.window | endswith(" " + $w)) and .process.pid == .pin.pid)' >/dev/null ||
            fail "own-$shell: another process ${step%:*} its subshell"
        : > "$dir/$shell/${step#*:}"
    done
done
# A wrapper with the name of the agent calls a second one of that name, and that one the agent: it is the last of the three.
mkdir "$dir/one" "$dir/next"
printf '#!/usr/bin/env bash\n"%s"\n:\n' "$dir/next/claude" > "$dir/one/claude"
printf '#!/usr/bin/env bash\n"%s" "%s" "%s"\n:\n' "$dir/bin/claude" "$dir/wait.sh" "$dir/chain.up" > "$dir/next/claude"
chmod +x "$dir/one/claude" "$dir/next/claude"
tmux -S "$socket" new-window -d -t behind: -n chain "exec '$dir/one/claude'"
for _ in {1..200}; do [[ -e $dir/chain.up ]] && break; sleep 0.02; done
real=$(pgrep -f "^$dir/bin/claude $dir/wait.sh $dir/chain.up") || fail "the last of three did not start"
"$bin" -S "$socket" snapshot --names | jq -e --argjson real "$real" 'any(.panes[]; (.window | endswith(" chain")) and .agent == "claude" and .process.pid == $real)' >/dev/null ||
    fail "a wrapper of a wrapper: $("$bin" -S "$socket" snapshot --names | jq -c '.panes[] | select(.window | endswith(" chain")) | [.agent, .process.pid, .pin.pid]') and not $real"
# An agent in Python, as pip and uv install one: a script with the whole way to its Python in the first line. tmux calls it python3; Linux has its name.
# Tried on Linux alone: which name macOS keeps for such a script has not been looked at.
if [[ $(uname) == Linux ]]; then
    python=$(python3 -c 'import os, sys; print(os.path.realpath(sys.executable))')
    mkdir "$dir/py"
    script() { # NAME FIRST-LINE
        printf '#!%s\nimport sys, time\nopen(sys.argv[1], "w").close()\ntime.sleep(600)\n' "$2" > "$dir/py/$1"
        chmod +x "$dir/py/$1"
    }
    script kimi "$python"
    script sums "$python"
    typed() { # WINDOW PROGRAM AGENT: at the prompt of a shell, and then in the place of the shell
        tmux -S "$socket" new-window -d -t behind: -n "$1" /bin/bash --norc --noprofile
        tmux -S "$socket" send-keys -t "behind:$1" "'$dir/py/$2' '$dir/$1.up'" Enter
        tmux -S "$socket" new-window -d -t behind: -n "$1-alone" "exec '$dir/py/$2' '$dir/$1-alone.up'"
        for _ in {1..200}; do [[ -e $dir/$1.up && -e $dir/$1-alone.up ]] && break; sleep 0.02; done
        [[ $(tmux -S "$socket" display-message -p -t "behind:$1" '#{pane_current_command}') == python* ]] || fail "tmux does not call $2 python here, so this proves nothing"
        is "$1" "$3"
        is "$1-alone" "$3"
    }
    typed py kimi kimi
    typed no-agent sums null
    # The process that KOVAN names is the agent, and not the shell before it.
    leader=$(ps -o tpgid= -p "$(tmux -S "$socket" display-message -p -t behind:py '#{pane_pid}')" | tr -d ' ')
    "$bin" -S "$socket" snapshot --names | jq -e --argjson pid "$leader" 'any(.panes[]; (.window | endswith(" py")) and .process.pid == $pid and .pin.pid != $pid)' >/dev/null || fail "another process than the agent"
    # In the background, with the shell in front again, there is no agent.
    tmux -S "$socket" send-keys -t behind:py C-z
    is py null
fi
echo "PASS  an agent behind a shell, and no other program"
