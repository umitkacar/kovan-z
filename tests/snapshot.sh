#!/usr/bin/env bash
# kovan snapshot on two private servers: identity, reason and read time from one pass.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
dir=$(mktemp -d "${TMPDIR:-/tmp}/kv-snap.XXXXXX")
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
export HOME="$dir" SHELL=/bin/sh XDG_RUNTIME_DIR="$dir"
one="$dir/one.sock" two="$dir/two.sock"
trap 'for s in "$one" "$two"; do if [[ -S $s ]]; then tmux -S "$s" kill-session -t "=snap" 2>/dev/null || true; fi; done' EXIT
tmux -S "$one" -f /dev/null new-session -d -s snap -n work -x 100 -y 30 /bin/sh -c '
    "$1" report claude working || exit 1
    cat
    exit 0
' snapshot "$bin"
tmux -S "$two" -f /dev/null new-session -d -s snap -n work -x 100 -y 30 /bin/cat

# Everything that can hold a text of a person or a program carries the marker.
marker=planted-prompt-text
for _ in {1..100}; do
    report=$(tmux -S "$one" show-options -pqv -t %0 @kovan-report)
    [[ $report == */claude/working ]] && break
    sleep .02
done
[[ $report == */claude/working ]] || fail "missing report"
stamp=${report%%/*}
sleep 10
tmux -S "$one" set-option -pt %0 @kovan-task "$marker"
tmux -S "$one" set-option -pt %0 @kovan-name "$marker"
[[ $(tmux -S "$one" show-options -pqv -t %0 @kovan-report-owner) == */"$stamp/claude/working" ]] || fail "unbound report"
tmux -S "$one" select-pane -t %0 -T "$marker"
tmux -S "$one" rename-window -t snap:work "$marker"
before=$(date +%s)000
"$bin" -S "$one" snapshot > "$dir/one.json"
"$bin" -S "$two" snapshot --json > "$dir/two.json"
# The report is at least ten seconds old. It must retain the exact time of the writer.
jq -e --argjson before "$before" --argjson stamp "$stamp" '
    .version==1 and .captured_ms>=$before and .finished_ms>=.captured_ms and .skipped==0 and (.panes|length)==1 and
    (.panes[0] | .state=="working" and .agent=="claude" and .state_source=="report" and .state_reason=="pane_report"
     and .captured_ms>=$before and .evidence_ms==$stamp and .captured_ms-.evidence_ms>=10000)
' "$dir/one.json" >/dev/null || fail "first server"
jq -e '.panes[0] | .evidence_ms==.captured_ms' "$dir/two.json" >/dev/null || fail "evidence without a report"
if grep -q -e "$marker" -e '/claude/working' -e '"cat' "$dir/one.json" "$dir/two.json"; then fail "free text"; fi
jq -e 'has("clients") | not' "$dir/one.json" >/dev/null || fail "unexpected client list"
"$bin" -S "$one" snapshot --clients --json | jq -e '.clients == []' >/dev/null || fail "detached clients"
# Names only on request, and never the running command.
jq -e '.panes[0].synchronized == false' "$dir/one.json" >/dev/null || fail "sync default"
tmux -S "$one" set-option -wt snap synchronize-panes on
"$bin" -S "$one" snapshot --clients | jq -e '.panes[0].synchronized == true' >/dev/null || fail "window sync"
tmux -S "$one" set-option -pt %0 synchronize-panes off
"$bin" -S "$one" snapshot | jq -e '.panes[0].synchronized == false' >/dev/null || fail "local sync override"
tmux -S "$one" set-option -put %0 synchronize-panes
tmux -S "$one" set-option -wt snap synchronize-panes off
"$bin" -S "$one" snapshot --names | jq -e --arg m "$marker" '.panes[0] | .name==$m and .session=="snap" and .window=="0 \($m)"' >/dev/null || fail "names"
"$bin" -S "$two" snapshot --names | jq -e '.panes[0].name=="pane %0"' >/dev/null || fail "a command as a name"

# Both servers call their pane %0. Only the pin tells them apart, and it equals the pin of the machine inventory.
[[ $(jq -r '.panes[0].pin.pane' "$dir/one.json") == 0 && $(jq -r '.panes[0].pin.pane' "$dir/two.json") == 0 ]] || fail "pane ids"
[[ $(jq -cS '.panes[0].pin' "$dir/one.json") != $(jq -cS '.panes[0].pin' "$dir/two.json") ]] || fail "one pin for two servers"
jq -e '.panes[0].state=="unknown"' "$dir/two.json" >/dev/null || fail "a state crossed to the other server"
jq -e '.panes[0] | (has("folder") or has("program") or has("name")) | not' "$dir/one.json" >/dev/null || fail "a name that nobody asked for"
[[ $(jq -cS '.panes[0].pin' "$dir/one.json") == $("$bin" -S "$one" machine-inventory | jq -cS '.panes[0].pin') ]] || fail "pin differs from the inventory"

# Another process in the same pane is another subject.
old=$(jq -cS '.panes[0].pin' "$dir/two.json")
tmux -S "$two" respawn-pane -k -t %0 "/bin/sh -i"
[[ $("$bin" -S "$two" snapshot | jq -cS '.panes[0].pin') != "$old" ]] || fail "a new process kept the old pin"

# Two programs started one after the other from one shell: the pin stays, the process does not.
if [[ $(uname) == Linux || $(uname) == Darwin ]]; then
    running() {
        for _ in {1..100}; do
            # On macOS /bin/sh is a program that starts bash.
            now=$(tmux -S "$two" display-message -pt %0 '#{pane_current_command}')
            [[ $now == "$1" || $1$now == shbash ]] && return 0
            sleep 0.05
        done
        fail "$1 did not start"
    }
    running sh
    tmux -S "$two" send-keys -t %0 'sleep 300' Enter
    running sleep
    "$bin" -S "$two" snapshot > "$dir/first.json"
    tmux -S "$two" send-keys -t %0 C-c
    running sh
    tmux -S "$two" send-keys -t %0 'sleep 300' Enter
    running sleep
    "$bin" -S "$two" snapshot > "$dir/second.json"
    [[ $(jq -cS '.panes[0].pin' "$dir/first.json") == $(jq -cS '.panes[0].pin' "$dir/second.json") ]] || fail "the shell changed"
    jq -e '.panes[0].process | .pid>0 and .started>0' "$dir/first.json" >/dev/null || fail "no process"
    [[ $(jq -cS '.panes[0].process' "$dir/first.json") != $(jq -cS '.panes[0].process' "$dir/second.json") ]] || fail "two programs, one subject"

    # What a tab can be called: the last part of the folder, and the program without its words. The way to the folder is in no document.
    named() {
        for _ in {1..100}; do
            "$bin" -S "$two" snapshot --names > "$dir/named.json"
            if grep -q -e "$dir" -e secret-word "$dir/named.json"; then fail "a whole path, or the words of a program"; fi
            jq -e --arg f "$1" --arg p "$2" '.panes[0] | .folder==$f and (.program==$p or ($p=="sh" and .program=="bash"))' "$dir/named.json" >/dev/null && return 0
            sleep 0.05
        done
        fail "not $1 and $2: $(jq -c '.panes[0] | [.folder, .program]' "$dir/named.json")"
    }
    mkdir -p "$dir/way/two  words" "$dir/way/;a#{pid}\"b"
    tmux -S "$two" send-keys -t %0 C-c
    running sh
    tmux -S "$two" send-keys -t %0 'cd; clear' Enter
    named '~' sh
    # The system tells the true name of a folder. HOME can hold another one: /tmp on a Mac, a link to another disk.
    HOME="$dir/way/.." named '~' sh
    tmux -S "$two" send-keys -t %0 "cd 'way/two  words'" Enter
    named 'two  words' sh
    tmux -S "$two" send-keys -t %0 'tail -f /dev/null secret-word' Enter
    named 'two  words' tail
    tmux -S "$two" send-keys -t %0 C-c
    running sh
    tmux -S "$two" send-keys -t %0 "cd '../;a#{pid}\"b'" Enter
    named ';a#{pid}"b' sh
    tmux -S "$two" send-keys -t %0 'cd /' Enter
    named / sh
    # Its own row for each pane, also when a tab or a line end stands in the name of a folder.
    odd="$dir/way/"$'tab\there\nend'
    mkdir "$odd"
    tmux -S "$two" new-window -d -t snap: -c "$odd" -n odd /bin/cat
    # A pane whose program changes while it is read is left out of that answer, and a new one is a shell first.
    for _ in {1..100}; do
        "$bin" -S "$two" snapshot --names > "$dir/named.json"
        jq -e '[.panes[] | .folder] == ["/", "tab here end"]' "$dir/named.json" >/dev/null && break
        sleep 0.05
    done
    jq -e '[.panes[] | .folder] == ["/", "tab here end"]' "$dir/named.json" >/dev/null || fail "folders of two panes"
    tmux -S "$two" kill-window -t snap:odd
fi

# A pane whose process ended and that was kept open is down. It does not hide the others.
tmux -S "$two" set-option -g remain-on-exit on
tmux -S "$two" new-window -d -t snap: -n ended /bin/true
for _ in {1..100}; do
    [[ $(tmux -S "$two" display-message -pt snap:ended '#{pane_dead}') == 1 ]] && break
    sleep 0.05
done
"$bin" -S "$two" snapshot | jq -e '(.panes|length)==2 and any(.panes[]; .state=="down" and .process==null) and any(.panes[]; .state!="down")' >/dev/null || fail "an ended pane"
"$bin" -S "$two" snapshot --names | jq -e 'any(.panes[]; .state=="down" and (has("program")|not))' >/dev/null || fail "the program of an ended pane"

# A failure is exit 1 with nothing on stdout.
rc=0
"$bin" -S "$dir/none.sock" snapshot > "$dir/none.json" 2>/dev/null || rc=$?
[[ $rc == 1 && ! -s $dir/none.json ]] || fail "a missing server (rc $rc)"
rc=0
"$bin" -S "$one" -t snap snapshot > "$dir/none.json" 2>/dev/null || rc=$?
[[ $rc == 1 && ! -s $dir/none.json ]] || fail "-t was accepted (rc $rc)"
rc=0
"$bin" -S "$one" snapshot --all > "$dir/none.json" 2>/dev/null || rc=$?
[[ $rc == 1 && ! -s $dir/none.json ]] || fail "an unknown flag was accepted (rc $rc)"
echo "PASS  identity, state, reason and read time come from one pass"

# Compare only the app-specific value, never log the system identifier.
app=04d65a48851b49bc8ed90017ef1858a4
if [[ $(uname -s) == Linux ]] && expected=$(/usr/bin/systemd-id128 --app-specific="$app" machine-id 2>/dev/null); then
    jq -es --arg expected "$expected" '
        all(.[]; .version == 1 and .host == $expected and (.host | test("^[0-9a-f]{32}$")))
    ' "$dir/one.json" "$dir/two.json" >/dev/null || fail "missing or wrong application-specific host"
    tmux -S "$two" kill-session -t '=snap'
    tmux -S "$two" -f /dev/null new-session -d -s snap /bin/cat
    "$bin" -S "$two" snapshot --names --clients > "$dir/restarted.json"
    jq -es '.[0].host == .[1].host and .[0].panes[0].pin.server != .[1].panes[0].pin.server' \
        "$dir/two.json" "$dir/restarted.json" >/dev/null || fail "host changed with the server"
    echo "PASS  host stays stable across servers and restart"
else
    jq -e 'has("host") | not' "$dir/one.json" >/dev/null || fail "unexpected host"
fi

# In a private mount namespace use a known test value, then an empty ID.
if [[ $(uname -s) == Linux && -x /usr/bin/systemd-id128 ]] && command -v bwrap >/dev/null &&
    bwrap --ro-bind / / --dev /dev --proc /proc --ro-bind /dev/null /etc/machine-id /bin/true 2>/dev/null; then
    marker_id=1234567890abcdef1234567890abcdef
    printf '%s\n' "$marker_id" > "$dir/id"
    private_snapshot() {
        bwrap --ro-bind / / --dev /dev --proc /proc --ro-bind "$dir/id" /etc/machine-id \
            "$bin" -S "$one" snapshot > "$dir/private.json" 2>"$dir/private.err"
        if grep -Fqi "$marker_id" "$dir/private.json" "$dir/private.err"; then fail "system ID exposed"; fi
    }
    private_snapshot
    jq -e '.host | test("^[0-9a-f]{32}$")' "$dir/private.json" >/dev/null || fail "no derived host"
    : > "$dir/id"
    private_snapshot
    jq -e '.version==1 and (has("host")|not)' "$dir/private.json" >/dev/null || fail "empty ID"
    [[ ! -s $dir/private.err ]] || fail "host lookup leaked diagnostics"
    echo "PASS  private machine ID stays private, empty ID omits host"
else
    echo "SKIP  private machine ID checks need systemd-id128 and a private mount namespace"
fi
