#!/usr/bin/env bash
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE
# Keep the full socket path below macOS's 104-byte limit. Count bytes,
# since an inherited TMPDIR may contain multibyte characters.
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 64 ]]; then base=/tmp; fi
dir=$(mktemp -d "$base/kv-start.XXXXXX")
socket="$dir/test.sock"
bin=${KOVAN_BIN:-./target/debug/kovan}
export HOME="$dir" SHELL=/bin/sh XDG_RUNTIME_DIR="$dir"
trap 'if [[ -S $socket ]]; then tmux -S "$socket" kill-session -t "=garden" 2>/dev/null || true; tmux -S "$socket" kill-session -t "=neighbor"; fi' EXIT
tmux -S "$socket" -f /dev/null new-session -d -s neighbor /bin/cat
tmux -S "$socket" set-option -g mouse off
if "$bin" -S "$socket" start --detach neighbor 2>/dev/null; then exit 1; fi
"$bin" -S "$socket" start --detach garden &
starter=$!
"$bin" -S "$socket" start --detach garden
wait "$starter"
if "$bin" -S "$socket" -t garden start --detach other 2>/dev/null; then exit 1; fi
"$bin" -S "$socket" -t garden list | jq -e 'length==1' >/dev/null
before=$(tmux -S "$socket" list-panes -s -t garden: -F '#{pane_id} #{pane_pid}')
"$bin" -S "$socket" start --detach garden
[[ $(tmux -S "$socket" list-panes -s -t garden: -F '#{pane_id} #{pane_pid}') == "$before" ]] || fail
# Each apostrophe needs quoting for the shell and twice more for tmux.
# The path fits, but the resulting hook exceeds tmux's message size.
source "$(dirname "$0")/test-root.sh"
test_root kv-start-hook
part=$(printf '%190s' '' | tr ' ' "'")
prefix="$root/$part/$part/$part"
mkdir -p "$prefix/bin" "$prefix/lib/kovan"
if ! cmp -s "$bin" "$prefix/bin/kovan"; then cat "$bin" > "$prefix/bin/kovan"; fi
core=$(dirname "$bin")/../core/tmux
[[ -x $core ]] || core=$(dirname "$bin")/../lib/kovan/tmux
if ! cmp -s "$core" "$prefix/lib/kovan/tmux"; then cat "$core" > "$prefix/lib/kovan/tmux"; fi
chmod 700 "$prefix/bin/kovan" "$prefix/lib/kovan/tmux"
KOVAN_LANGUAGE=en "$prefix/bin/kovan" -S "$socket" start --detach garden 2>"$dir/warning" ||
    fail "hook renewal stopped start: $(head -c 160 "$dir/warning")"
[[ $(wc -l < "$dir/warning") -eq 1 ]] && grep -Fq 'sidebar hook' "$dir/warning" ||
    fail "expected one warning about the sidebar hook"
exec 9>&-
[[ $(tmux -S "$socket" list-panes -s -t garden: -F '#{pane_id} #{pane_pid}') == "$before" ]] || fail
[[ $(tmux -S "$socket" show-options -v -t garden mouse) == on ]] || fail
[[ $(tmux -S "$socket" show-options -gv mouse) == off ]] || fail
if "$bin" -S "$socket" start --detach 'no:bad' 2>/dev/null; then exit 1; fi
if "$bin" -S "$socket" start --detach '-invalid' 2>/dev/null; then exit 1; fi
[[ $(tmux -S "$socket" list-sessions -F '#{session_name}' | wc -l) -eq 2 ]] || fail
[[ $(tmux -S "$socket" list-panes -t neighbor: -F '#{pane_id}' | wc -l) -eq 1 ]] || fail
"$bin" -S "$socket" -t neighbor open &
first=$!
"$bin" -S "$socket" -t neighbor open &
second=$!
wait "$first"
wait "$second"
[[ $(tmux -S "$socket" list-panes -t neighbor: -F '#{@kovan-sidebar}' | grep -c '^1$') -eq 1 ]] || fail
echo "PASS  dedicated shell, idempotent resume, session-local mouse, invalid names"

# A server that KOVAN begins keeps 10,000 rows for each pane. One that runs already, by whomever, keeps its own number.
[[ $(tmux -S "$socket" show-options -gv history-limit) == 2000 ]] || fail
root="$dir/own"
mkdir -m 700 "$root"
export TMUX_TMPDIR="$root"
source "$(dirname "$0")/own-server.sh"
rows() { own kovan list-panes -a -F '#{session_name} #{history_limit} #{@kovan-sidebar}' | grep -v ' 1$' | sort | tr -d '\n'; }
trap 'own kovan kill-session -t "=one" 2>/dev/null || true; own kovan kill-session -t "=two" 2>/dev/null || true
    tmux -S "$socket" kill-session -t "=garden" 2>/dev/null || true; tmux -S "$socket" kill-session -t "=neighbor"' EXIT
"$bin" start --detach one
[[ $(rows) == 'one 10000 ' ]] || fail "$(rows)"
# Somebody has set another number since. The next session of this server does not put it back.
own kovan set-option -g history-limit 700
"$bin" launch shell "$dir" --session two --yes --wait >/dev/null
[[ $(own kovan show-options -gv history-limit) == 700 && $(rows) == *'two 700 '* ]] || fail "$(rows)"
echo "PASS  a server of KOVAN keeps 10,000 rows for a pane, and one that runs keeps its number"
