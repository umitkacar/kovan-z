#!/usr/bin/env bash
# #72: concurrent `kovan open` from clients that do not share the launch lock (each its own
# XDG_RUNTIME_DIR and HOME) must still leave exactly one sidebar in the window.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
source "$(dirname "$0")/test-root.sh"
test_root kv-race
# The sidebars run in the server, and save the layout there: into this folder, not into that of the person.
export HOME="$root" XDG_STATE_HOME="$root/state" SHELL=/bin/sh
export TMUX_TMPDIR="$root"
source "$(dirname "$0")/own-server.sh"
server="kv-race"   # test_root lets one run in at a time
cleanup() { own "$server" kill-server 2>/dev/null || true; }
trap cleanup EXIT
sidebars() {
    own "$server" list-panes -t "=$1:" -F '#{?@kovan-sidebar,1,0}' | grep -c '^1$' || true
}
for round in 1 2 3 4 5 6 7 8 9 10; do
    own "$server" -f /dev/null new-session -d -s "r$round" -x 160 -y 40 /bin/cat
    pids=()
    for client in 1 2 3 4 5 6; do
        dir="$root/r$round-c$client"
        mkdir -p "$dir/run" "$dir/home"
        chmod 700 "$dir/run"
        XDG_RUNTIME_DIR="$dir/run" HOME="$dir/home" XDG_STATE_HOME="$dir/state" "$bin" -L "$server" -t "r$round" open \
            >"$dir/out" 2>&1 &
        pids+=("$!")
    done
    failed=0
    for pid in "${pids[@]}"; do wait "$pid" || failed=$((failed + 1)); done
    count=$(sidebars "r$round")
    [[ $count == 1 ]] || fail "round $round: $count sidebars"
    panes=$(own "$server" list-panes -t "=r$round:" -F x | grep -c x || true)
    [[ $panes == 2 ]] || fail "round $round: $panes panes, an unmarked extra sidebar"
    # Every open succeeds: the losers find the winner's sidebar and change nothing.
    [[ $failed == 0 ]] || fail "round $round: $failed opens failed: $(cat "$root"/r"$round"-c*/out)"
done
echo 'PASS  six concurrent opens from separate clients leave one sidebar, ten rounds'

# A sidebar has its mark a moment after it was made. It is no program of the window before that either; the same words for another window are.
ids() { tr -d '"' | sort | tr '\n' ' '; }
own "$server" new-session -d -s early -x 160 -y 40 /bin/cat
own "$server" new-session -d -s elsewhere -x 160 -y 40 /bin/cat
win=$(own "$server" display-message -p -t '=early:' '#{window_id}')
# Use the two actual launch commands, including tmux's quoting. Remove only the
# marks to replay the interval before open publishes them.
for where in early elsewhere; do
    "$bin" -L "$server" -t "$where" open
done
side() { own "$server" list-panes -t "=$1:" -F '#{?@kovan-sidebar,#{pane_id},}' | grep .; }
here=$(side early)
other=$(side elsewhere)
work=$(own "$server" display-message -pt '=early:' '#{pane_id}')
# Wait for each child to mark itself too. Otherwise a late child can restore
# the option just after this test takes it away.
for pane in "$here" "$other"; do
    for _ in {1..100}; do
        [[ -n $(own "$server" capture-pane -pt "$pane" | tr -d '[:space:]') ]] && break
        sleep .05
    done
    [[ -n $(own "$server" capture-pane -pt "$pane" | tr -d '[:space:]') ]] || fail "silent sidebar $pane"
done
own "$server" join-pane -d -s "$other" -t '=early:'
for pane in "$here" "$other"; do own "$server" set-option -pu -t "$pane" @kovan-sidebar; done
[[ $(own "$server" list-panes -t '=early:' -F '#{pane_id}#{@kovan-sidebar}' | grep -c '^%[0-9]*$') == 3 ]] || fail "a mark is there already"
want=$(printf '%s\n' "$work" "$other" | ids)
listed=$("$bin" -L "$server" -t early list | jq '.[].id' | ids)
[[ $listed == "$want" ]] || fail "list: $listed and not $want"
listed=$("$bin" -L "$server" snapshot | jq --argjson w "${win#@}" '.panes[] | select(.pin.window == $w) | "%\(.pin.pane)"' | ids)
[[ $listed == "$want" ]] || fail "snapshot: $listed and not $want"
echo 'PASS  a sidebar without its mark is no row'
