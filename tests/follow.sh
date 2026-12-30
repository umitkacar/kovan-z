#!/usr/bin/env bash
# `kovan snapshot --follow`: one program that stays, one answer for each request, and the reasons for which it goes.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[*]:0:$((${#BASH_LINENO[@]} - 1))}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
source "$(dirname "$0")/stand-in.sh"
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 64 ]]; then base=/tmp; fi
dir=$(mktemp -d "$base/kv-follow.XXXXXX")
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
export HOME="$dir" KOVAN_TEST_HOME="$dir" SHELL=/bin/sh XDG_RUNTIME_DIR="$dir"
socket="$dir/s.sock"
trap 'exec 7>&- 2>/dev/null || true; if [[ -S $socket ]]; then tmux -S "$socket" kill-session -t "=snap" 2>/dev/null || true; fi' EXIT
mkfifo "$dir/report"
tmux -S "$socket" -f /dev/null new-session -d -s snap -n work -x 100 -y 30 /bin/sh -c '
    while IFS= read -r state; do
        "$1" report claude "$state" || exit 1
    done < "$2"
' follow "$bin" "$dir/report"
exec 8>"$dir/report"
mkfifo "$dir/ask"
ms() { local t; t=$(date +%s%N); if [[ $t == *N ]]; then echo $((${t%N} * 1000)); else echo $((t / 1000000)); fi; }

begin() { # PROGRAM FLAG...: it listens to 7 and writes to the file `said`
  local program=$1; shift
  : > "$dir/said"
  "$program" -S "$socket" snapshot --follow "$@" < "$dir/ask" > "$dir/said" 2> "$dir/err" 7>&- &
  follower=$!
  exec 7> "$dir/ask"
}
lines() { wc -l < "$dir/said" | tr -d ' '; }
answers() { # COUNT: waits until so many documents are there
  local i
  for i in {1..100}; do [[ $(lines) -ge $1 ]] && return 0; sleep 0.05; done
  fail "$1 answers expected, $(lines) there: $(cat "$dir/err")"
}
gone() { # RC: it has ended by itself
  local i rc=0
  for i in {1..100}; do kill -0 "$follower" 2>/dev/null || break; sleep 0.05; done
  kill -0 "$follower" 2>/dev/null && fail "it still runs"
  wait "$follower" || rc=$?
  exec 7>&-
  [[ $rc == "$1" ]] || fail "rc $rc and not $1: $(cat "$dir/err")"
}

echo "1 one document for each request, with its number, and none before the first"
begin "$bin" --names --clients --views
sleep 1.3
[[ $(lines) == 0 ]] || fail "it spoke first"
from=$(ms); echo "now 7" >&7; answers 1; took=$(($(ms) - from))
jq -es '.[0] | .version==1 and .request==7 and (.panes|length)==1 and .captured_ms>0 and has("clients") and has("views")' "$dir/said" > /dev/null || fail "$(cat "$dir/said")"
[[ $took -lt 900 ]] || fail "now took $took ms"
from=$(ms); echo "wait 8" >&7; answers 2; took=$(($(ms) - from))
[[ $took -ge 800 && $took -lt 3000 ]] || fail "wait took $took ms"
[[ $(jq -s '.[1].request' "$dir/said") == 8 ]] || fail
"$bin" -S "$socket" snapshot --names --clients --views | jq -e 'has("request") | not' > /dev/null || fail "a number that nobody gave"
[[ $("$bin" -S "$socket" snapshot --names --clients --views | jq -cS 'del(.captured_ms,.finished_ms,.panes[].captured_ms,.panes[].evidence_ms)') == \
   "$(jq -cSs '.[1] | del(.request,.captured_ms,.finished_ms,.panes[].captured_ms,.panes[].evidence_ms)' "$dir/said")" ]] || fail "another document than without --follow: $("$bin" -S "$socket" snapshot --names --clients --views) $(tail -n 1 "$dir/said")"

echo "2 now does not wait for a wait, and the older request has no answer any more"
echo "wait 9" >&7; sleep 0.2
from=$(ms); echo "now 10" >&7; answers 3; took=$(($(ms) - from))
[[ $took -lt 700 ]] || fail "now took $took ms behind a wait"
sleep 1.4
[[ $(jq -cs 'map(.request)' "$dir/said") == "[7,8,10]" ]] || fail "$(jq -cs 'map(.request)' "$dir/said")"

echo "3 each answer is read behind its request"
tmux -S "$socket" set-option -pt %0 @kovan-name Garden
echo "now 11" >&7; answers 4
[[ $(jq -rs '.[3].panes[0].name' "$dir/said") == Garden ]] || fail "an old answer"
before=$(($(date +%s) * 1000)); echo "now 12" >&7; answers 5
[[ $(jq -s '.[4].captured_ms' "$dir/said") -ge $before ]] || fail "read before it was asked"

# From here on the requests count themselves. A computer under load is slow at times, so each time is that of the quickest of five
# tries, and each limit lies below what the reader would need without the rule that is tried.
n=12 count=5 took=0 from=0
say() { n=$((n + 1)); echo "$1 $n" >&7; }
told() { count=$((count + 1)); answers "$count"; }
holds() { tail -n 1 "$dir/said" | jq -e "$1" > /dev/null; }
shows() { # CONDITION: it asks on until an answer holds it, and takes the time since `from`
  local i
  for i in {1..8}; do told; if holds "$1"; then took=$(($(ms) - from)); return 0; fi; say wait; done
  fail "never $1: $(tail -n 1 "$dir/said")"
}
quick() { # LIMIT TRY WORDS
  local i best=99999
  for i in {1..5}; do "$2"; [[ $took -ge $best ]] || best=$took; [[ $best -ge $1 ]] || return 0; done
  fail "$3 after $best ms"
}

echo "3b a changed state wakes a wait, and an agent that only prints on does not"
report() {
  echo "$1" >&8
  local record i
  for i in {1..100}; do
    record=$(tmux -S "$socket" show-options -pqv -t %0 @kovan-report)
    if [[ $record == */claude/"$1" && $(tmux -S "$socket" show-options -pqv -t %0 @kovan-report-owner) == */"$record" ]]; then return; fi
    sleep .02
  done
  fail "missing or unbound report"
}
report working; say now; told
from=$(ms); say wait
for _ in 1 2 3 4; do tmux -S "$socket" send-keys -t %0 "one more line" Enter; sleep 0.12; done
told; took=$(($(ms) - from))
[[ $took -ge 800 ]] || fail "each letter wakes it, after $took ms"
holds '.panes[0].state == "working"' || fail "$(tail -n 1 "$dir/said")"
now=working
turn() { if [[ $now == working ]]; then now=idle; else now=working; fi; report $now; }
reported() { say wait; sleep 0.25; from=$(ms); turn; shows ".panes[0].state == \"$now\""; }
quick 500 reported "a report was told"
# What has changed while nobody asked is told with the next one, and not a second later.
unasked() { turn; sleep 0.3; from=$(ms); say wait; shows ".panes[0].state == \"$now\""; }
quick 600 unasked "what had changed before was told"

echo "3c the question of one agent wakes it while another one prints without a pause"
stand_in "$dir/claude"
question="$PWD/tests/questions/claude-command.txt"
printf 'n=0; while n=$((n + 1)); do echo "line $n of a long work"; read -r -t 0.05 l && break; done\n' > "$dir/busy"
printf 'while IFS= read -r l; do printf "\\033[2J\\033[H"; if [ "$l" = ask ]; then cat "%s"; else echo at rest; fi; done\n' "$question" > "$dir/asks"
tmux -S "$socket" new-window -d -t "=snap:" -n busy "exec '$dir/claude' '$dir/busy'"
asks=$(tmux -S "$socket" new-window -d -P -F '#{pane_id}' -t "=snap:" -n asks "exec '$dir/claude' '$dir/asks'")
its() { echo ".panes[] | select(.pin.pane == ${asks#%}) | $1"; }
say now; shows '(.panes | map(select(.agent == "claude")) | length) == 3'
sleep 0.6; say now; told; from=$(ms); say wait; told; took=$(($(ms) - from))
[[ $took -ge 800 ]] || fail "it wakes for an agent that only prints, after $took ms"
keys() { tmux -S "$socket" send-keys -t "$asks" "$@"; }
asked() {
  say wait; sleep 0.3; from=$(ms); keys ask Enter; shows "$(its '.state == "blocked"')"; local first=$took
  say wait; keys done Enter; shows "$(its '.state != "blocked"')"; took=$first
}
quick 450 asked "the question was told"
# tmux counts the output of a pane, and an emptied screen is none. So a `now` takes no word of the reading before it.
say wait; keys ask Enter; shows "$(its '.state == "blocked"')"; say now; told
keys -R; say now; told
holds "$(its '.state != "blocked"')" || fail "a question that is not there any more is told"
# A name, and a pane that comes: no agent says these.
named() { say wait; sleep 0.3; from=$(ms); tmux -S "$socket" set-option -pt "$asks" @kovan-name "Orchard$n"; shows "$(its ".name == \"Orchard$n\"")"; }
quick 500 named "a new name was told"
panes=3
comes() { panes=$((panes + 1)); say wait; sleep 0.3; from=$(ms); tmux -S "$socket" new-window -d -t "=snap:" -n comes /bin/cat; shows "(.panes | length) == $panes"; }
quick 500 comes "a new pane was told"
tmux -S "$socket" kill-window -t "=snap:busy"
while [[ $panes -gt 3 ]]; do tmux -S "$socket" kill-window -t "=snap:comes"; panes=$((panes - 1)); done

echo "3c2 a line end in a name, a task or a report is no end of the reader, and it stays as quick"
odd=$'two\nlines \t of a \e[31m name'
for option in @kovan-name @kovan-task @kovan-report @kovan-lane; do tmux -S "$socket" set-option -pt %0 "$option" "$odd"; done
say now; told
kill -0 "$follower" 2>/dev/null || fail "a line end in a name has ended it: $(cat "$dir/err")"
holds '.panes | length == 2' || fail "$(tail -n 1 "$dir/said")"
quick 450 asked "beside a name with a line end the question was told"
for option in @kovan-name @kovan-task @kovan-report @kovan-lane; do tmux -S "$socket" set-option -pu -t %0 "$option"; done

echo "3d while nothing prints it sleeps in one client of tmux, which changes nothing there and goes with it"
waits() { tmux -S "$socket" wait-for -E -l pane-activity | wc -l | tr -d ' '; }
set_again() { local i; for i in {1..8}; do say wait; told; [[ $(waits) == 0 ]] || break; done; [[ $(waits) == 1 ]] || fail "$(waits) clients wait"; }
set_again
# Without that client it would be the next look by the clock, 400 ms later.
rings() {
  set_again; say wait; sleep 0.1; from=$(ms); keys ask Enter; shows "$(its '.state == "blocked"')"; local first=$took
  say wait; keys done Enter; shows "$(its '.state != "blocked"')"; took=$first
}
quick 300 rings "a question into the quiet was told"
set_again
# Nothing prints, so the next look is far away. A `now` does not wait for it.
at_once() { say wait; told; from=$(ms); say now; told; took=$(($(tail -n 1 "$dir/said" | jq .captured_ms) - from)); }
quick 200 at_once "now begins"
set_again
[[ $(tmux -S "$socket" show-hooks -g; tmux -S "$socket" show-hooks -t "=snap:") != *wait-for* ]] || fail "it left a hook"
tmux -S "$socket" kill-window -t "=snap:asks"

echo "4 it goes when nobody listens or asks"
exec 7>&-; gone 0
[[ $(waits) == 0 ]] || fail "a client was left behind"
if [[ $(uname -s) == Linux ]]; then
  for sig in TERM KILL; do
    begin "$bin"; n=0 count=0; say now; told; set_again
    kill -"$sig" "$follower"; wait "$follower" 2>/dev/null || true; exec 7>&-
    for _ in {1..40}; do [[ $(waits) == 0 ]] && break; sleep 0.05; done
    [[ $(waits) == 0 ]] || fail "ended by $sig, it has left its client behind"
  done
fi
begin "$bin"; echo "now 1" >&7; answers 1; echo "wait 2" >&7; sleep 0.2; exec 7>&-
from=$(ms); gone 0; [[ $(($(ms) - from)) -lt 700 ]] || fail "it held on to a wait"
[[ $(lines) == 1 ]] || fail "an answer for nobody"
if KOVAN_TEST_ALONE_MS=1 "$bin" --version > /dev/null && [[ $bin == *debug* ]]; then
  export KOVAN_TEST_ALONE_MS=600; begin "$bin"; unset KOVAN_TEST_ALONE_MS
  echo "now 1" >&7; answers 1; gone 0
fi

echo "5 what is no request ends it, with a reason"
for wrong in "later 3" "now 1" "now" "now 02" "now 99999999999999999999999999999999999999999"; do
  begin "$bin"; echo "now 1" >&7; answers 1; echo "$wrong" >&7; gone 1
  grep -q "expected .now N. or .wait N." "$dir/err" || fail "$wrong: $(cat "$dir/err")"
  [[ $(lines) == 1 ]] || fail "$wrong was answered"
done

echo "6 another program under its name, another server under its socket"
mkdir -p "$dir/k/bin" "$dir/k/lib/kovan"
cat "$bin" > "$dir/k/bin/kovan"
cat "$(command -v tmux)" > "$dir/k/lib/kovan/tmux"
chmod 700 "$dir/k/bin/kovan" "$dir/k/lib/kovan/tmux"
begin "$dir/k/bin/kovan"; echo "now 1" >&7; answers 1
cat "$bin" > "$dir/k/bin/new"
chmod 700 "$dir/k/bin/new"
python3 -I -c 'from pathlib import Path; import sys; p = Path(sys.argv[1]); (p / "new").replace(p / "kovan")' "$dir/k/bin"
echo "now 2" >&7; gone 0; [[ $(lines) == 1 ]] || fail "the old program answered behind an update"
begin "$bin"; echo "now 1" >&7; answers 1
tmux -S "$socket" kill-session -t "=snap"
for _ in {1..60}; do tmux -S "$socket" list-sessions > /dev/null 2>&1 || break; sleep 0.05; done
tmux -S "$socket" -f /dev/null new-session -d -s snap -n work -x 100 -y 30 /bin/cat
echo "now 2" >&7; gone 3
grep -q "another server" "$dir/err" || fail "$(cat "$dir/err")"
[[ $(lines) == 1 ]] || fail "one document of two servers"
begin "$bin"; echo "now 1" >&7; answers 1
tmux -S "$socket" kill-session -t "=snap"
echo "now 2" >&7; gone 1
[[ $(lines) == 1 ]] || fail "an answer without a server"
if "$bin" -S "$socket" snapshot --follow --follow < /dev/null 2> /dev/null; then fail "a flag twice"; fi
echo "PASS  follow: numbers, newest request alone, fresh answers, a change that wakes, five ways to end"
