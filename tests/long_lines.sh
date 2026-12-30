#!/usr/bin/env bash
# A line that is longer than the terminal, seen through a view of its own: the terminal has to know that its rows are ONE
# line, so that a command is copied whole. Two private servers: in the inner one stands the line, the outer one is the terminal.
# `capture-pane -J` of the outer one joins the rows that the terminal takes for one line.
set -euo pipefail
fail() { echo "FAIL  long lines: $*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
bin=${KOVAN_BIN:?}
dir=$(mktemp -d "${TMPDIR:-/tmp}/kv-long.XXXXXX")
export HOME="$dir" XDG_STATE_HOME="$dir/state" XDG_RUNTIME_DIR="$dir" TMUX_TMPDIR="$dir"
export TERM=xterm-256color SHELL=/bin/sh LC_ALL=C.UTF-8 KOVAN_LANGUAGE=en
s="$dir/source" v="$dir/terminal"
inner() { tmux -S "$s" "$@"; }
outer() { tmux -S "$v" "$@"; }
cleanup() {
    outer kill-session -t '=view' 2>/dev/null || true
    inner kill-session -t '=work' 2>/dev/null || true
}
trap cleanup EXIT
size=(-x 40 -y 12)
quiet='set-option -g status off ; set-option -g window-size manual ; set-option -g default-size 40x12'
echo "$quiet" > "$dir/conf"
inner -f "$dir/conf" new-session -d -s work "${size[@]}" "stty raw -echo; exec cat > '$dir/typed'"
tty=$(inner display-message -pt %0 '#{pane_tty}')
pin=$(inner display-message -pt %0 '#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}' | tr -d '@$%')
outer -f "$dir/conf" new-session -d -s view "${size[@]}" /usr/bin/env -u TMUX -u TMUX_PANE \
    "$bin" -S "$s" machine-join "$pin" --interactive --own-window --follow-pane
say() { printf "$@" > "$tty"; }
rows() { outer capture-pane -p -t '=view:'; }
# tmux keeps the blanks at the end when it joins.
line() { outer capture-pane -p -J -t '=view:' | sed 's/ *$//'; }
# The picture is the one of the pane, cell for cell, colours too. A view leaves plain blanks at the end of a row out.
seen() { outer capture-pane -epN -t '=view:' | sed 's/ *$//'; }
there() { inner capture-pane -epN -t %0 | sed 's/ *$//'; }
same() {
    local n
    for n in {1..80}; do
        if [[ $(seen) == "$(there)" ]]; then return; fi
        sleep .05
    done
    diff <(seen) <(there) >&2 || true
    fail "$1: the picture is another one"
}
one() { same "$1"; line | grep -qxF -- "$2" || { line >&2; fail "$1: not one line"; }; echo "PASS  $1"; }
two() { same "$1"; ! line | grep -qF -- "$2" || fail "$1: one line that is none"; echo "PASS  $1"; }

# 81 letters and more: three rows of the terminal.
long='curl --fail https://example.invalid/a/very/long/way/that/goes/over/three/rows?of=this&terminal=yes#end'
say '%s\r\n' "$long"
one 'a command over three rows is one line' "$long"
say '\033[2J\033[H\033[31mred %s\033[0m\r\nnext' "$long"
one 'with a colour that goes over the end of the row' "red $long"
two 'a row that ends by itself is not joined with the next' '#endnext'

# Somebody types at the end of it, and takes letters away again.
say '\033[2J\033[H%s' "${long:0:39}"
same 'before the end'
say '%s' "${long:39:1}"
same 'at the end'
say '%s' "${long:40:1}"
one 'the letter that goes over the end' "${long:0:41}"
say '%s' "${long:41}"
one 'and the rest of the line' "$long"

# Exactly the width of the terminal, then a new line: two lines.
say '\033[2J\033[H%s\r\n%s' "${long:0:40}" 'second'
two 'a full row and a line of its own' "${long:0:40}second"
# Joined, and then written anew as two lines.
say '\033[2J\033[H%s' "${long:0:60}"
one 'one line, before it changes' "${long:0:60}"
say '\033[H\033[2K%s\r\n\033[2K%s' 'short' "${long:40:20}"
two 'the same rows as two lines' "short${long:40:5}"

# Blanks at the end of a row belong to the line.
gap="$(printf '%-38s' 'echo')  \"a b\""
say '\033[2J\033[H%s' "$gap"
one 'blanks at the end of the row are kept' "$gap"

# Wide letters: with one letter before them the last one of a row has no room.
wide='漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字'
say '\033[2J\033[H%s' "$wide"
one 'wide letters' "$wide"
say '\033[2J\033[Hx%s' "$wide"
same 'wide letters with one cell left over'
[[ $(line | head -1 | tr -d ' ') == "x$wide" ]] || fail 'wide letters with one cell left over: not one line'
echo 'PASS  wide letters with one cell left over'
marked=$(printf 'e\u0301%.0s' {1..50})
say '\033[2J\033[H%s' "$marked"
one 'letters with a mark on them' "$marked"

# A line that is longer than the whole terminal, and one in the last row.
huge=$(printf '%05d-' {1..90})
say '\033[2J\033[H%s' "$huge"
same 'a line that fills the terminal'
[[ $(line | wc -l) -eq 1 && $huge == *"$(line)" ]] || fail 'a line that fills the terminal: not one line'
echo 'PASS  a line that fills the terminal'

# In the past. The last row there is a word of the view and no part of the line.
say '\r\n%s\r\n' "$long"
for n in {1..30}; do say 'later %s\r\n' "$n"; done
same 'later'
for n in {1..5}; do
    outer send-keys -t '=view:' -H 1b 5b 35 3b 32 7e
    sleep .3
    if line | grep -qxF -- "$long"; then found=1; break; fi
done
[[ ${found:-} ]] || { rows >&2; fail 'a line of the past is not one line'; }
rows | tail -1 | grep -q 'back' || { rows >&2; fail 'the last row does not say that this is the past'; }
echo 'PASS  a line of the past is one line'
[[ ! -s "$dir/typed" ]] || fail 'something reached the pane'

# A terminal that is wider or narrower than the pane sees the same rows, and joins none.
outer send-keys -t '=view:' q
sleep .3
say '\033[2J\033[H%s' "$long"
same 'again the present'
outer resize-window -t '=view:' -x 50 -y 12
for n in {1..60}; do rows | grep -qxF -- "${long:0:40}" && break; sleep .05; done
line | grep -qxF -- "${long:0:40}" || { line >&2; fail 'a wider terminal joins rows'; }
echo 'PASS  a wider terminal joins nothing'
