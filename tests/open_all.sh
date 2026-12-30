#!/usr/bin/env bash
# Run from the checkout root with KOVAN_BIN set to the newly built kovan.
set -euo pipefail
fail() { printf 'FAIL %s: %s\n' "${0##*/}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE KOVAN_LANGUAGE
source tests/test-root.sh
test_root kv-all
source tests/own-server.sh
export HOME="$root" XDG_RUNTIME_DIR="$root" TMUX_TMPDIR="$root" XDG_STATE_HOME="$root/state"
export KOVAN_LANGUAGE=en SHELL=/bin/sh TERM=xterm-256color
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
core=$(dirname "$bin")/../core/tmux
[[ -x $core ]] || core=$(dirname "$bin")/../lib/kovan/tmux
export KV_CORE="$core"
old="$root/old copy/bin/kovan"
mkdir -p "$root/old copy/bin" "$root/old copy/lib/kovan"
cat "$bin" > "$old"
cat "$core" > "$root/old copy/lib/kovan/tmux"
chmod 700 "$old" "$root/old copy/lib/kovan/tmux"
cmp "$bin" "$old"
cmp "$core" "$root/old copy/lib/kovan/tmux"
t() { own upd "$@"; }
cleanup() {
    own viewer kill-session -t '=window' 2>/dev/null || true
    for s in garden blue plain late reused typing; do t kill-session -t "=$s" 2>/dev/null || true; done
    own kovan kill-session -t '=default' 2>/dev/null || true
    for _ in {1..60}; do
        if ( : > "$old" ) 2>/dev/null; then return; fi
        sleep .05
    done
    fail "the old binary is still in use"
}
trap cleanup EXIT
t -f /dev/null new-session -d -s plain -n shell /bin/cat
"$old" -L upd start --detach garden
"$bin" -L upd -t garden open
"$bin" -L upd start --detach blue
panel() { t list-panes -t "$1" -F "#{?@kovan-sidebar,$2,}" | grep .; }
side=$(panel '=garden:work' '#{pane_id}')
pid=$(panel '=garden:work' '#{pane_pid}')
[[ $(panel '=garden:work' '#{pane_start_command}') == *'old copy'* ]] || fail "ordinary open changed the old sidebar"
# Two-pane windows auto-fit on resize. A third pane lets the user keep a custom width.
t split-window -dv -t '=garden:work' /bin/cat
t resize-pane -t "$side" -x 17
t new-window -d -t garden: -n behind /bin/cat
t new-window -d -t garden: -n zoom /bin/cat
t split-window -h -t '=garden:zoom' /bin/cat
t resize-pane -Z -t '=garden:zoom'
t new-window -d -t blue: -n bare /bin/cat
t set-option -t '=blue:' @kovan-window-sidebar off
t link-window -d -s '=plain:shell' -t garden:9
t select-pane -t "$side"
[[ $(t display-message -pt "$side" '#{pane_width}') == 17 ]] || fail "could not set the old width"
snapshot() {
    t list-panes -a -F '#{session_id} #{window_id} #{window_active} #{window_zoomed_flag} #{pane_id} #{pane_active} #{?@kovan-sidebar,side,#{pane_pid}}' | sort
}
snapshot > "$root/before"
summary=$("$bin" -L upd open --all) || fail "open --all failed: $summary"
echo "$summary"
[[ $summary == 'Replaced 1, opened 2, left 2.' ]] || fail "$summary"
[[ $(panel '=garden:work' '#{pane_pid}') != "$pid" ]] || fail "old process still there"
[[ $(panel '=garden:work' '#{pane_start_command}') != *'old copy'* ]] || fail "wrong program"
[[ $(panel '=garden:behind' '#{pane_id}') == %* ]] || fail "no new sidebar"
[[ $(panel '=garden:behind' '#{window_zoomed_flag}') == 0 ]] || fail "new sidebar hidden by zoom"
[[ $(panel '=garden:zoom' '#{window_zoomed_flag}') == 1 ]] || fail "old zoom lost"
[[ $(t list-panes -t '=plain:' -F x) == x ]] || fail "foreign session changed"
[[ $(t list-panes -t '=blue:bare' -F x) == x ]] || fail "off ignored"
sleep .4
[[ $(t display-message -pt "$side" '#{pane_width}') == 17 ]] || fail "lost the width"
snapshot > "$root/after"
comm -23 "$root/before" "$root/after" > "$root/lost"
[[ ! -s $root/lost ]] || fail "focus or pane changed: $(cat "$root/lost")"
[[ $("$bin" -L upd open --all) == 'Replaced 0, opened 0, left 5.' ]] || fail "second open"
snapshot | diff -u "$root/after" -
echo 'PASS  refresh in place, width, focus, zoom, missing sidebar, opt-out, foreign link and repeat'

# A plain session with its own sidebar is still outside the selection.
"$old" -L upd -t plain open
plain=$(panel '=plain:shell' '#{pane_pid}')
"$old" -L upd start --detach late
t set-option -t '=late:' @kovan-window-sidebar off
t new-window -d -t late: -n bare /bin/cat
late=$(panel '=late:work' '#{pane_pid}')
socket="$root/tmux-$(id -u)/upd"
[[ $("$bin" -S "$socket" -t garden open --all) == 'Replaced 0, opened 0, left 3.' ]] || fail "session filter"
[[ $(panel '=late:work' '#{pane_pid}') == "$late" ]] || fail "crossed -t"
[[ $("$bin" -L upd -t late open --all) == 'Replaced 1, opened 0, left 1.' ]] || fail "off and present"
[[ $(panel '=late:work' '#{pane_pid}') != "$late" ]] || fail "old sidebar still present"
[[ $(t list-panes -t '=late:bare' -F x) == x ]] || fail "opened against off"

# A marker left behind on a working pane cannot authorize its replacement.
t set-option -pt '=late:bare' @kovan-sidebar 1
work=$(t display-message -pt '=late:bare' '#{pane_pid}')
[[ $("$bin" -L upd open --all) == 'Replaced 0, opened 0, left 7.' ]] || fail "unexpected change"
[[ $(t display-message -pt '=late:bare' '#{pane_pid}') == "$work" ]] || fail "working pane replaced"
[[ $(panel '=plain:shell' '#{pane_pid}') == "$plain" ]] || fail "changed a foreign sidebar"
echo 'PASS  exact session, existing sidebar with off, stale pane marker, foreign sidebar'

# Concurrent clients without a shared launch lock must not add two sidebars.
t new-window -d -t garden: -n race /bin/cat
mkdir -p -m 700 "$root/other"
XDG_RUNTIME_DIR="$root/other" "$bin" -L upd -t garden open --all > "$root/client1" &
first=$!
"$bin" -L upd -t garden open --all > "$root/client2" &
second=$!
wait "$first"
wait "$second"
[[ $(t list-panes -t '=garden:race' -F x | wc -l) -eq 2 ]] || fail "concurrent opens"
[[ $(panel '=garden:race' '#{pane_id}' | wc -l) -eq 1 ]] || fail "duplicate sidebar"
[[ $(grep -h -c 'opened 1' "$root/client1" "$root/client2" | sort | tr -d '\n') == 01 ]] || fail "counted one open twice"
echo 'PASS  two clients count one open'

"$old" start --detach default
[[ $("$bin" open --all) == 'Replaced 1, opened 0, left 0.' ]] || fail "default KOVAN server"
"$bin" -L upd open --help | grep -F 'open --all' >/dev/null || fail "missing help"
echo 'PASS  default server and help'

shows() {
    for _ in {1..80}; do
        if t capture-pane -pt "$1" | grep -Fq "$2"; then return 0; fi
        sleep .05
    done
    fail "missing $2 in $1"
}

# A reused pane retains the option. Even the original launch words do not
# tell us whether the program behind them is still the sidebar.
"$old" -L upd start --detach reused
side=$(panel '=reused:work' '#{pane_id}')
origin=$(t display-message -pt "$side" '#{session_id}:#{window_id}')
mkdir -p "$root/launcher"
printf '#!/bin/sh\nexec /bin/cat\n' > "$root/launcher/kovan"
chmod 700 "$root/launcher/kovan"
t respawn-pane -k -t "$side" -- "$root/launcher/kovan" sidebar "$origin"
t send-keys -t "$side" -l KeepThisLine
shows "$side" KeepThisLine
pid=$(t display-message -pt "$side" '#{pane_pid}')
[[ $(t display-message -pt "$side" '#{@kovan-sidebar}') == 1 ]] || fail "lost the marker"
summary=$("$bin" -L upd -t reused open --all)
echo "$summary"
[[ $(t display-message -pt "$side" '#{pane_pid}') == "$pid" ]] || fail "replaced the line reader"
shows "$side" KeepThisLine
[[ $summary == 'Replaced 0, opened 0, left 1.' ]] || fail "$summary"
echo 'PASS  a launcher that became cat keeps its PID and pending line'

if [[ $(uname -s) == Linux ]]; then
    # Same executable name as a sidebar, but the arguments no longer match.
    mkdir -p "$root/reader"
    cat /bin/cat > "$root/reader/kovan"
    chmod 700 "$root/reader/kovan"
    printf '%s\n' '#!/bin/sh' 'exec "${0%/*}/../reader/kovan"' > "$root/launcher/kovan"
    t respawn-pane -k -t "$side" -- "$root/launcher/kovan" sidebar "$origin"
    t send-keys -t "$side" -l AnotherLine
    shows "$side" AnotherLine
    pid=$(t display-message -pt "$side" '#{pane_pid}')
    [[ /proc/$pid/exe -ef "$root/reader/kovan" ]] || fail "reader did not start"
    [[ $("$bin" -L upd -t reused open --all) == 'Replaced 0, opened 0, left 1.' ]] || fail "reader replaced"
    [[ $(t display-message -pt "$side" '#{pane_pid}') == "$pid" ]] || fail "reader PID changed"
    shows "$side" AnotherLine
    echo 'PASS  a line reader named kovan is not a sidebar'
fi

# A selected pane in a detached session (garden, above) has no keys.
# Here a real client is looking at a search that has not been submitted.
t new-session -d -s typing -n work -x 120 -y 36 /bin/cat
t set-option -t '=typing:' @kovan-session 1
t set-option -t '=typing:' @kovan-sidebar-width 31
"$old" -L upd -t typing open
side=$(panel '=typing:work' '#{pane_id}')
pid=$(panel '=typing:work' '#{pane_pid}')
work=$(t display-message -pt '=typing:work' '#{pane_id}')
t set-option -pt "$work" @kovan-name WidthTest
own viewer -f /dev/null new-session -d -s window -x 120 -y 36 /usr/bin/env -u TMUX -u TMUX_PANE \
    "$core" -S "$socket" attach-session -t '=typing'
for _ in {1..100}; do
    [[ $(t display-message -pt "$side" '#{window_active_clients}') == 1 ]] && break
    sleep .05
done
t select-pane -t "$side"
[[ $(t display-message -pt "$side" '#{pane_active} #{window_active_clients}') == '1 1' ]] || fail "no attached client"
shows "$side" WidthTest
# Open at the preferred width and move the divider before refreshing.
[[ $(t display-message -pt "$side" '#{pane_width}') == 31 ]] || fail "preference not applied"
t resize-pane -t "$side" -x 21
t send-keys -t "$side" / K e e p M e 4 4 7
shows "$side" KeepMe447
summary=$("$bin" -L upd -t typing open --all)
echo "$summary"
[[ $(panel '=typing:work' '#{pane_pid}') == "$pid" ]] || fail "replaced a sidebar during search"
shows "$side" KeepMe447
[[ $summary == 'Replaced 0, opened 0, left 1.'*'1 has the keys'* ]] || fail "missing advice: $summary"
t send-keys -t "$side" Escape
t select-pane -t "$work"
[[ $("$bin" -L upd -t typing open --all) == 'Replaced 1, opened 0, left 0.' ]] || fail "not refreshed after leaving"
[[ $(panel '=typing:work' '#{pane_pid}') != "$pid" ]] || fail "old process after leaving"
[[ $(t display-message -pt "$work" '#{pane_active}') == 1 ]] || fail "lost focus"
shows "$side" WidthTest
[[ $(t display-message -pt "$side" '#{pane_width}') == 21 ]] || fail "lost the dragged width"
t new-window -d -t typing: -n extra /bin/cat
[[ $("$bin" -L upd -t typing open --all) == 'Replaced 0, opened 1, left 1.' ]] || fail "new window"
[[ $(panel '=typing:extra' '#{pane_width}') == 31 ]] || fail "new sidebar did not use the preference"
echo 'PASS  pending search survives and refresh works when focus moves away'
