#!/usr/bin/env bash
# `rang` in a snapshot: KOVAN's own server counts the bells of a window, also while nobody looks at it. No agent and no person's server.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[*]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
bin=$(realpath "${KOVAN_BIN:-"$PWD/target/debug/kovan"}")
dir=$(mktemp -d "${TMPDIR:-/tmp}/kv-bell.XXXXXX")
export HOME="$dir" SHELL=/bin/sh TMUX_TMPDIR="$dir" XDG_RUNTIME_DIR="$dir" XDG_STATE_HOME="$dir/state"
root="$dir"
source "$(dirname "$0")/own-server.sh"
trap 'own kovan kill-server 2>/dev/null || true; if [[ -S $dir/other ]]; then tmux -S "$dir/other" kill-session -t "=bell" 2>/dev/null || true; fi' EXIT

"$bin" start --detach bell > /dev/null
own kovan new-window -d -t bell: -n ringer /bin/cat
own kovan new-window -d -t bell: -n quiet /bin/cat
rang() { "$bin" "$@" snapshot --names | jq -c --arg w "$window" '.panes[] | select(.window | endswith(" " + $w)) | .rang'; }
is() { # NUMBER [SERVER...]: soon, since the hook runs behind the output
    local want=$1 now=""
    shift
    for _ in {1..100}; do now=$(rang "$@"); [[ $now == "$want" ]] && return 0; sleep 0.02; done
    fail "$window: $now and not $want"
}
# cat gives back what it gets; behind Ctrl+V the bell is a letter like another.
ring() { "$@" send-keys -t bell:ringer C-v C-g Enter; }

window=ringer; is null -L kovan
for n in 1 2 3; do ring own kovan; is "$n" -L kovan; done
window=quiet; is null -L kovan
# The number comes also without names: it is no text of anybody.
"$bin" -L kovan snapshot | jq -e '[.panes[].rang | select(.)] == [3]' > /dev/null || fail "without names"

# What a person has appended goes on, and counts nothing twice. What a person has set stands alone: then there is tmux's own mark, which was set long ago.
own kovan set-hook -ga alert-bell 'set-option -g @theirs yes'
window=ringer; ring own kovan; is 4 -L kovan
[[ $(own kovan show-options -gv @theirs) == yes ]] || fail "the hook of the person did not run"
own kovan set-hook -g alert-bell 'set-option -g @theirs alone'
ring own kovan
for _ in {1..100}; do [[ $(own kovan show-options -gv @theirs) == alone ]] && break; sleep 0.02; done
[[ $(own kovan show-options -gv @theirs) == alone ]] || fail "the hook that the person has set did not run"
is 4 -L kovan
"$bin" start --detach second > /dev/null
[[ $(own kovan show-hooks -g alert-bell) != *kovan-rang* ]] || fail "KOVAN put its hook over the one of the person"

# A text in the place of the number is no number.
own kovan set-option -w -t bell:ringer @kovan-rang 'made up 7'
is 1 -L kovan

# The server of somebody else: nothing is changed there, and the mark of tmux says the first bell.
tmux -S "$dir/other" -f /dev/null new-session -d -s bell -n first /bin/cat
tmux -S "$dir/other" new-window -d -t bell: -n ringer /bin/cat
window=ringer; is null -S "$dir/other"
ring tmux -S "$dir/other"; is 1 -S "$dir/other"
[[ $(tmux -S "$dir/other" show-hooks -g alert-bell) != *kovan* ]] || fail "a hook on the server of somebody else"
echo "PASS  the bells of a window: counted on KOVAN's own server, looked at or not, and never twice"
