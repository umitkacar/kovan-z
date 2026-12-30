#!/usr/bin/env bash
# Test-only servers: the screen, a real KOVAN session, cat panes and private layouts.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE
export KOVAN_LANGUAGE=en
source "$(dirname "$0")/test-root.sh"
test_root kv-rail
source_socket="$root/source.sock"
display="$root/display.sock"
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
export HOME="$root" SHELL=/bin/sh TERM=xterm-256color
export TMUX_TMPDIR="$root"
source "$(dirname "$0")/own-server.sh"
personal=
cleanup() {
    if [[ -n $personal ]]; then
        own kovan-desk-race kill-session -t '=desk' 2>/dev/null || true
        own glass kill-session -t '=view' 2>/dev/null || true
        own kovan kill-session -t '=garden' 2>/dev/null || true
    fi
    if [[ -S "$display" ]]; then tmux -S "$display" kill-session -t '=display' 2>/dev/null || true; fi
    if [[ -S "$source_socket" ]]; then
        tmux -S "$source_socket" kill-session -t '=studio' 2>/dev/null || true
        tmux -S "$source_socket" kill-session -t '=other' 2>/dev/null || true
    fi
}
trap cleanup EXIT
# A real sidebar shares its window with the shell. The desk must list the shell just once.
if [[ ${1:-} != operator ]]; then
    personal=yes
    "$bin" -L kovan start --detach garden >/dev/null
    own kovan resize-window -t '=garden:' -x 100 -y 24
    own kovan set-option -pt '=garden:' @kovan-name CITRUS
    for try in {1..100}; do
        if [[ $(own kovan capture-pane -pt '=garden:.0') == *CITRUS* ]]; then break; fi
        sleep .05
    done
    [[ $(own kovan capture-pane -pt '=garden:.0') == *CITRUS* ]] || fail "no shared list"
    picture() { own glass capture-pane -p -t '=view:'; }
    press() { own glass send-keys -t '=view:' "$@"; }
    lists() { picture | awk '{n+=gsub(/CITRUS/,"")} END{print n}'; }
    wait_lists() {
        for try in {1..100}; do
            if [[ $(lists) == "$1" ]]; then return; fi
            sleep .05
        done
        fail "expected $1 list entries, saw $(lists)"
    }
    # Refuse a synchronized window before the desk opens. Leave the reason in the caller's terminal.
    own kovan set-window-option -t '=garden:' synchronize-panes on
    own glass -f /dev/null new-session -d -s view -x 160 -y 34 /usr/bin/env -u TMUX -u TMUX_PANE \
        /bin/sh -c '"$1" -L kovan -t garden desk --interactive; echo "desk-returned-$?"; exec cat' test "$bin"
    for i in {1..100}; do
        if [[ $(picture) == *desk-returned-* ]]; then break; fi
        sleep .05
    done
    [[ $(picture) == *synchronize-panes*desk-returned-[1-9]* ]] || fail "desk trapped the caller: $(picture)"
    [[ -z $(own kovan list-clients -F '#{client_pid}') ]] || fail 'attached to synchronized source'
    own glass kill-session -t '=view'

    # Race control. Run the real viewer to failure before starting the real rail.
    socket=$(own kovan display-message -pt '=garden:' '#{socket_path}')
    pin=$("$bin" -L kovan machine-inventory | jq -er '.panes[] | select(.name=="CITRUS") | .pin | [.server,.started,.session,.window,.pane,.pid] | join(".")')
    core=$(command -v tmux)
    desk=kovan-desk-race
    own "$desk" -f /dev/null new-session -d -s desk -x 160 -y 34 /usr/bin/env -u TMUX -u TMUX_PANE "$bin" -S "$socket" machine-join "$pin" --interactive --own-window --follow-pane --beside --last \; set-option -p remain-on-exit failed
    for i in {1..100}; do
        if [[ $(own "$desk" display-message -pt '=desk:' '#{pane_dead}') == 1 && $(own "$desk" capture-pane -S - -pt '=desk:') == *synchronize-panes* ]]; then break; fi
        sleep .05
    done
    [[ $(own "$desk" display-message -pt '=desk:' '#{pane_dead}:#{pane_pid}') == '1:' ]] || fail 'no failed first viewer'
    [[ $(own "$desk" capture-pane -S - -pt '=desk:') == *synchronize-panes* ]] || fail "wrong refusal"
    own "$desk" split-window -bhd -l 38 -t '=desk:' "$bin" internal-rail "$socket" - "$pin" \; bind-key -n F9 select-pane -t :.0
    display_socket=$(own "$desk" display-message -p '#{socket_path}')
    own glass -f /dev/null new-session -d -s view -x 160 -y 34 /usr/bin/env -u TMUX -u TMUX_PANE /bin/sh -c '"$1" -S "$2" attach-session -t desk; echo RAIL-EXITED; exec cat' test "$core" "$display_socket"
    for i in {1..80}; do
        if [[ $(picture) == *CITRUS* ]]; then break; fi
        sleep .05
    done
    [[ $(picture) == *CITRUS* ]] || fail "rail missing after early refusal"
    [[ -z $(own kovan list-clients -F '#{client_pid}') ]] || fail 'attached to synchronized source'
    press F9 q
    for i in {1..100}; do
        if [[ $(picture) == *RAIL-EXITED* ]]; then break; fi
        sleep .05
    done
    [[ $(picture) == *RAIL-EXITED* ]] || fail "cannot leave after early refusal"
    own "$desk" kill-session -t '=desk'
    echo 'PASS  rail remains usable after early refusal'
    own glass kill-session -t '=view'
    own kovan set-window-option -t '=garden:' synchronize-panes off
    own glass -f /dev/null new-session -d -s view -x 160 -y 34 /usr/bin/env -u TMUX -u TMUX_PANE "$bin" -L kovan -t garden desk --interactive
    for try in {1..100}; do
        if [[ $(picture) == *CITRUS* ]]; then break; fi
        sleep .05
    done
    press 'echo RIGHT-READY' Enter
    for try in {1..100}; do
        if [[ $(picture) == *RIGHT-READY* ]]; then break; fi
        sleep .05
    done
    [[ $(picture) == *RIGHT-READY* ]] || fail "working pane not shown"
    wait_lists 1
    [[ -z $(own kovan list-clients -F '#{client_pid}') ]] || fail "attached to the whole session"
    [[ $(picture) == *'w Window'* ]] || fail "the toggle is missing from the rail"
    before_layout=$(own kovan display-message -pt '=garden:' '#{window_layout} #{pane_id}')
    # Another desk must not displace the first, even without a source client.
    own glass new-window -d -t '=view:' -n duplicate /usr/bin/env -u TMUX -u TMUX_PANE /bin/sh -c '"$1" -L kovan desk --interactive; exec cat' sh "$bin"
    for try in {1..100}; do
        if [[ $(own glass capture-pane -pt '=view:duplicate') == *'already open'* ]]; then break; fi
        sleep .05
    done
    [[ $(own glass capture-pane -pt '=view:duplicate') == *'already open'* ]] || fail "second desk not refused"
    [[ $(own kovan display-message -pt '=garden:' '#{window_layout} #{pane_id}') == "$before_layout" ]] || fail "source changed"
    # Refuse a window that might retarget keys. Keep the current pane usable.
    own kovan set-option -t '=garden:' detach-on-destroy off
    press F9 w
    for try in {1..100}; do
        if [[ $(picture) == *'Open:'* ]]; then break; fi
        sleep .05
    done
    [[ $(picture) == *'Open:'* ]] || fail "no refusal on unsafe attachment"
    press F10 'echo STILL-HERE' Enter
    for try in {1..100}; do
        if [[ $(picture) == *STILL-HERE* ]]; then break; fi
        sleep .05
    done
    [[ $(picture) == *STILL-HERE* ]] || fail "refusal lost the working pane"
    own kovan set-option -t '=garden:' detach-on-destroy on
    press F9 w
    wait_lists 2
    press F9 w
    wait_lists 1
    [[ $(own kovan list-panes -t '=garden:' -F '#{?@kovan-sidebar,side,shell}') == $'side\nshell' ]] || fail "shared sidebar lost"
    # Open another pane without changing the shared window's selection.
    other=$(own kovan split-window -d -v -t '=garden:' -P -F '#{pane_id}' /bin/cat -u)
    own kovan set-option -pt "$other" @kovan-name PEAR
    before_layout=$(own kovan display-message -pt '=garden:' '#{window_layout} #{pane_id}')
    press F9 / PEAR
    for try in {1..120}; do
        if [[ $(picture) == *PEAR*SHELL* ]]; then break; fi
        sleep .05
    done
    press Enter
    for try in {1..100}; do
        if [[ $(picture) == *'▶ PEAR'* ]]; then break; fi
        sleep .05
    done
    [[ $(picture) == *'▶ PEAR'* ]] || fail "did not select the split"
    press -l to-pear
    for try in {1..100}; do
        if [[ $(own kovan capture-pane -pt "$other") == to-pear* ]]; then break; fi
        sleep .05
    done
    [[ $(own kovan capture-pane -pt "$other") == to-pear* ]] || fail "key missed the selected split"
    [[ $(own kovan display-message -pt '=garden:' '#{window_layout} #{pane_id}') == "$before_layout" ]] || fail "source moved"
    [[ $(own kovan capture-pane -pt '=garden:') != *to-pear* ]] || fail "key leaked to the shared selection"
    # Ending the selected pane closes the desk instead of giving its keys to the shell.
    original=$(own glass display-message -pt '=view:' '#{window_id}')
    own kovan kill-pane -t "$other"
    for try in {1..150}; do
        if [[ $(own glass list-windows -t '=view' -F '#{window_id}') != *"$original"* ]]; then break; fi
        sleep .05
    done
    remaining=$(own glass list-windows -t '=view' -F '#{window_name}')
    [[ $remaining == duplicate ]] || fail "desk stayed after pane exit: $remaining"
    echo "PASS  one list, whole window on request, shared sidebar kept, split receives keys alone"
fi
tmux -S "$source_socket" -f /dev/null new-session -d -s studio -n first -x 100 -y 24 /bin/cat -u
tmux -S "$source_socket" new-session -d -s other -n second -x 100 -y 24 /bin/cat -u
tmux -S "$source_socket" new-window -d -t studio: -n third /bin/cat -u
ids() { tmux -S "$source_socket" list-panes -a -F '#{pane_id} #{pane_pid}' | sort; }
before=$(ids)
args=(--interactive)
if [[ ${1:-} == operator ]]; then
    # Keep the negative control permanently unconfigured, even on repeat runs.
    for prefix in "$root/without-grant" "$root/install"; do
        refresh_pair "$bin" "$prefix"
        bash scripts/install.sh "$bin" "$prefix" >/dev/null
        printf 'socket = "%s"\nfile = "%s"\n' "$source_socket" "$root/observations.json" > "$prefix/lib/kovan/activity.toml"
    done
    [[ ! -e $root/without-grant/lib/kovan/operator.toml ]] || fail "unexpected grant"
    bin="$root/without-grant/bin/kovan"
    grant="$root/install/lib/kovan/operator.toml"
    printf '[[group]]\nname="Local"\nsession="studio"\n' > "$root/groups.toml"
    args=(--operator --groups "$root/groups.toml")
    deny() {
        tmux -S "$display" -f /dev/null new-session -d -s display -x 140 -y 32 \
            /usr/bin/env -u TMUX -u TMUX_PANE "$bin" -S "$source_socket" -t studio desk "$@"
        for try in {1..80}; do
            if ! tmux -S "$display" has-session -t '=display' 2>/dev/null; then break; fi
            sleep .05
        done
        if tmux -S "$display" has-session -t '=display' 2>/dev/null; then exit 1; fi
        [[ -z $(tmux -S "$source_socket" list-clients -F '#{client_pid}') ]] || fail
    }
    deny "${args[@]}"
    bin="$root/install/bin/kovan"
    printf 'socket = "%s"\nkeyboard = true\n' "$root/wrong.sock" > "$grant"
    chmod 600 "$grant"
    deny "${args[@]}"
    printf 'socket = "%s"\nkeyboard = true\n' "$source_socket" > "$grant"
    chmod 644 "$grant"
    deny "${args[@]}"
    chmod 600 "$grant"
    deny --interactive
    echo 'PASS  no grant, wrong socket, exposed file and ordinary interactive mode refused'
fi
tmux -S "$display" -f /dev/null new-session -d -s display -x 140 -y 32 \
    /usr/bin/env -u TMUX -u TMUX_PANE "$bin" -S "$source_socket" -t studio desk "${args[@]}"
screen() { tmux -S "$display" capture-pane -p -t '=display:'; }
wait_text() {
    for try in {1..120}; do
        if [[ $(screen) == *"$1"* ]]; then return 0; fi
        sleep .05
    done
    screen
    echo "Missing marker $1" >&2
    return 1
}
input() { tmux -S "$display" send-keys -t '=display:' "$@"; }
wait_text KOVAN
# The right terminal's status line already shows "third" before discovery.
# Only the rail can show the window in the other session.
wait_text second
if [[ ${1:-} != operator ]]; then
    # The personal desk has no attached client until we request a whole window.
    [[ -z $(tmux -S "$source_socket" list-clients -F '#{client_pid}') ]] || fail "unexpected client"
    input F9 w
    for try in {1..100}; do
        if [[ -n $(tmux -S "$source_socket" list-clients -F '#{client_pid}') ]]; then break; fi
        sleep .05
    done
fi
client=$(tmux -S "$source_socket" list-clients -F '#{client_pid}')
[[ -n "$client" ]] || fail
flags=$(tmux -S "$source_socket" list-clients -F '#{client_flags}')
[[ $flags == *ignore-size* && $flags != *read-only* ]] || fail
if [[ ${1:-} == operator ]]; then
    input / first
    wait_text "/ first"
    [[ -z $(tmux -S "$source_socket" capture-pane -p -t studio:first) ]] || fail
    input Enter
    sleep .15
fi
for i in first second third; do
    if [[ "$i" != first ]]; then
        input F9
        sleep .15
        input / "$i"
        wait_text "/ $i"
        input Enter
    fi
    for try in {1..80}; do
        now=$(tmux -S "$source_socket" list-clients -F '#{client_pid} #{window_name}')
        [[ "$now" == "$client $i" ]] && break
        sleep .05
    done
    [[ "$now" == "$client $i" ]] || fail
    sleep .1
    input -l "typed-$i"
    wait_text "typed-$i"
    wait_text KOVAN
done
for item in studio:first studio:third other:second; do
    [[ $(tmux -S "$source_socket" capture-pane -p -t "$item") == "typed-${item#*:}" ]] || fail
done
# F9 and F10 name a side. Pressed again they stay there, so no key for the rail reaches an agent.
input F10
input F10
sleep .15
input -l " twice"
wait_text "typed-third twice"
input F9
input F9
sleep .15
input / first
wait_text "/ first"
[[ $(tmux -S "$source_socket" capture-pane -p -t studio:third) == "typed-third twice" ]] || fail "a key for the rail reached the terminal"
# The desk's own menu can zoom the terminal. F9 still leads back to the rail.
input F10
sleep .15
pid=$(tmux -S "$display" display-message -p -t '=display:' '#{pane_pid}')
own=$(ps -ax -o ppid=,args= | awk -v p="$pid" '$1==p {for (i=2;i<NF;i++) if ($i=="-L") print $(i+1)}')
[[ $own == kovan-desk-* ]] || fail "the server of the desk was not found: $own"
tmux -L "$own" resize-pane -Z -t desk:.1
input F9
sleep .15
[[ $(tmux -L "$own" display-message -p -t desk: '#{pane_index} #{window_zoomed_flag}') == '0 0' ]] || fail "F9 stays in a zoomed terminal"
# A window that was too narrow for a while gets the rail back at its own width.
rail_is() {
    for try in {1..120}; do
        [[ $(tmux -L "$own" display-message -p -t desk:.0 '#{pane_width}') == "$1" ]] && return 0
        sleep .05
    done
    return 1
}
rail_is 38 || fail "the rail does not begin with 38 columns"
tmux -S "$display" resize-window -t '=display:' -x 50 -y 32
sleep 3
tmux -S "$display" resize-window -t '=display:' -x 140 -y 32
rail_is 38 || fail "the rail stays at $(tmux -L "$own" display-message -p -t desk:.0 '#{pane_width}') columns behind a narrow window"
input F10
sleep .15
input C-b d
for try in {1..100}; do
    [[ -z $(tmux -S "$source_socket" list-clients -F '#{client_pid}') ]] && break
    sleep .05
done
[[ -z $(tmux -S "$source_socket" list-clients -F '#{client_pid}') ]] || fail
[[ $(ids) == "$before" ]] || fail
echo "PASS  persistent rail, three distinct input paths, same client and preserved sources"
# #175: the same desk in Turkish, chosen by KOVAN_LANGUAGE.
for try in {1..100}; do
    tmux -S "$display" has-session -t '=display' 2>/dev/null || break
    sleep .05
done
tmux -S "$display" kill-session -t '=display' 2>/dev/null || true
tmux -S "$display" -f /dev/null new-session -d -s display -x 140 -y 32 \
    /usr/bin/env -u TMUX -u TMUX_PANE KOVAN_LANGUAGE=tr "$bin" -S "$source_socket" -t studio desk "${args[@]}"
wait_text panel || fail "no Turkish pane count"
wait_text "Tuşlar" || fail "no Turkish rail footer"
[[ $(screen) != *" panes"* ]] || fail "English pane count in a Turkish desk"
echo "PASS  the desk speaks Turkish with KOVAN_LANGUAGE=tr"
