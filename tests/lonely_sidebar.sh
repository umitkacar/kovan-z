#!/usr/bin/env bash
# Requires bash, jq, tmux and a built Kovan binary. Run from the project root.
# A sidebar whose shells have all ended goes by itself, and its session with it. Who still looks at it keeps it, and so does whoever has
# opened it in a session of their own. The last one of a server stays while that server keeps a layout, since a server that goes with one
# looks like a crash. It takes about two minutes: a sidebar looks every 30 seconds and has to find itself alone three times.
set -euo pipefail
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE KOVAN_CHECKPOINTS KOVAN_LANGUAGE
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 64 ]]; then base=/tmp; fi
root=$(mktemp -d "$base/kv-lone.XXXXXX")
root=$(cd "$root" && pwd -P)
export HOME="$root" XDG_RUNTIME_DIR="$root/run" SHELL=/bin/sh TERM=xterm-256color
# Four servers, each with a folder and a state of its own: many sessions; one that was left; one whose agent was left; one that saves nothing.
mkdir -p "$root/run" "$root/work" "$root"/{many,left,agent,off}/state
cd "$root/work"
fail() {
    echo "lonely_sidebar: $*" >&2
    exit 1
}
on() { # SERVER COMMAND...
    local at=$root/$1
    shift
    TMUX_TMPDIR=$at XDG_STATE_HOME=$at/state "$@"
}
sock() { echo "$root/$1/tmux-$(id -u)/kovan"; }
t() { # SERVER TMUX-COMMAND...
    local at
    at=$(sock "$1")
    shift
    tmux -N -S "$at" "$@"
}
end() {
    for s in many left agent off; do
        for id in $(t "$s" list-sessions -F '#{session_id}' 2>/dev/null); do t "$s" kill-session -t "$id" 2>/dev/null || true; done
    done
    tmux -N -S "$root/screen" kill-session -t =screen 2>/dev/null || true
}
trap end EXIT
trap 'echo "lonely_sidebar: stopped at line $LINENO" >&2' ERR
work_pane() { t "$1" list-panes -t "=$2:$3" -F '#{?@kovan-sidebar,,#{pane_id}}' | grep .; }
saved() { find "$root/$1/state/kovan" -name "workspace-v1-auto-*-$2.json" 2>/dev/null | grep -q .; }
has() { t "$1" has-session -t "=$2" 2>/dev/null; }
kinds() { t "$1" list-panes -s -t "=$2:" -F '#{?@kovan-sidebar,sidebar,work}' 2>/dev/null | sort | paste -sd ' ' -; }

for s in open gone broken twowin watched; do on many "$bin" start --detach "$s" > /dev/null 2>&1; done
on left "$bin" start --detach only > /dev/null 2>&1
on agent "$bin" start --detach only > /dev/null 2>&1
KOVAN_CHECKPOINTS=off on off "$bin" start --detach gone > /dev/null 2>&1
KOVAN_CHECKPOINTS=off on off "$bin" start --detach open > /dev/null 2>&1
for s in many left agent off; do [[ -S $(sock "$s") ]] || fail "no server of $s"; done

# One of the person's own, with a sidebar that they have opened.
for s in many off; do
    t "$s" new-session -d -s own -x 120 -y 30
    t "$s" send-keys -t =own: "'$bin' open" Enter
done
# A second window, whose shell goes while the first one works.
t many new-window -t =twowin: -n second
# Somebody looks at this one.
tmux -S "$root/screen" -f /dev/null new-session -d -s screen -x 120 -y 30 "env -u TMUX -u TMUX_PANE tmux -S '$(sock many)' attach -t =watched"
# A program that carries the name of an agent and is no shell. The next look notes it.
pane=$(work_pane agent only '')
t agent respawn-pane -k -t "$pane" "exec python3 -c 'import os, time
while not os.path.exists(\"$root/leave\"): time.sleep(0.1)'"
t agent set-option -pt "$pane" @kovan-agent claude
for _ in $(seq 500); do
    if [[ $(kinds many own)$(kinds off own) == 'sidebar worksidebar work' && $(kinds many twowin) == 'sidebar sidebar work work' ]] &&
        [[ $(t many display-message -p -t =watched: '#{window_active_clients}') == 1 ]] &&
        saved many broken && grep -qs '"agent":"claude"' "$root"/agent/state/kovan/workspace-v1-auto-*-only.agents; then break; fi
    sleep 0.1
done
[[ $(kinds many own)$(kinds off own) == 'sidebar worksidebar work' ]] || fail "own: $(kinds many own), $(kinds off own)"
saved many broken || fail 'no save of broken'
[[ $(kinds many twowin) == 'sidebar sidebar work work' ]] || fail "twowin: $(kinds many twowin)"
[[ $(t many display-message -p -t =watched: '#{window_active_clients}') == 1 ]] || fail 'nobody looks at watched'
grep -qs '"agent":"claude"' "$root"/agent/state/kovan/workspace-v1-auto-*-only.agents || fail 'the agent was not noted'

for s in gone watched own; do t many send-keys -t "$(work_pane many "$s" '')" 'exit' Enter; done
t many send-keys -t "$(work_pane many twowin second)" 'exit' Enter
t many send-keys -t "$(work_pane many broken '')" 'exit 255' Enter   # as an ssh ends when its line breaks
t left send-keys -t "$(work_pane left only '')" 'exit' Enter
for s in gone own; do t off send-keys -t "$(work_pane off "$s" '')" 'exit' Enter; done
: > "$root/leave"
for _ in $(seq 100); do
    [[ $(kinds many gone)$(kinds left only)$(kinds agent only)$(kinds off gone) != sidebarsidebarsidebarsidebar ]] || break
    sleep 0.1
done
[[ $(kinds many gone)$(kinds left only)$(kinds agent only)$(kinds off gone) == sidebarsidebarsidebarsidebar ]] || fail 'not every shell has ended, or a sidebar went at once'
SECONDS=0
sleep 50
has many gone && has left only && has off gone || fail 'a sidebar went before anybody could come back to it'
while has many gone || has many broken || has left only || has off gone || [[ $(kinds many twowin) != 'sidebar work' ]]; do
    ((SECONDS < 130)) || fail "still there: gone $(kinds many gone), broken $(kinds many broken), only $(kinds left only), off $(kinds off gone), twowin $(kinds many twowin)"
    sleep 1
done
echo "PASS  a sidebar that stands alone goes by itself, its window and its session with it ($SECONDS s)"
saved many broken || fail 'what was lost has lost its layout, too'
! t left list-sessions 2>/dev/null || fail 'the server that was left stands without a session'
[[ $(on left "$bin" -L kovan kept --json 2>/dev/null | jq -c '[.sessions[]? | select(.why == null) | .name]') == '[]' ]] || fail 'a layout that a person has closed is named'
echo 'PASS  with the last one the server goes, and nobody is asked about it'

# The others have been alone as long by now, and one look more.
while ((SECONDS < 100)); do sleep 1; done
sleep 32
[[ $(kinds many open) == 'sidebar work' && $(kinds off open) == 'sidebar work' ]] || fail 'an open shell has lost its sidebar'
[[ $(kinds many watched) == sidebar ]] || fail 'it went before the eyes of a person'
[[ $(kinds many own)$(kinds off own) == sidebarsidebar ]] || fail 'something has ended in a session of the person'
[[ $(kinds agent only) == sidebar ]] || fail 'the server went and left the layout of an agent: that looks like a crash'
echo 'PASS  it stays while somebody looks, in a session of their own, and as the last one beside a kept layout'

# And when that person goes, too.
tmux -N -S "$root/screen" kill-session -t =screen
SECONDS=0
while has many watched; do
    ((SECONDS < 130)) || fail 'nobody looks any more, and it still stands'
    sleep 1
done
echo "PASS  it goes when the last one who looked has left ($SECONDS s)"
