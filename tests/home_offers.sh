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
sock="$root/s"
trap 'if [[ -S $sock ]]; then for s in none one both later turkish nothing inside; do tmux -S "$sock" kill-session -t "=$s" 2>/dev/null || true; done; fi' EXIT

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
line 'Start an agent: claude, codex'
press N
sees 'Choose'
screen | grep -q 'claude.*codex.*Choose' || fail "N offers something else than the hint"
press Escape
line 'Start an agent: claude, codex'

sees 'w   Open a shell'

# One. The narrowest Home has room for it.
open one en one 40 9
line 'Start an agent: codex'
if screen | grep -q claude; then fail "an agent that is not there"; fi

# None: the hint and the key say the same.
open none en none 80 24
line 'No claude or codex on the PATH'
press N
sees 'Neither claude nor codex is on the PATH.'

# One that comes while Home is open is there with the next reading.
open later en later 80 24
line 'No claude or codex on the PATH'
tool "$root/later/claude"
press r
line 'Start an agent: claude'

open turkish tr both 40 9
line 'Ajan başlat: claude, codex'
open nothing tr none 40 9
line 'PATH üzerinde claude/codex yok'

# Inside tmux N starts nothing, so nothing is promised, and the key says why.
open inside en both 100 24 inside
line 'Start an agent'
press N
sees 'You are already inside tmux.'

[[ ! -e $root/started ]] || fail "a program was started: $(cat "$root/started")"
echo "PASS  an empty Home names the agents that N would offer"
