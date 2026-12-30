#!/usr/bin/env bash
# A window that a person opens in a session of KOVAN gets a sidebar by itself. The words are not lost to it: the shell keeps the keys.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 64 ]]; then base=/tmp; fi
root=$(mktemp -d "$base/kv-win.XXXXXX")
export HOME="$root" SHELL=/bin/sh TERM=xterm-256color TMUX_TMPDIR="$root" XDG_STATE_HOME="$root/state" XDG_RUNTIME_DIR="$root"
source "$(dirname "$0")/own-server.sh"
over() { own kovan kill-server 2>/dev/null || true; }
trap over EXIT
panes() { own kovan list-panes -t "=garden:$1" -F '#{?@kovan-sidebar,side,shell}#{?pane_active, front,}'; }
# The path of the program has what a shell and tmux both read as their own.
mkdir -p "$root/it's #1/bin"
cat "$bin" > "$root/it's #1/bin/kovan"
chmod 700 "$root/it's #1/bin/kovan"
core=$(cd "$(dirname "$bin")/.." && pwd)/core/tmux
[[ -x $core ]] || core=$(cd "$(dirname "$bin")/.." && pwd)/lib/kovan/tmux
if [[ -x $core ]]; then
    mkdir -p "$root/it's #1/lib/kovan"
    cat "$core" > "$root/it's #1/lib/kovan/tmux"
    chmod 700 "$root/it's #1/lib/kovan/tmux"
fi
original=$bin
bin="$root/it's #1/bin/kovan"
"$bin" start --detach garden >/dev/null
own kovan new-window -t '=garden:' -n beds
for i in {1..200}; do
    if [[ $(panes beds) == $'side\nshell front' ]]; then break; fi
    sleep .05
done
[[ $(panes beds) == $'side\nshell front' ]] || fail "the new window: $(panes beds)"
width() { own kovan list-panes -t "=garden:$1" -F '#{?@kovan-sidebar,#{pane_width},}' | head -1; }
expect_width() {
    for i in {1..100}; do
        if [[ $(width "$1") == "$2" ]]; then return; fi
        sleep .05
    done
    fail "sidebar in $1: expected $2 columns, got $(width "$1")"
}
expect_width beds 26
own kovan set-option -t '=garden:' @kovan-sidebar-width 30
own kovan new-window -t '=garden:' -n wide
expect_width wide 30
# A narrow window leaves room for work. On growing again even a two-column difference matters.
own kovan resize-window -t '=garden:wide' -x 70
expect_width wide 28
own kovan resize-window -t '=garden:wide' -x 183
expect_width wide 30
own kovan set-option -t '=garden:' @kovan-sidebar-width 'bad value'
own kovan resize-window -t '=garden:wide' -x 184
expect_width wide 26
own kovan set-option -u -t '=garden:' @kovan-sidebar-width
# Three in a row: each has its own, though only the last one stays in front.
for name in one two three; do own kovan new-window -t '=garden:' -n "$name"; done
for name in one two three; do
    for i in {1..200}; do
        if [[ $(panes "$name") == $'side\nshell front' ]]; then break; fi
        sleep .05
    done
    [[ $(panes "$name") == $'side\nshell front' ]] || fail "window $name of three in a row: $(panes "$name")"
done
# A window behind the one in front is a program's, and somebody can switch it off.
own kovan new-window -d -t '=garden:' -n behind
own kovan set-option -t '=garden:' @kovan-window-sidebar off
own kovan new-window -t '=garden:' -n bare
sleep 1.5
[[ $(panes behind) == 'shell front' ]] || fail "the window behind: $(panes behind)"
[[ $(panes bare) == 'shell front' ]] || fail "switched off: $(panes bare)"
own kovan set-option -u -t '=garden:' @kovan-window-sidebar
# `start` gives the hook to a session that an older KOVAN made without it, and to one whose KOVAN is gone.
hook() { own kovan show-hooks -t '=garden:' after-new-window; }
made=$(hook)
[[ $made == 'after-new-window[5682] '* ]] || fail "unexpected new slot: $made"
again() {
    "$bin" start --detach garden >/dev/null
    "$bin" start --detach garden >/dev/null
    [[ $(hook) == "$made" ]] || fail "$1, the hook after start: $(hook)"
    own kovan new-window -t '=garden:' -n "$1"
    for i in {1..200}; do
        if [[ $(panes "$1") == $'side\nshell front' ]]; then return; fi
        sleep .05
    done
    fail "$1, the new window after start: $(panes "$1")"
}
own kovan set-hook -u -t '=garden:' after-new-window
again older
# Use a real hook from another installation, including its quoting.
"$original" start --detach garden >/dev/null
[[ $(hook) != "$made" ]] || fail "the earlier path was not replaced"
again moved
# What the person has put there stays, alone and beside the one of KOVAN.
own kovan set-hook -t '=garden:' 'after-new-window[4]' 'display-message mine'
both=$(hook)
"$bin" start --detach garden >/dev/null
[[ $(hook) == "$both" ]] || fail "a hook beside: $(hook)"
# Replace a hook just after show-options took its snapshot, without timing a second client.
change_hook() {
    local slot="after-new-window[$1]"
    own kovan set-option -qu -t '=garden:' @changed
    own kovan set-hook -g after-show-options \
        "if-shell -F '#{==:#{hook_argument_0},after-new-window}' { set-hook -t '=garden:' '$slot' 'display-message user-hook' ; set-option -t '=garden:' @changed yes }"
    "$bin" start --detach garden >/dev/null
    own kovan set-hook -gu after-show-options
    [[ $(own kovan show-options -v -t '=garden:' @changed) == yes ]] || fail "no change at $slot"
    hook | grep -Fx "$slot display-message user-hook" || fail "lost the personal hook at $slot"
}
own kovan set-hook -u -t '=garden:' after-new-window
change_hook 7
own kovan set-hook -u -t '=garden:' after-new-window
change_hook 5682
# Move a real KOVAN command to an old slot. Renew it in place, beside a personal command.
own kovan set-hook -u -t '=garden:' after-new-window
"$original" start --detach garden >/dev/null
old=$(own kovan show-options -v -t '=garden:' 'after-new-window[5682]')
own kovan set-hook -t '=garden:' 'after-new-window[0]' "$old"
own kovan set-hook -u -t '=garden:' 'after-new-window[5682]'
own kovan set-hook -t '=garden:' 'after-new-window[7]' 'display-message mine'
"$bin" start --detach garden >/dev/null
[[ $(hook) == "after-new-window[0] ${made#* }"$'\n''after-new-window[7] display-message mine' ]] || fail "renewal in the old slot: $(hook)"
# If the old slot changes hands after the read, even that slot belongs to the person.
change_hook 0
hook | grep -Fx 'after-new-window[7] display-message mine' || fail 'lost a sibling hook'
own kovan set-hook -u -t '=garden:' after-new-window
own kovan set-hook -t '=garden:' after-new-window 'display-message "@kovan-window-sidebar open book"'
personal=$(hook)
"$bin" start --detach garden >/dev/null
[[ $(hook) == "$personal" ]] || fail "a hook of the person: $(hook)"
own kovan set-hook -u -t '=garden:' after-new-window
own kovan set-hook -g after-new-window 'display-message inherited'
inherited=$(own kovan show-options -A -t '=garden:' after-new-window)
"$bin" start --detach garden >/dev/null
[[ $(own kovan show-options -A -t '=garden:' after-new-window) == "$inherited" ]] || fail "inherited hook"
"$bin" start --detach orchard >/dev/null
[[ $(own kovan show-options -A -t '=orchard:' after-new-window) == "$inherited" ]] || fail "new session hid a global hook"
own kovan set-hook -g 'after-new-window[0]' ''
"$bin" start --detach plum >/dev/null
[[ $(own kovan show-options -A -t '=plum:' after-new-window) == 'after-new-window[0]* ' ]] || fail "empty global hook"
echo 'PASS  a new window gets its sidebar, also three in a row, the shell keeps the keys, a window behind and a switched off session get none, start renews the hook and leaves the hooks of others'
own kovan set-hook -gu after-new-window

# A moved window keeps its own sidebar process, but reads and focuses the new session.
"$bin" -L kovan start --detach first >/dev/null
"$bin" -L kovan start --detach second >/dev/null
side=$(own kovan list-panes -t '=first:0' -F '#{pane_id} #{@kovan-sidebar}' | awk '$2 == 1 {print $1}')
[[ $side =~ ^%[0-9]+$ ]] || fail 'missing sidebar'
shows() {
    local screen i
    for i in {1..100}; do
        screen=$(own kovan capture-pane -p -t "$side")
        if [[ $screen == *"$1"* && $screen != *"$2"* ]]; then return; fi
        sleep .05
    done
    fail "expected $1 without $2: $screen"
}
own kovan set-option -pt '=first:0' @kovan-name MovedPane
shows MovedPane OtherPane
own kovan move-window -s '=first:0' -t '=second:'
if own kovan has-session -t '=first' 2>/dev/null; then fail 'first should be gone'; fi
own kovan set-option -pt '=second:0' @kovan-name OtherPane
shows OtherPane 'Read: tmux'
own kovan select-window -t '=second:1'
own kovan select-pane -t "$side"
own kovan send-keys -t "$side" Tab
for i in {1..100}; do
    [[ $(own kovan display-message -pt "$side" '#{pane_active}') == 0 ]] && break
    sleep .05
done
[[ $(own kovan display-message -pt "$side" '#{pane_active}') == 0 ]] || fail 'Tab after move'
# Move again, leaving the old session open.
own kovan new-session -d -s third -n third-only
own kovan move-window -s '=second:1' -t '=third:'
own kovan set-option -pt '=third:0' @kovan-name ThirdPane
shows ThirdPane OtherPane
# Linking back must not change that choice. Require a fresh frame.
own kovan link-window -d -s '=third:1' -t '=second:'
own kovan set-option -pt '=third:0' @kovan-name StillThird
shows StillThird OtherPane
own kovan select-window -t '=third:1'
own kovan select-pane -t "$side"
[[ $(own kovan display-message -pt '=third:' '#{window_index}') == 1 ]] || fail 'wrong window before search'
own kovan send-keys -t "$side" / S t i l l T h i r d Enter
for i in {1..100}; do
    [[ $(own kovan display-message -pt '=third:' '#{window_index}') == 0 ]] && break
    sleep .05
done
[[ $(own kovan display-message -pt '=third:' '#{window_index}') == 0 ]] || fail 'focus after move'
echo 'PASS  a sidebar follows a moved window and stays with its session on a link'
