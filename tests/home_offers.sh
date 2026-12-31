#!/usr/bin/env bash
# An empty Home says which agents the key N would offer, before anybody presses it: none, one, both, in both languages.
# The two programs here are stand-ins. Whoever starts one of them leaves a mark, and there must be none at the end.
set -euo pipefail
umask 022
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; screen >&2 || true; exit 1; }
unset TMUX TMUX_PANE KOVAN_LANGUAGE XDG_CONFIG_HOME
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
[[ $bin == /* ]] || bin="$PWD/$bin"
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 50 ]]; then base=/tmp; fi
root=$(mktemp -d "$base/kv-off.XXXXXX")
root=$(cd "$root" && pwd -P)
mkdir -p "$root/home" "$root/none" "$root/one" "$root/both" "$root/later"
export HOME="$root/home" LC_ALL=C.UTF-8 SHELL=/bin/sh TMUX_TMPDIR="$root" XDG_STATE_HOME="$root" XDG_RUNTIME_DIR="$root"
source "$(dirname "$0")/own-server.sh"
sock="$root/s"
work="$root/tmux-$(id -u)/default"   # the server that tmux makes below this folder
trap 'tmux -S "$work" kill-session -t "=work" 2>/dev/null || true; if [[ -S $sock ]]; then for s in none one both later turkish nothing inside filter; do tmux -S "$sock" kill-session -t "=$s" 2>/dev/null || true; done; fi' EXIT

tool() { # FILE: a program that says that it was started
    printf '#!/bin/sh\necho "$0" >> "%s/started"\n' "$root" > "$1"
    chmod 755 "$1"
}
tool "$root/one/codex"
tool "$root/both/claude"
tool "$root/both/codex"

at=none
screen() { tmux -S "$sock" capture-pane -p -t "=$at:"; }
press() { tmux -S "$sock" send-keys -t "=$at:" "$@"; }
sees() { # WORDS: wait until they stand on the screen
    for _ in $(seq 200); do
        if screen | grep -qF -- "$1"; then return 0; fi
        sleep 0.05
    done
    fail "never seen: $1"
}
line() { # WORDS: the hint of the key N reads so to its end
    for _ in $(seq 200); do
        if screen | grep -qE -- "N   $1 *\$"; then return 0; fi
        sleep 0.05
    done
    fail "the hint is not: N   $1"
}
open() { # NAME LANGUAGE FOLDER COLUMNS ROWS [inside]: there the word kovan alone opens the sidebar
    at=$1
    local apart='-u TMUX -u TMUX_PANE' word=''
    if [[ ${6:-} == inside ]]; then apart='' word=home; fi
    tmux -S "$sock" -f /dev/null new-session -d -s "$1" -x "$4" -y "$5" \
        "/usr/bin/env $apart KOVAN_LANGUAGE=$2 PATH='$root/$3' '$bin' $word; exec /bin/cat"
}

# Both, and N offers the very same two. A look and a way back start nothing.
open both en both 80 24
sees 'No local sessions yet'
line 'Choose agent: claude, codex'
press N
sees 'Enter Next'
screen | grep -q 'claude.*codex.*Choose' || fail "N offers something else than the hint"
press Escape
line 'Choose agent: claude, codex'

sees 'w   Open a shell'

# The small n is the filter and nothing is there to filter: Home says which key was meant, and the hint stays.
press n
sees 'Shift+N chooses an agent.'
line 'Choose agent: claude, codex'

# One. The narrowest Home has room for it.
open one en one 40 9
line 'Choose agent: codex'
if screen | grep -q claude; then fail "an agent that is not there"; fi

# None: the hint and the key say the same.
open none en none 80 24
line 'No claude or codex on the PATH'
press N
sees 'No claude or codex on the PATH. w opens a shell.'

# One that comes while Home is open is there with the next reading.
open later en later 80 24
line 'No claude or codex on the PATH'
tool "$root/later/claude"
press r
line 'Choose agent: claude'

open turkish tr both 40 9
line 'Ajan seç: claude, codex'
open nothing tr none 40 9
line 'PATH üzerinde claude/codex yok'

# Inside tmux N starts nothing, so nothing is promised, and the key says why.
open inside en both 80 24 inside
line 'Choose agent'
press N
sees 'Inside tmux: use a regular terminal.'

# The small n on an empty Home hides nothing: the first session that comes is seen. From then on it is the filter and nothing else.
open filter en both 80 24
line 'Choose agent: claude, codex'
press n
sees 'Shift+N chooses an agent.'
own default -f /dev/null new-session -d -s work -x 80 -y 24 'exec /bin/cat'
press r
sees 'work'
if screen | grep -qF 'No matching panes.'; then fail "a filter that nobody asked for"; fi
press n
sees 'No matching panes.'
if screen | grep -qF 'Shift+N'; then fail "a word about another key"; fi
# A filter that is on when the last session goes is off behind the next n.
tmux -S "$work" kill-session -t "=work"
press r
line 'Choose agent: claude, codex'
press n
sees 'Shift+N chooses an agent.'
own default -f /dev/null new-session -d -s work -x 80 -y 24 'exec /bin/cat'
press r
sees 'work'
if screen | grep -qF 'No matching panes.'; then fail "the filter of before"; fi

[[ ! -e $root/started ]] || fail "a program was started: $(cat "$root/started")"
echo "PASS  an empty Home names the agents that N would offer"
