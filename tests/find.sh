#!/usr/bin/env bash
# `kovan find PIN`: a word in what lies above the screen of a pane. Two private servers: in the inner one stands a program that
# writes down every byte it gets, the outer one is the terminal of whoever searches.
set -euo pipefail
fail() { echo "FAIL  find: $*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
bin=${KOVAN_BIN:?}
dir=$(mktemp -d "${TMPDIR:-/tmp}/kv-find.XXXXXX")
export HOME="$dir" XDG_STATE_HOME="$dir/state" XDG_RUNTIME_DIR="$dir" TMUX_TMPDIR="$dir"
export TERM=xterm-256color SHELL=/bin/sh LC_ALL=C.UTF-8 KOVAN_LANGUAGE=en
s="$dir/source" v="$dir/terminal"
inner() { tmux -S "$s" "$@"; }
outer() { tmux -S "$v" "$@"; }
cleanup() {
    for name in page view keep; do outer kill-session -t "=$name" 2>/dev/null || true; done
    inner kill-session -t '=work' 2>/dev/null || true
}
trap cleanup EXIT
echo 'set-option -g status off ; set-option -g window-size manual ; set-option -g default-size 80x12
set-option -g history-limit 200000 ; set-option -g remain-on-exit off' > "$dir/conf"
inner -f "$dir/conf" new-session -d -s work -x 80 -y 12 "stty raw -echo; exec cat > '$dir/typed'"
tty=$(inner display-message -pt %0 '#{pane_tty}')
pin=$(inner display-message -pt %0 '#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}' | tr -d '@$%')
outer -f "$dir/conf" new-session -d -s keep -x 80 -y 12 /bin/cat
page() {
    outer new-session -d -s page -x "${1:-80}" -y 12 /usr/bin/env -u TMUX -u TMUX_PANE /bin/sh -c \
        '"$1" -S "$2" find "$3" --follow-pane 2>"$4"; echo "$?" > "$5"' sh "$bin" "$s" "$pin" "$dir/said" "$dir/code"
}
page_with() {
    outer new-session -d -s page -x 80 -y 12 /usr/bin/env -u TMUX -u TMUX_PANE /bin/sh -c \
        '"$1" -S "$2" find "$3" --follow-pane "$6" 2>"$4"; echo "$?" > "$5"' sh "$1" "$s" "$pin" "$dir/said" "$dir/code" "$2"
}
rows() { outer capture-pane -p -t '=page:'; }
bar() { rows | tail -1; }
key() { outer send-keys -t '=page:' "$@"; }
until_is() {
    local n
    for n in {1..200}; do
        if "$1" 2>/dev/null | grep -qF -- "$2"; then return; fi
        sleep .05
    done
    rows >&2 || true
    fail "$3: no '$2'"
}
ended() {
    local n
    for n in {1..100}; do
        if ! outer has-session -t '=page' 2>/dev/null; then return; fi
        sleep .05
    done
    fail "$1: it did not end"
}
# The searches in this pane that run, by their numbers.
searches() { ps -eo pid,args | awk -v end="find $pin --follow-pane" '!/\/bin\/sh|awk/ && substr($0, length($0) - length(end) + 1) == end { print $1 }'; }
lines=${KOVAN_FIND_LINES:-20000}
address='https://example.invalid/a/long/way/over/two/rows/of/this/terminal/of/eighty/columns?needle=yes#end'
seq -f 'line %.0f' 1 "$lines" | sed "s|^line 777\$|$(printf '\033[31m')$address$(printf '\033[0m')|; s|^line 9000\$|a Needle here|; s/\$/$(printf '\r')/" > "$tty"
total=$((lines + 1))
shown=$(printf "%'d" "$total" | LC_ALL=C sed 's/\([0-9]\)\([0-9]\{3\}\)$/\1,\2/')
for n in {1..100}; do [[ $(inner capture-pane -pt %0) == *"line $lines"* ]] && break; sleep .05; done

page
until_is bar 'lines, ' 'the end of the reading'
until_is bar "$shown lines" 'all lines'
rows | grep -qx "line $lines" || fail 'it does not begin with the newest line'
echo "PASS  $total lines are read, and the newest stand there"
key -l 'needle'
until_is bar '1 / 2' 'two matches'
until_is rows 'a Needle here' 'the newest match'
key Enter
until_is bar '2 / 2' 'the older match'
until_is rows 'example.invalid' 'the older match'
outer capture-pane -pJ -t '=page:' | sed 's/ *$//' | grep -qxF "$address" || fail 'the long line is not one line'
echo 'PASS  a match over two rows, and the line is copied whole'
key C-n
until_is bar '1 / 2' 'the newer one'
key C-u
key -l 'Needle'
until_is bar '1 / 1' 'a capital letter means just that'
key C-u
key -l 'no such word'
until_is bar 'no such word' 'the blanks between words'
until_is bar 'not found' 'nothing'
echo 'PASS  up, down, capital letters, nothing'

# It holds the moment in which it began, until somebody asks anew.
key C-u
key Home
until_is rows 'line 1' 'the first line'
top=$(rows | head -1)
printf 'later %s\r\n' 1 2 3 > "$tty"
sleep .5
bar | grep -qF "$shown lines" || fail 'new lines came by themselves'
key C-r
until_is bar "$(sed 's/,//' <<<"$shown" | awk '{ n = $1 + 3; printf "%d,%03d lines", n / 1000, n % 1000 }')" 'read anew'
[[ $(rows | head -1) == "$top" ]] || fail 'another line stands there after the reading'
echo 'PASS  read anew, at the same line'

# Whatever is typed and pasted here stands in no pane, and in no list of processes.
word='a word that nobody else has to know'
outer set-buffer -b one "$word"$'\n''second line'
outer paste-buffer -p -b one -t '=page:'
until_is bar "$word" 'the paste'
! ps -eo args | grep -F "$word" | grep -vqF grep || fail 'the word stands in the list of processes'
for n in {1..200}; do key -l 'x' 2>/dev/null; done
key Up Up PageUp PageDown End Home Enter Enter C-n
key Escape
ended 'Escape'
[[ $(cat "$dir/code") == 0 && ! -s "$dir/said" ]] || fail "Escape: $(cat "$dir/code" "$dir/said")"
page
key -l 'half a wo'
until_is bar 'half a wo' 'typed'
kill -KILL "$(searches)"
ended 'killed'
[[ ! -s "$dir/typed" ]] || fail "the pane got $(wc -c < "$dir/typed") bytes"
echo 'PASS  the pane got 0 bytes: 200 letters, a paste, keys, Escape, a kill'

# The terminal goes while somebody searches: a tab that is closed, a line that breaks. Also where nobody hears that it went.
for hears in - "''"; do
    outer new-session -d -s page -x 80 -y 12 /usr/bin/env -u TMUX -u TMUX_PANE /bin/sh -c \
        "trap $hears HUP; exec \"\$1\" -S \"\$2\" find \"\$3\" --follow-pane" sh "$bin" "$s" "$pin"
    key -l 'line'
    until_is bar 'line' 'before the terminal goes'
    alive=$(searches)
    [[ -n $alive ]] || fail 'no search is there'
    outer kill-session -t '=page'
    for n in {1..40}; do [[ -z $(searches) ]] && break; sleep .05; done
    if [[ -n $(searches) ]]; then
        kill -KILL $alive
        fail "the terminal has gone (HUP: $hears), and the search runs on"
    fi
done
echo 'PASS  it ends with its terminal'

# A pane that writes on while somebody reads it.
( for n in {1..4000}; do printf 'quick %s\r\n' "$n"; done > "$tty" ) &
page
key -l 'line 12345'
until_is rows 'line 12345' 'a match while the pane writes'
until_is bar '1 / 1 ' 'a match while the pane writes'
wait
key Escape
ended 'while the pane writes'
echo 'PASS  a pane that writes on'

# A program that has the other screen keeps its own lines.
printf '\033[?1049h\033[2J\033[Hits own needle' > "$tty"
page
until_is bar 'keeps its own' 'the other screen'
key -l 'needle'
until_is rows 'its own needle' 'the other screen'
key Escape
ended 'the other screen'
printf '\033[?1049l' > "$tty"

# By the grant of an operator: that very session of that very server, and nothing without a grant.
mkdir -p "$dir/end/bin" "$dir/end/lib/kovan"
cp "$bin" "$dir/end/bin/kovan"
cp "$(dirname "$bin")/../core/tmux" "$dir/end/lib/kovan/tmux"
chmod 700 "$dir/end/bin/kovan"
grant="$dir/end/lib/kovan/machine-operator.toml"
allow() {
    printf 'socket = "%s"\nkeyboard = true\nsessions = ["%s"]\n' "$1" "$2" > "$grant"
    chmod 600 "$grant"
}
by_grant() { page_with "$dir/end/bin/kovan" --operator; }
by_grant
ended 'no grant'
[[ -s "$dir/said" && $(cat "$dir/code") != 0 ]] || fail 'a search without a grant'
allow "$s" other
by_grant
ended 'a grant for another session'
grep -q 'not authorized' "$dir/said" || fail "another session: $(cat "$dir/said")"
allow "$v" work
by_grant
ended 'a grant for another server'
[[ $(cat "$dir/code") != 0 ]] || fail 'a grant for another server was taken'
allow "$s" work
by_grant
until_is bar 'lines, ' 'with the grant'
key -l 'line 12345'
until_is rows 'line 12345' 'with the grant'
# It is looked at anew with each reading.
allow "$s" other
key C-r
until_is bar 'not authorized' 'the grant has gone'
key Escape
ended 'the grant has gone'
echo 'PASS  by the grant of an operator'

# A narrow terminal, a wrong pane, one that has gone, no terminal at all.
page 30
until_is bar 'Find:' 'a narrow terminal'
key Escape
ended 'a narrow terminal'
for wrong in 1.2.3.4.5.6 nonsense "${pin%.*}.1"; do
    ! "$bin" -S "$s" find "$wrong" </dev/null >/dev/null 2>"$dir/said" || fail "$wrong was taken"
    [[ -s "$dir/said" ]] || fail "$wrong: no word"
done
page
until_is bar 'lines, ' 'before the pane goes'
inner kill-session -t '=work'
key C-r
until_is bar 'Find:' 'the pane has gone'
sleep .5
! bar | grep -q 'lines, ' || fail 'the pane has gone, and the page says nothing'
key Escape
ended 'the pane has gone'
[[ ! -s "$dir/typed" ]] || fail 'the pane got something'
echo 'PASS  the other screen, a narrow terminal, a wrong pane, one that has gone'
