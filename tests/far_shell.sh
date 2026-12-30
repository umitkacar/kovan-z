#!/usr/bin/env bash
# machine-begin and machine-begun: one shell for each ID, in the folder of the pane that a window has in front. A private server, and a managed one.
set -euo pipefail
source "$(dirname "$0")/stand-in.sh"
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE SSH_CLIENT SSH_CONNECTION SSH_TTY SSH_AUTH_SOCK SSH_AGENT_PID
dir=$(realpath "$(mktemp -d "${TMPDIR:-/tmp}/kv-far.XXXXXX")")
export HOME="$dir/home" SHELL=/bin/sh TERM=xterm-256color XDG_RUNTIME_DIR="$dir"
mkdir -p "$dir/home" "$dir/bin" "$dir/shop"
socket="$dir/s"
ends() { local n; for n in $(tmux -S "$socket" list-sessions -F '#{session_name}' 2>/dev/null); do tmux -S "$socket" kill-session -t "=$n" 2>/dev/null || true; done; }
trap ends EXIT
bin=$(realpath "${KOVAN_BIN:-"$PWD/target/debug/kovan"}")
stand_in "$dir/bin/claude"
# macOS shows nobody the surroundings of a system program, its owner neither. A shell signed anew shows them.
if [[ $(uname) == Darwin ]]; then stand_in "$dir/bin/sh"; export SHELL="$dir/bin/sh"; fi

tmux -S "$socket" -f /dev/null new-session -d -s work -n one -x 100 -y 30 -c "$dir/shop" "'$dir/bin/claude' -c 'cat > /dev/null'"
pin() { tmux -S "$socket" display-message -p -t "$1" '#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}'; }
one=$(pin '=work:one')
id() { printf '%032x' "$1"; }
shells() { tmux -S "$socket" list-panes -a -F '#{?@kovan-begun,x,}' | grep -c x || true; }
begin() { "$bin" -S "$socket" machine-begin "$@"; }
begun() { "$bin" -S "$socket" machine-begun "$@"; }
path_of() { tmux -S "$socket" display-message -p -t "%$(cut -d. -f5 <<< "$1")" '#{pane_current_path}'; }
refuses() { # WHY WORDS...: exit 1, the reason, nothing on stdout and no new shell
    local why=$1 rc=0 before
    shift
    before=$(shells)
    "$bin" -S "$socket" "$@" > "$dir/out" 2> "$dir/err" || rc=$?
    [[ $rc -eq 1 && ! -s $dir/out ]] || fail "$*: exit $rc, $(cat "$dir/out")"
    grep -qF -- "$why" "$dir/err" || fail "$*: $(cat "$dir/err")"
    [[ $(shells) == "$before" ]] || fail "$*: refused, and there is a new shell"
}

# 1: one line, the pin of the new pane, in the folder of the one that was named. The same ID gives the same pane, and looking begins nothing.
[[ $(begun "$(id 1)") == "{\"format\":1,\"id\":\"$(id 1)\",\"pin\":null}" ]] || fail "none: $(begun "$(id 1)")"
[[ $(shells) == 0 ]] || fail "a look has begun a shell"
begin "$one" "$(id 1)" > "$dir/first"
[[ $(wc -l < "$dir/first") -eq 1 ]] || fail "$(cat "$dir/first")"
jq -e --arg id "$(id 1)" --arg dir "$dir/shop" '. == {format: 1, id: $id, pin: .pin, session: "shell-00000000", folder: $dir, home_instead: false, new: true}' "$dir/first" > /dev/null || fail "$(cat "$dir/first")"
new=$(jq -r .pin "$dir/first")
[[ $new == "$(pin '=shell-00000000:work.{last}')" || $new == "$(pin "%$(cut -d. -f5 <<< "$new")")" ]] || fail "$new is no pane"
for _ in {1..100}; do [[ $(path_of "$new") == "$dir/shop" ]] && break; sleep 0.05; done
[[ $(path_of "$new") == "$dir/shop" ]] || fail "it stands in $(path_of "$new")"
[[ $(begin "$one" "$(id 1)") == "$(jq -c '.new = false' "$dir/first")" ]] || fail "the second time: $(begin "$one" "$(id 1)")"
[[ $(begun "$(id 1)") == "$(jq -c '.new = false' "$dir/first")" ]] || fail "the look: $(begun "$(id 1)")"
[[ $(shells) == 1 ]] || fail "$(shells) shells"
[[ $(pin '=work:one') == "$one" ]] || fail "the pane in front has changed"
echo "PASS  1 one shell for one ID, in the folder of the pane"

# 2: ten at once are one, and each hears of the same pane.
two="ff$(id 2 | cut -c3-)"
for n in {1..10}; do begin "$one" "$two" > "$dir/ten-$n" 2> "$dir/ten-$n.err" & done
wait
[[ $(jq -r .pin "$dir"/ten-? "$dir"/ten-10 | grep -c '^[0-9.]*$') == 10 ]] || fail "somebody heard nothing: $(cat "$dir"/ten-*)"
[[ $(jq -r .pin "$dir"/ten-? "$dir"/ten-10 | sort -u | wc -l) -eq 1 ]] || fail "several panes: $(cat "$dir"/ten-*)"
[[ $(jq -r .new "$dir"/ten-? "$dir"/ten-10 | grep -c true) == 1 ]] || fail "new more than once"
[[ $(shells) == 2 ]] || fail "$(shells) shells"
echo "PASS  2 ten calls with one ID begin one shell"

# 3: nothing of the call goes into the shell, and what a shell of `kovan start` has it has, too.
three="fe$(id 3 | cut -c3-)"
PATH="$dir/of the call:$PATH" SSH_AUTH_SOCK=/of/the/call SSH_CONNECTION='1 2 3 4' SSH_CLIENT=x SSH_TTY=/dev/x ONLY_HERE=1 begin "$one" "$three" > "$dir/third"
(cd "$dir/shop" && "$bin" -S "$socket" start --detach typed) > /dev/null 2>&1
around() { # PANE: its surroundings
    local pid
    pid=$(tmux -S "$socket" display-message -p -t "$1" '#{pane_pid}')
    if [[ -r /proc/$pid/environ ]]; then tr '\0' '\n' < "/proc/$pid/environ"; else ps -Eww -o command= -p "$pid" | tr ' ' '\n'; fi
}
has() { around "$1" | sed -n 's/^\([A-Z_][A-Z_0-9]*\)=.*/\1/p' | sort -u; } # their names
far=$(has "%$(jq -r .pin "$dir/third" | cut -d. -f5)")
typed=$(has "$(tmux -S "$socket" list-panes -t '=typed:' -F '#{?@kovan-sidebar,,#{pane_id}}' | grep %)")
[[ -n $far && $far == "$typed" ]] || fail "another surrounding: $(diff <(echo "$far") <(echo "$typed") | tr '\n' ' ')"
if grep -qE '^(SSH_|ONLY_HERE)' <<< "$far"; then fail "something of the call: $far"; fi
# tmux gives a new pane the PATH of whoever calls, beside all that -E keeps away. The one of a call over ssh is short, and the server has the good one.
path=$(around "%$(jq -r .pin "$dir/third" | cut -d. -f5)" | sed -n 's/^PATH=//p')
[[ -n $path && $path == "$(tmux -S "$socket" show-environment -g PATH | sed 's/^PATH=//')" ]] || fail "the PATH of the call: $path"
echo "PASS  3 the shell is the one that kovan start makes, and has nothing of the call"

# 4: whatever stands in the name of the folder is a name.
n=16
for name in 'two words' "it's \"mine\"" 'dükkân ğüşıöç' 'a#(touch EVIL)b' '#{pid}' '#S' '100%' '$(touch EVIL)' '#[bold]x' '##'; do
    mkdir -p "$dir/shop/$name"
    tmux -S "$socket" new-window -d -t work: -n "at$n" -c "$(sed 's/#/##/g; s/##\[/#[/g' <<< "$dir/shop/$name")" "'$dir/bin/claude' -c 'cat > /dev/null'"
    [[ $(tmux -S "$socket" display-message -p -t "=work:at$n" '#{pane_current_path}') == "$dir/shop/$name" ]] || fail "the test itself stands in $(tmux -S "$socket" display-message -p -t "=work:at$n" '#{pane_current_path}')"
    begin "$(pin "=work:at$n")" "$(printf '%08x' "$n")$(id 0 | cut -c9-)" > "$dir/named"
    [[ $(jq -r .folder "$dir/named") == "$dir/shop/$name" && $(jq -r .home_instead "$dir/named") == false ]] || fail "$name: $(cat "$dir/named")"
    made=$(jq -r .pin "$dir/named")
    for _ in {1..100}; do [[ $(path_of "$made") == "$dir/shop/$name" ]] && break; sleep 0.05; done
    [[ $(path_of "$made") == "$dir/shop/$name" ]] || fail "$name: it stands in $(path_of "$made")"
    [[ $(begun "$(jq -r .id "$dir/named")" | jq -r .folder) == "$dir/shop/$name" ]] || fail "$name: $(begun "$(jq -r .id "$dir/named")")"
    n=$((n + 1))
done
[[ -z $(find "$dir" -name EVIL) ]] || fail "a name was run"
echo "PASS  4 ten names of folders, letter for letter"

# 5: a folder that has gone, and one that tmux cannot take, are the home folder, and that is said, also later.
mkdir "$dir/shop/gone" "$dir/shop/end;"
for name in gone 'end;'; do
    tmux -S "$socket" new-window -d -t work: -n "at$n" -c "$dir/shop" "cd '$dir/shop/$name' && exec '$dir/bin/claude' -c 'cat > /dev/null'"
    for _ in {1..100}; do [[ $(tmux -S "$socket" display-message -p -t "=work:at$n" '#{pane_current_path}') == "$dir/shop/$name" ]] && break; sleep 0.05; done
    [[ $name == gone ]] && rmdir "$dir/shop/gone"
    begin "$(pin "=work:at$n")" "$(printf '%08x' "$n")$(id 0 | cut -c9-)" > "$dir/named"
    [[ $(jq -r '"\(.folder) \(.home_instead)"' "$dir/named") == "$dir/home true" ]] || fail "$name: $(cat "$dir/named")"
    [[ $(begun "$(jq -r .id "$dir/named")" | jq -r .home_instead) == true ]] || fail "$name: a later look does not say it"
    n=$((n + 1))
done
echo "PASS  5 the home folder instead is said"

# A folder that goes in the moment of the start, before the shell or behind it. The answer names the home folder only when the shell stands there,
# and a later look says the same. A folder that is moved takes the shell with it.
round() { # NUMBER: begins, and holds the answer against the place of the shell. $came is home or folder: in a $(...) a failure would end nothing
    local word stands said
    word="$(printf '%08x' "$1")$(id 0 | cut -c9-)"
    begin "$goes" "$word" > "$dir/named" || fail "round $1: refused"
    said=$(jq -r '"\(.folder) \(.home_instead)"' "$dir/named")
    [[ $(begun "$word" | jq -r '"\(.folder) \(.home_instead)"') == "$said" ]] || fail "round $1: a later look says $(begun "$word"), and not $said"
    for _ in {1..40}; do stands=$(path_of "$(jq -r .pin "$dir/named")"); [[ $stands == "$dir/home" || $stands == "$dir/shop/going" || $stands == "$dir/went" ]] && break; sleep 0.02; done
    tmux -S "$socket" kill-session -t "=$(jq -r .session "$dir/named")"
    case $said in
        "$dir/home true") [[ $stands == "$dir/home" ]] || fail "round $1: home is said, and it stands in $stands"; came=home ;;
        "$dir/shop/going false" | "$dir/went false") [[ $stands == "$dir/shop/going" || $stands == "$dir/went" ]] || fail "round $1: it stands in $stands"; came=folder ;;
        *) fail "round $1: another folder, $said" ;;
    esac
}
mkdir "$dir/shop/going"
tmux -S "$socket" new-window -d -t work: -n "at$n" -c "$dir/shop" "cd '$dir/shop/going' && exec '$dir/bin/claude' -c 'cat > /dev/null'"
goes=$(pin "=work:at$n")
for _ in {1..100}; do [[ $(path_of "$goes") == "$dir/shop/going" ]] && break; sleep 0.05; done
[[ $(path_of "$goes") == "$dir/shop/going" ]] || fail "the test itself stands in $(path_of "$goes")"
tmux -S "$socket" set-hook -g after-new-session "run-shell 'mv \"$dir/shop/going\" \"$dir/went\"'"
round 512
[[ $came == folder ]] || fail "it went behind the shell, and home is said"
tmux -S "$socket" set-hook -gu after-new-session
# And before the shell, behind the look at it: in an installation of its own the tmux that begins the shell takes the folder away first.
mkdir -p "$dir/end/bin" "$dir/end/lib/kovan"
cp "$bin" "$dir/end/bin/kovan"
printf '%s\n' '#!/bin/sh' "case \" \$* \" in *' new-session '*) /bin/mv '$dir/shop/going' '$dir/went' ;; esac" "exec '$(command -v tmux)' \"\$@\"" > "$dir/end/lib/kovan/tmux"
chmod +x "$dir/end/lib/kovan/tmux"
mv "$dir/went" "$dir/shop/going"
own=$bin bin="$dir/end/bin/kovan"
round 513
bin=$own
[[ $came == home && -d $dir/went ]] || fail "it went before the shell, and the answer is $(cat "$dir/named")"
n=$((n + 1))
echo "PASS  5b a folder that goes in that moment, before the shell or behind it: the answer names the place of the shell"

# A look beside a start that is still at work waits for it. "None" would be the word for a button that begins one.
printf '%s\n' '#!/bin/sh' "case \" \$* \" in *' new-session '*) sleep 1 ;; esac" "exec '$(command -v tmux)' \"\$@\"" > "$dir/end/lib/kovan/tmux"
word="$(printf '%08x' 600)$(id 0 | cut -c9-)"
"$dir/end/bin/kovan" -S "$socket" machine-begin "$one" "$word" > "$dir/slow" &
slow=$!
sleep 0.4
early=$(begun "$word")
wait "$slow"
[[ $(jq -r .pin <<< "$early") == "$(jq -r .pin "$dir/slow")" ]] || fail "the look says $early, and the start $(cat "$dir/slow")"
echo "PASS  5c a look beside a slow start waits for it"
# The call that is ended by force leaves its request behind. The same ID, asked again before that request arrives, gets the shell that it makes.
word="$(printf '%08x' 601)$(id 0 | cut -c9-)"
"$dir/end/bin/kovan" -S "$socket" machine-begin "$one" "$word" > /dev/null 2>&1 &
slow=$!
sleep 0.5
kill -9 "$slow"
wait "$slow" 2>/dev/null || true
"$dir/end/bin/kovan" -S "$socket" machine-begin "$one" "$word" > "$dir/after" || fail "the same ID is refused behind a call that was ended"
[[ $(jq -r .new "$dir/after") == false && $(jq -r .pin "$dir/after") == "$(begun "$word" | jq -r .pin)" ]] || fail "$(cat "$dir/after")"
# Another ID with the same first eight signs has the same name for its session. It is refused in the words of tmux and never gets that shell.
twin="$(cut -c1-8 <<< "$word")$(printf '%024x' 77)"
[[ $twin != "$word" && ${#twin} == 32 ]] || fail "the test itself made $twin"
refuses "duplicate session" machine-begin "$one" "$twin"
[[ $(begun "$twin" | jq -r .pin) == null ]] || fail "a shell under another ID: $(begun "$twin")"
echo "PASS  5d behind a call that was ended by force the same ID gets the shell that it began, and another one does not"

# 6: a pin that no longer fits, words that are none, another server: nothing begins.
IFS=. read -r server started session window pane pid <<< "$one"
refuses "target moved" machine-begin "$((server + 1)).$started.$session.$window.$pane.$pid" "$(id 6)"
refuses "target moved" machine-begin "$server.$((started + 1)).$session.$window.$pane.$pid" "$(id 6)"
refuses "target moved" machine-begin "$server.$started.$session.$window.$pane.$((pid + 1))" "$(id 6)"
refuses "target moved" machine-begin "$server.$started.$session.$window.999.$pid" "$(id 6)"
refuses "invalid pane identity" machine-begin "%0" "$(id 6)"
refuses "32 signs" machine-begin "$one" "$(id 6 | tr 0 G)"
refuses "32 signs" machine-begin "$one" "$(id 6 | cut -c2-)"
refuses "32 signs" machine-begun '#{pid}'
refuses "use kovan machine-begin" machine-begin "$one"
refuses "use kovan machine-begin" machine-begun
if "$bin" machine-begun "$(id 6)" > "$dir/out" 2> "$dir/err"; then fail "without a server"; fi
grep -qF "say which server" "$dir/err" || fail "$(cat "$dir/err")"
if "$bin" -S "$dir/none" machine-begin "$one" "$(id 6)" > "$dir/out" 2>&1; then fail "a server that does not run"; fi
[[ ! -e $dir/none ]] || fail "a server was begun"
echo "PASS  6 what does not fit begins nothing"

# 7: the mark on another pane. Two of them, or one where an agent stands, are no answer to type into.
tmux -S "$socket" set-option -p -t '=work:one' @kovan-begun "$(id 1)"
refuses "more than one pane" machine-begun "$(id 1)"
refuses "more than one pane" machine-begin "$one" "$(id 1)"
tmux -S "$socket" set-option -p -t '=work:one' @kovan-begun "$(id 7)"
refuses "runs no shell" machine-begun "$(id 7)"
refuses "runs no shell" machine-begin "$one" "$(id 7)"
tmux -S "$socket" set-option -pu -t '=work:one' @kovan-begun
[[ $(begun "$(id 1)" | jq -r .pin) == "$new" ]] || fail "the true one is not found any more"
# One window in two sessions is one pane.
tmux -S "$socket" link-window -d -s '=shell-00000000:work' -t '=typed:9'
[[ $(begun "$(id 1)" | jq -r .pin | cut -d. -f5) == "$(cut -d. -f5 <<< "$new")" ]] || fail "a window in two sessions: $(begun "$(id 1)")"
tmux -S "$socket" unlink-window -t '=typed:9'
echo "PASS  7 a mark that was copied opens nothing"

# 8: an ID lives as long as its shell.
tmux -S "$socket" kill-pane -t "%$(cut -d. -f5 <<< "$new")"
[[ $(begun "$(id 1)" | jq -c .pin) == null ]] || fail "it has ended: $(begun "$(id 1)")"
echo "PASS  8 a shell that has ended is none"

# 9: a managed server is closed.
export KOVAN_ACTIVITY_FILE="$dir/activity.json"
refuses "unmanaged server" machine-begin "$one" "$(id 9)"
refuses "unmanaged server" machine-begun "$(id 9)"
unset KOVAN_ACTIVITY_FILE
echo "PASS  9 a managed server is closed"

# 10: the call is ended by force in any moment, as when a line breaks. The same ID finds the shell or begins it, and there is one.
cut=0 found=0
for n in {1..60}; do
    word="$(printf '%08x' $((4096 + n)))$(id 0 | cut -c9-)"
    before=$(tmux -S "$socket" list-sessions | wc -l)
    "$bin" -S "$socket" machine-begin "$one" "$word" > "$dir/cut" 2>/dev/null &
    call=$!
    sleep "0.$(printf '%03d' $((n * 2)))"
    if kill -9 "$call" 2>/dev/null; then cut=$((cut + 1)); fi
    wait "$call" 2>/dev/null || true
    begin "$one" "$word" > "$dir/again" || fail "round $n: the same ID is refused"
    if [[ $(jq -r .new "$dir/again") != true ]]; then found=$((found + 1)); fi
    [[ ! -s $dir/cut || $(jq -r .pin "$dir/cut") == "$(jq -r .pin "$dir/again")" ]] || fail "round $n: two answers, $(cat "$dir/cut" "$dir/again")"
    [[ $(tmux -S "$socket" list-sessions | wc -l) -eq $((before + 1)) ]] || fail "round $n: $before sessions and then $(tmux -S "$socket" list-sessions | wc -l)"
    tmux -S "$socket" kill-session -t "=$(jq -r .session "$dir/again")"
done
# Some are cut before the shell and some behind it. Else these rounds would say nothing.
[[ $cut -gt 5 && $found -gt 5 && $found -lt 60 ]] || fail "$cut were cut and $found of 60 found a shell"
echo "PASS  10 $cut calls cut in the middle, $found of 60 had begun, and there was never a second shell"
echo "PASS  far shell"
