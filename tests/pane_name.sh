#!/usr/bin/env bash
# kovan name: what a person calls one pane. Two agents in one folder on a private server, and a second server with a grant.
set -euo pipefail
source "$(dirname "$0")/stand-in.sh"
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
dir=$(mktemp -d "${TMPDIR:-/tmp}/kv-name.XXXXXX")
export HOME="$dir" SHELL=/bin/sh TERM=xterm-256color XDG_RUNTIME_DIR="$dir"
socket="$dir/s"
trap 'if [[ -S $socket ]]; then for n in work closed; do tmux -S "$socket" kill-session -t "=$n" 2>/dev/null || true; done; fi' EXIT
built=$(realpath "${KOVAN_BIN:-"$PWD/target/debug/kovan"}")
# A grant belongs to an installation, so the program needs one of its own.
bin="$dir/end/bin/kovan" grant="$dir/end/lib/kovan/machine-operator.toml"
mkdir -p "$dir/end/bin" "$dir/end/lib/kovan" "$dir/bin" "$dir/shop"
cp "$built" "$bin"
cp "$(dirname "$built")/../core/tmux" "$dir/end/lib/kovan/tmux"
stand_in "$dir/bin/claude"
agent="'$dir/bin/claude' -c 'stty -echo; cat > \"\$0\"' "

tmux -S "$socket" -f /dev/null new-session -d -s work -n one -x 100 -y 30 -c "$dir/shop" "$agent '$dir/heard-one'"
tmux -S "$socket" new-window -d -t work: -n two -c "$dir/shop" "$agent '$dir/heard-two'"
tmux -S "$socket" new-session -d -s closed -n three -x 100 -y 30 /bin/cat
pin() { tmux -S "$socket" display-message -p -t "$1" '#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}'; }
one=$(pin '=work:one') two=$(pin '=work:two')
names() { "$bin" -S "$socket" snapshot --names | jq -r '[.panes[]|select(.session=="work")|.name]|join("|")'; }
option() { tmux -S "$socket" show-options -pqv -t "$1" @kovan-name; }
takes() { # PIN TEXT
    "$bin" -S "$socket" name "$@" > "$dir/out" 2> "$dir/err" || fail "$*: $(cat "$dir/err")"
    [[ ! -s $dir/out && ! -s $dir/err ]] || fail "$*: a word that nobody asked for: $(cat "$dir/out" "$dir/err")"
}
refuses() { # WHY PIN TEXT: exit 1, the reason, and both names as they were
    local why=$1 rc=0 before
    shift
    before="$(option '=work:one')|$(option '=work:two')"
    "$bin" -S "$socket" name "$@" > "$dir/out" 2> "$dir/err" || rc=$?
    [[ $rc -eq 1 && ! -s $dir/out && -s $dir/err ]] || fail "$*: exit $rc"
    grep -qF -- "$why" "$dir/err" || fail "$*: $(cat "$dir/err")"
    [[ "$(option '=work:one')|$(option '=work:two')" == "$before" ]] || fail "$*: refused, and a name is another one"
}

# 1: the name is of that one pane, wherever KOVAN shows a name.
for _ in {1..100}; do [[ $(names) == *claude*claude* ]] && break; sleep 0.05; done
[[ $(names) != *ödeme* ]] || fail "it has the name before"
takes "$one" "ödeme sayfası"
[[ $(option '=work:one') == "ödeme sayfası" && -z $(option '=work:two') ]] || fail "the options: $(option '=work:one') $(option '=work:two')"
[[ $(names) == "ödeme sayfası|"* && $(names) != *"|ödeme"* ]] || fail "the names: $(names)"
"$bin" -S "$socket" -t work list | jq -e '[.[]|select(.name=="ödeme sayfası")]|length==1' >/dev/null || fail "kovan list has another name"
echo "PASS  1 one pane has the name, the one beside it in the same folder has not"

# 2: letter for letter, whatever tmux or a shell could read in it.
for text in '#{pid} #(touch x)' '$(touch x) `touch x`' "it's \"mine\"" "a' ; set-option -p @kovan-name b ; '" '~/x \u0041 \' '{ %if 1' "'" 'one; two' '\;' '-x' '支付 👩‍💻' "$(printf 'ğ%.0s' {1..64})"; do
    if [[ $text == '\;' ]]; then refuses "cannot end in ';'" "$two" "$text"; continue; fi
    takes "$two" "$text"
    [[ $(option '=work:two') == "$text" ]] || fail "$text became $(option '=work:two')"
done
takes "$two" "  tests  "
[[ $(option '=work:two') == tests ]] || fail "blanks around it: $(option '=work:two')"
[[ -z $(find "$dir" -name x) ]] || fail "a name was run"
echo "PASS  2 a name is taken letter for letter, and nothing in it is a command"

# 3: refused with the reason, and never mended.
refuses "can be seen" "$one" ""
refuses "can be seen" "$one" "   "
refuses "at most 64" "$one" "$(printf 'a%.0s' {1..65})"
refuses "control" "$one" $'a\nb'
refuses "control" "$one" $'a\tb'
refuses "direction" "$one" $'a\xe2\x80\xaeb'
refuses "cannot end in ';'" "$one" "review;"
refuses "use kovan name" "$one"
refuses "use kovan name" "$one" --colour
refuses "use kovan name" "$one" " --clear"
refuses "use kovan name" "$one" a b
refuses "use kovan name" "$one" --input
refuses "use kovan name" "$one" --input 6 7
echo "PASS  3 what cannot be a name is refused, and the old name stays"

# 4: the pin says which pane. Another server, another program in the pane, a closed one and KOVAN's own sidebar are none.
IFS=. read -r server started session window pane pid <<< "$one"
refuses "target moved" "$((server + 1)).$started.$session.$window.$pane.$pid" other
refuses "target moved" "$server.$((started + 1)).$session.$window.$pane.$pid" other
refuses "target moved" "$server.$started.$session.$window.$pane.$((pid + 1))" other
refuses "target moved" "$server.$started.$session.$window.999.$pid" other
refuses "" "not-a-pin" other
tmux -S "$socket" set-option -p -t '=work:one' @kovan-sidebar 1
refuses "target moved" "$one" other
tmux -S "$socket" set-option -pu -t '=work:one' @kovan-sidebar
# Somebody looks back in the pane. A name disturbs nobody there.
tmux -S "$socket" copy-mode -t '=work:one'
takes "$one" "looks back"
[[ $(tmux -S "$socket" display-message -p -t '=work:one' '#{pane_in_mode}') == 1 ]] || fail "the name has ended the look back"
tmux -S "$socket" send-keys -t '=work:one' -X cancel
tmux -S "$socket" set-option -w -t '=work:two' remain-on-exit on
gone=$two
kill "$(tmux -S "$socket" display-message -p -t '=work:two' '#{pane_pid}')"
for _ in {1..100}; do [[ $(tmux -S "$socket" display-message -p -t '=work:two' '#{pane_dead}') == 1 ]] && break; sleep 0.05; done
refuses "target moved" "$gone" other
echo "PASS  4 the name goes to the pane of the pin, or nowhere"

# 5: --clear, also twice, and also where there was none.
takes "$one" --clear
takes "$one" --clear
[[ -z $(tmux -S "$socket" show-options -pq -t '=work:one' @kovan-name) ]] || fail "something is left of the name"
echo "PASS  5 --clear takes it away"

# 6: a managed machine is closed, but for the sessions of a grant.
export KOVAN_ACTIVITY_FILE="$dir/managed.json"
managed() { # KOVAN takes the server for a managed one
    printf '%s' "$1" > "$KOVAN_ACTIVITY_FILE"
    chmod 600 "$KOVAN_ACTIVITY_FILE"
}
allow() {
    printf 'socket="%s"\nkeyboard=%s\nsessions=["%s"]\n' "$1" "$2" "$3" > "$grant"
    chmod 600 "$grant"
}
managed '{}'
refuses "monitor only" "$one" other
printf other | refuses "monitor only" "$one" --input 5
refuses "monitor only" "$one" --clear
refuses "" "$one" other --operator                       # no grant at all
allow "$dir/another" true work
refuses "not authorized" "$one" other --operator
allow "$socket" true closed
refuses "not authorized" "$one" other --operator
allow "$socket" false work                               # one that only reads
refuses "" "$one" other --operator
allow "$socket" true work
printf ödeme | takes "$one" --input 6 --operator
[[ $(option '=work:one') == ödeme ]] || fail "by the input, with the grant: $(option '=work:one')"
takes "$one" granted --operator
[[ $(option '=work:one') == granted ]] || fail "with the grant: $(option '=work:one')"
takes "$one" --clear --operator
unset KOVAN_ACTIVITY_FILE
echo "PASS  6 a managed machine is closed, and with --operator the grant decides"

# 7: through the input, whole or not at all, and no word of it before the eyes of others.
tmux -S "$socket" new-window -d -t work: -n again -c "$dir/shop" /bin/cat
again=$(pin '=work:again')
name='ödeme $(touch x) 支付' bytes=$(printf '%s' 'ödeme $(touch x) 支付' | wc -c | tr -d ' ')
printf '%s' "$name" | takes "$one" --input "$bytes"
[[ $(option '=work:one') == "$name" ]] || fail "by the input: $(option '=work:one')"
for part in 0 1 2 $((bytes - 1)); do if ((part)); then printf '%s' "$name" | head -c "$part"; fi | refuses "did not arrive whole" "$one" --input "$bytes"; done
printf '%s\n' "$name" | refuses "did not arrive whole" "$one" --input "$bytes"
for wrong in 0 257 +6 6x '' ٦; do printf other | refuses "1 to 256" "$one" --input "$wrong"; done
printf 'a\xc3' | refuses "UTF-8" "$one" --input 2
printf 'a\nb' | refuses "control" "$one" --input 3
printf -- '--clear' | takes "$again" --input 7
[[ $(option '=work:again') == --clear ]] || fail "in the input no word is an option: $(option '=work:again')"
(printf 'yav'; sleep 0.4; printf 'aş') | takes "$one" --input 6
[[ $(option '=work:one') == yavaş ]] || fail "in two pieces: $(option '=work:one')"
SECONDS=0
{ printf other; sleep 8; } | { refuses "in time" "$one" --input 5; echo "$SECONDS" > "$dir/took"; }
(( $(< "$dir/took") <= 7 )) || fail "it has waited $(< "$dir/took") seconds for an end"
[[ -z $(find "$dir" -name x) ]] || fail "a name was run"
# A program that KOVAN begins for it is a line in the list of processes as well. This one writes its words down.
real="$dir/end/lib/kovan/tmux-real"
mv "$dir/end/lib/kovan/tmux" "$real"
printf '#!/bin/bash\nprintf "%%s\\n" "$*" >> "%s"\nexec "%s" "$@"\n' "$dir/words" "$real" > "$dir/end/lib/kovan/tmux"
chmod 755 "$dir/end/lib/kovan/tmux"
for way in '' 1; do
    : > "$dir/words"
    if [[ -n $way ]]; then export KOVAN_ASK_BY_PROGRAM=1; fi
    printf "it's secret%s" "$way" | takes "$one" --input $((11 + ${#way}))
    unset KOVAN_ASK_BY_PROGRAM
    [[ $(option '=work:one') == "it's secret$way" ]] || fail "through tmux's input: $(option '=work:one')"
    if grep -q secret "$dir/words"; then fail "the name is a word of a program: $(cat "$dir/words")"; fi
done
grep -q source-file "$dir/words" || fail "nothing was written down, so nothing was looked at: $(cat "$dir/words")"
mv "$real" "$dir/end/lib/kovan/tmux"
takes "$one" --clear
echo "PASS  7 through the input a name comes whole or not at all, and it is a word of no program"

# 8: a window can know that there is such a command, and the program in the pane has heard nothing of all this.
"$bin" -S "$socket" snapshot --views | jq -e '(.own_view|index("name")) and (.own_view|index("name-input"))' >/dev/null || fail "own_view does not say it"
[[ ! -s $dir/heard-one && ! -s $dir/heard-two ]] || fail "an agent has heard: $(cat "$dir/heard-one" "$dir/heard-two")"
echo "PASS  8 snapshot --views says name, and no agent has heard a letter"
