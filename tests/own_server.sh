#!/usr/bin/env bash
# A test whose folder is taken away in the middle ends nobody else's server. Run from the project root.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KV_CORE
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 64 ]]; then base=/tmp; fi
root=$(mktemp -d "$base/kv-own.XXXXXX")
export TMUX_TMPDIR="$root"
source "$(dirname "$0")/own-server.sh"

# The one of a person, in the place where tmux puts it. Its name is of this run alone.
name="kv-person-$$-$RANDOM"
person="/tmp/tmux-$(id -u)/$name"
trap 'tmux -S "$person" kill-session -t "=work" 2>/dev/null || true' EXIT
env -u TMUX_TMPDIR tmux -L "$name" -f /dev/null new-session -d -s work 'exec sleep 300'
[[ -S $person ]] || fail "tmux has another place here: $(env -u TMUX_TMPDIR tmux -L "$name" display-message -p '#{socket_path}')"

own "$name" -f /dev/null new-session -d -s test 'exec sleep 300'
[[ $(own "$name" list-sessions -F '#{session_name}') == test ]] || fail 'the server of the test'
[[ $(tmux -L "$name" list-sessions -F '#{session_name}') == test ]] || fail 'KOVAN finds another server by that name'
own "$name" kill-server
[[ $(tmux -S "$person" list-sessions -F '#{session_name}') == work ]] || fail 'the other one has gone with it'

mv "$root" "$root.away"
# The control: by its name alone the test would have the server of the person in its hands now.
if [[ $(tmux -L "$name" list-sessions -F '#{session_name}' 2>/dev/null) == work ]]; then
    echo 'by its name alone: the server of the person'
else
    echo 'by its name alone: nobody, this tmux takes no other place'
fi
if own "$name" kill-server 2>/dev/null; then fail 'something was ended'; fi
[[ $(tmux -S "$person" list-sessions -F '#{session_name}') == work ]] || fail 'the server of the person is gone'

# Nobody goes back to the name. smoke, desk and sidebar_race use names of their own run.
if grep -nE '(tmux|KV_CORE"?)( -N)? -L ' "$(dirname "$0")"/*.sh | grep -vE '/(own_server|own-server|smoke|desk|sidebar_race)\.sh:'; then
    fail 'these ask tmux by a name; take own NAME'
fi
echo 'own server: only the one below the folder of the test'
