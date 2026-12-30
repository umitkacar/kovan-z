#!/usr/bin/env bash
# Moving the last window, reusing the name and updating with two people attached (#441, #447).
set -euo pipefail
fail() { echo "FAIL moved_sidebar: $*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
source tests/test-root.sh
test_root kv-moved
source tests/own-server.sh
export HOME="$root" TMUX_TMPDIR="$root" XDG_STATE_HOME="$root/state" XDG_RUNTIME_DIR="$root"
export TERM=xterm-256color SHELL=/bin/sh KOVAN_LANGUAGE=en KOVAN_CHECKPOINTS=off
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
core=$(dirname "$bin")/../core/tmux
[[ -x $core ]] || core=$(dirname "$bin")/../lib/kovan/tmux
export KV_CORE="$core"
for name in move terminals; do
    if own "$name" -N list-sessions >/dev/null 2>&1; then fail "test server $name in use"; fi
done
old="$root/old/bin/kovan"
mkdir -p "$root/old/bin" "$root/old/lib/kovan"
if ! cmp -s "$bin" "$old"; then cat "$bin" > "$old"; fi
if ! cmp -s "$core" "$root/old/lib/kovan/tmux"; then cat "$core" > "$root/old/lib/kovan/tmux"; fi
chmod 700 "$old" "$root/old/lib/kovan/tmux"
t() { own move "$@"; }
cleanup() {
    local s
    for s in check wide narrow; do own terminals kill-session -t "=$s" 2>/dev/null || true; done
    for s in source garden study; do t kill-session -t "=$s" 2>/dev/null || true; done
}
trap cleanup EXIT
value() { t display-message -pt "$1" "$2"; }
side() { t list-panes -t "$1" -F '#{?@kovan-sidebar,#{pane_id},}' | grep .; }
await() {
    local n
    for n in {1..160}; do
        if "$@"; then return 0; fi
        sleep .05
    done
    fail "timed out waiting for $*"
}
has() { [[ $(t capture-pane -pt "$1") == *"$2"* ]]; }
width() { [[ $(value "$1" '#{pane_width}') == "$2" ]]; }
clients() { t list-clients -F '#{client_pid} #{session_id} #{session_name} #{client_width}x#{client_height}' | sort; }
attached() {
    [[ $(clients | cut -d' ' -f3- | LC_ALL=C sort) == $'garden 144x40\nstudy 96x28' ]] || return 1
}
# The second server is just two independent terminals for clients of the first.
for s in source garden study; do "$old" -L move start --detach "$s"; done
socket=$(value '=garden:' '#{socket_path}')
attach() {
    own terminals -f /dev/null new-session -d -s "$1" -x "$2" -y "$3" \
        /usr/bin/env -u TMUX -u TMUX_PANE "$core" -S "$socket" attach-session -t "=$4"
}
attach wide 144 40 garden
attach narrow 96 28 study
await attached
clients > "$root/clients"
garden=$(side '=garden:')
study=$(side '=study:')
moved=$(side '=source:')
first=$(value "$moved" '#{session_id}')
work=$(value '=garden:' '#{pane_id}')
t set-option -t '=garden:' @kovan-sidebar-width 30
t set-option -t '=study:' @kovan-sidebar-width 29
t set-option -pt '=garden:' @kovan-name Garden
other=$(value '=study:' '#{pane_id}')
t set-option -pt "$other" @kovan-name Study
t set-option -pt '=source:' @kovan-name Moved
await has "$moved" Moved
t resize-pane -t "$garden" -x 30
t resize-pane -t "$study" -x 29
await width "$garden" 30
await width "$study" 29
t send-keys -t "$work" -l pending-line
t resize-pane -Z -t "$work"
t select-pane -t "$study"
t send-keys -t "$study" / S t u
await has "$study" '/ Stu'
t move-window -d -s '=source:0' -t '=garden:1'
if t has-session -t '=source' 2>/dev/null; then fail 'source survived'; fi
"$old" -L move start --detach source
reuse=$(side '=source:')
[[ $(value "$reuse" '#{session_id}') != "$first" ]] || fail 'old session id reused'
t set-option -pt '=source:' @kovan-name Reused
t set-option -t '=source:' @kovan-sidebar-width 28
t resize-pane -t "$reuse" -x 28
await width "$reuse" 28
await has "$moved" Garden
await has "$reuse" Reused
# First let the new session fit the moved sidebar, then drag the divider.
t set-option -t '=garden:' @kovan-sidebar-width 31
t resize-window -t '=garden:1' -x 103
await width "$moved" 31
t resize-pane -t "$moved" -x 19
await width "$moved" 19

layout() {
    t list-panes -a -F '#{session_id} #{session_name} #{@kovan-sidebar-width} #{window_id} #{window_active} #{window_zoomed_flag} #{pane_id} #{pane_dead} #{pane_active} #{pane_width}x#{pane_height} #{?@kovan-sidebar,side,#{pane_pid}}' | sort
}
inventory() {
    local pane screen
    for pane in "$garden" "$moved"; do
        screen=$(t capture-pane -pt "$pane") || return 1
        [[ $screen == *"Garden$1"* && $screen == *Moved* && $screen != *Reused* && $screen != *Study* ]] || return 1
    done
    screen=$(t capture-pane -pt "$reuse") || return 1
    [[ $screen == *"Reused$1"* && $screen != *Moved* && $screen != *Garden* && $screen != *Study* ]] || return 1
    has "$study" "Study$1"
}
pids() { t list-panes -a -F '#{pane_id} #{pane_pid}' | sort; }
check() {
    # Demand a fresh frame in every window, even those hidden by zoom.
    t set-option -pt "$work" @kovan-name "Garden$1"
    t set-option -pt "$other" @kovan-name "Study$1"
    t set-option -pt '=source:0' @kovan-name "Reused$1"
    await inventory "$1"
    clients | diff -u "$root/clients" -
    layout | diff -u "$root/layout" -
    has "$work" pending-line || fail 'lost pending shell input'
    has "$study" '/ Stu' || fail 'lost active sidebar search'
    [[ $(value "$study" '#{pane_pid}') == "$typing" ]] || fail 'replaced the focused sidebar'
}
[[ $(value "$work" '#{window_zoomed_flag} #{pane_active}') == '1 1' ]] || fail 'work pane not zoomed'
[[ $(value "$study" '#{pane_active}') == 1 ]] || fail 'other client not in sidebar'
[[ $(side '=garden:0') == "$garden" && $(side '=garden:1') == "$moved" &&
   $(side '=study:0') == "$study" && $(side '=source:0') == "$reuse" ]] || fail 'one sidebar per window'
typing=$(value "$study" '#{pane_pid}')
layout > "$root/layout"
check 0
pids > "$root/initial"
"$bin" -L move open --all
check 1
for pane in "$garden" "$moved" "$reuse"; do
    if grep -Fxq "$(value "$pane" '#{pane_id} #{pane_pid}')" "$root/initial"; then
        fail "did not refresh sidebar $pane"
    fi
    [[ $(value "$pane" '#{pane_start_command}') != *'/old/bin/kovan'* ]] || fail "old sidebar $pane"
done
pids > "$root/refreshed"
"$bin" -L move open --all
check 2
pids | diff -u "$root/refreshed" -
hooks() { t show-options -A -t '=garden:' after-new-window; }
[[ $(hooks) == *'/old/bin/kovan'* ]] || fail 'missing original hook'
"$bin" -L move start --detach garden
hook=$(hooks)
[[ $hook == *'KOVAN_LANGUAGE='* && $hook != *'/old/bin/kovan'* ]] || fail 'hook not renewed'
check 3
pids | diff -u "$root/refreshed" -

# #442 meets #441 and #447. View the moved pane while both source
# clients stay attached, one searching and the other with a draft.
t select-window -t '=garden:1'
selected=$(value '=garden:1' '#{pane_id}')
[[ $selected != "$moved" ]] || fail 'working pane not selected'
layout > "$root/selected"
own terminals new-session -d -s check -x 160 -y 34 /usr/bin/env -u TMUX -u TMUX_PANE \
    /bin/sh -c '"$1" -L move -t garden desk --interactive; echo VIEW-ENDED; exec cat' desk "$bin"
picture() { own terminals capture-pane -pt '=check:'; }
entries() { picture | awk '{n+=gsub(/Moved/,"")} END{print n}'; }
# The line of keys can stand there before the list is drawn. Count a list that has been drawn, and let two of them through to the check.
ready() {
    local seen n
    seen=$(picture)
    n=$(awk '{n+=gsub(/Moved/,"")} END{print n+0}' <<< "$seen")
    [[ $n == 2 || ( $n == 1 && $seen == *'w Window'* ) ]] || return 1
}
ended() { [[ $(picture) == *VIEW-ENDED* ]]; }
source_intact() {
    clients | diff -u "$root/clients" -
    layout | diff -u "$root/selected" -
    pids | diff -u "$root/refreshed" -
    has "$work" pending-line || fail 'zoomed pane lost text'
    has "$study" '/ Stu' || fail 'other client lost search'
    has "$moved" Moved || fail 'shared sidebar went away'
}
await ready
[[ $(entries) == 1 ]] || fail 'expected one list after moving the window'
source_intact
"$bin" -L move open --all
[[ $(entries) == 1 ]] || fail 'expected one list after a sidebar refresh'
source_intact
own terminals send-keys -t '=check:' -l 'only-selected-71'
await has "$selected" only-selected-71
shown() { [[ $(picture) == *only-selected-71* ]]; }
await shown
[[ $(entries) == 1 ]] || fail 'duplicate list after the refreshed view drew its next frame'
if has "$work" only-selected-71 || has "$study" only-selected-71 || has '=source:0' only-selected-71; then
    fail 'desk input reached another target'
fi
own terminals send-keys -t '=check:' F9 q
await ended
source_intact
echo 'PASS  one desk list after move and refresh, input only on chosen pane, both clients intact'
echo 'PASS  move, reuse, refresh twice and resume with two clients, one zoom and a live search'

# Both saves come from real sidebars. The destination's first sidebar
# writes its layout, even though a different sidebar witnessed the move.
unset KOVAN_CHECKPOINTS
XDG_STATE_HOME=$(mktemp -d "$root/kept.XXXXXX")
export XDG_STATE_HOME
if own saved -N list-sessions >/dev/null 2>&1; then fail 'test server saved in use'; fi
trap 'for s in source reused garden split parking swap rescue; do own saved kill-session -t "=$s" 2>/dev/null || true; done; cleanup' EXIT
"$bin" -L saved start --detach garden
"$bin" -L saved start --detach source
saved_socket=$(own saved display-message -p '#{socket_path}')
saved() {
    local files=("$XDG_STATE_HOME"/kovan/workspace-v1-auto-*-"$1".json)
    [[ -f ${files[0]} ]] && jq -e --argjson n "$2" 'length == $n' "${files[0]}" >/dev/null
}
await saved garden 1
await saved source 1
"$bin" -L saved start --detach reused
await saved reused 1
# One window is not necessarily one work pane. Save a split, then move
# its task to a session without a sidebar just before moving the window.
"$bin" -L saved start --detach split
"$bin" -L saved start --detach swap
await saved swap 1
own saved new-session -d -s parking -c "$PWD"
mkdir "$XDG_STATE_HOME/work"
work_id=$(own saved split-window -d -v -t '=split:0' -c "$XDG_STATE_HOME/work" -P -F '#{pane_id}')
own saved set-option -p -t "$work_id" @kovan-task recover-this-task
own saved set-option -p -t "$work_id" @kovan-name RecoverThis
own saved set-option -p -t "$work_id" @kovan-lane review
saved_task() {
    local files=("$XDG_STATE_HOME"/kovan/workspace-v1-auto-*-split.json)
    [[ -f ${files[0]} ]] && jq -e --arg dir "$XDG_STATE_HOME/work" '
        any(.[].panes[]; .dir == $dir and .task == "recover-this-task"
            and .label == "RecoverThis" and .lane == "review")' "${files[0]}" >/dev/null
}
for _ in {1..75}; do saved_task && break; sleep .5; done
saved_task || fail 'missing initial split checkpoint'
# Same number of panes and same folder, but a different work pane.
own saved swap-pane -d -s '=swap:0.1' -t '=parking:0.0'
own saved move-window -d -s '=swap:0' -t '=garden:4'
own saved join-pane -d -s "$work_id" -t '=parking:0'
own saved move-window -d -s '=split:0' -t '=garden:3'
own saved move-window -d -s '=source:0' -t '=garden:1'
if own saved has-session -t '=source' 2>/dev/null; then fail 'last window did not move'; fi
# This source name is claimed again before the old writer wakes.
own saved move-window -d -s '=reused:0' -t '=garden:2'
"$bin" -L saved start --detach reused
# Let every writer observe the move and the next durable save in either order.
began=$SECONDS
for _ in {1..135}; do
    if (( SECONDS - began >= 61 )) && saved garden 5 && ! saved source 1; then break; fi
    sleep .5
done
saved garden 5 || fail 'destination checkpoint lacks a moved window'
saved swap 1 || fail 'a different pane with the same folder replaced the original save'
saved_task || fail 'moving part of a window retired the only checkpoint of its other pane'
own saved kill-session -t =parking
saved reused 1 || fail 'the new session lost its checkpoint'
own saved kill-session -t =reused
# Ending the only remaining session takes its private server down with it.
own saved kill-session -t =garden
for _ in {1..100}; do
    kept=$("$bin" -S "$saved_socket" kept --json)
    if jq -e '.running == false' <<<"$kept" >/dev/null; then break; fi
    sleep .05
done
jq -e '.running == false and ([.sessions[] | [.name,.windows]] | sort) == [["garden",5],["reused",1],["split",1],["swap",1]]' <<<"$kept" >/dev/null ||
    fail "after the move and server loss: $kept"
echo 'PASS  after the last window moves, kept offers it once'
old_split=("$XDG_STATE_HOME"/kovan/workspace-v1-auto-*-split.json)
checkpoint=${old_split[0]##*/workspace-v1-}
"$bin" -L saved recover-workspace "${checkpoint%.json}" rescue
own saved list-panes -s -t '=rescue:' -F '#{@kovan-task} #{@kovan-name} #{@kovan-lane} #{pane_current_path}' |
    grep -Fx "recover-this-task RecoverThis review $XDG_STATE_HOME/work" >/dev/null ||
    fail 'recovered split lost its task, label, lane or folder'
echo 'PASS  after a partial move, recover the original split with its task'
