#!/usr/bin/env bash
# A server that stands still for five seconds, as on a computer under a heavy load: a command that makes something waits for it.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
source "$(dirname "$0")/test-root.sh"
test_root kv-slow
export HOME="$root" SHELL=/bin/sh TERM=xterm-256color XDG_STATE_HOME="$root/state"
one="$root/s"
core=$(cd "$(dirname "$bin")/.." && pwd)/core/tmux
[[ -x $core ]] || core=$(command -v tmux)
server=
over() {
    if [[ -n $server ]]; then kill -CONT "$server" 2>/dev/null || true; fi
    "$core" -S "$one" kill-session -t =slow 2>/dev/null || true
}
trap over EXIT
"$core" -S "$one" -f /dev/null new-session -d -s slow -n plain -x 100 -y 30 /bin/cat
server=$("$core" -S "$one" display-message -p '#{pid}')
stand_still() {
    kill -STOP "$server"
    ( sleep 5; kill -CONT "$server" ) &
    began=$SECONDS
}
stand_still
"$bin" -S "$one" -t slow task %0 'Water the garden' 2> "$root/err" || fail "gave up after $((SECONDS - began)) s: $(cat "$root/err")"
(( SECONDS - began >= 4 )) || fail "the server did not stand still"
wait
[[ $("$core" -S "$one" show-options -pv -t %0 @kovan-task) == 'Water the garden' ]] || fail "no task"
# A program that reads hears early that nobody answers: it has a limit of its own, and something to say to its person.
stand_still
if "$bin" -S "$one" -t slow list > "$root/out" 2> "$root/err"; then fail "a list without an answer"; fi
(( SECONDS - began <= 4 )) || fail "a program waited $((SECONDS - began)) s"
grep -q 'the tmux server did not answer in time' "$root/err" || fail "$(cat "$root/err")"
if grep -q 'all the same' "$root/err"; then fail "a list has made nothing: $(cat "$root/err")"; fi
wait
# Longer than anybody waits. A server that stood still before the first question was asked for nothing that stays, and the command says no more.
kill -STOP "$server"
if "$bin" -S "$one" -t slow task %0 'Pick the apples' > "$root/out" 2> "$root/err"; then fail "a task without an answer"; fi
kill -CONT "$server"
grep -q 'the tmux server did not answer in time$' "$root/err" || fail "$(cat "$root/err")"
sleep 1
[[ $("$core" -S "$one" show-options -pv -t %0 @kovan-task) == 'Water the garden' ]] || fail "it happened all the same, and the command did not say so"
# This one stands still as soon as it has made the session. Nobody hears that it is there, so the command says that it may be.
"$core" -S "$one" set-hook -g after-new-session "run-shell 'kill -STOP $server'"
if "$bin" -S "$one" start --detach late > "$root/out" 2> "$root/err"; then fail "a start without an answer: $(cat "$root/out")"; fi
kill -CONT "$server"
grep -q 'the tmux server did not answer in time; it may have happened all the same, so look at `kovan list` before you try again$' "$root/err" || fail "$(cat "$root/err")"
"$core" -S "$one" set-hook -gu after-new-session
"$core" -S "$one" has-session -t =late || fail "it did not happen, so the sentence says too much"
"$core" -S "$one" kill-session -t =late
echo 'PASS  a command that makes something waits for a server that stands still for five seconds; a program that reads hears after three'
echo 'PASS  a command that gave up says that it may have happened all the same'
