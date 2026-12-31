#!/usr/bin/env bash
# A program and its tmux belong together. A tmux with the number of its program is the one that is taken; one that ought to be there
# and is not, or is another one, is named, and the plain one beside it is never started in its place.
set -euo pipefail
umask 022
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; cat "$root/said" >&2 || true; exit 1; }
unset TMUX TMUX_PANE KOVAN_LANGUAGE
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
[[ $bin == /* ]] || bin="$PWD/$bin"
tmux="$(dirname "$bin")/../core/tmux"
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 50 ]]; then base=/tmp; fi
root=$(mktemp -d "$base/kv-pair.XXXXXX")
root=$(cd "$root" && pwd -P)
mkdir -p "$root/home" "$root/away" "$root/a place/bin" "$root/a place/lib/kovan"
export HOME="$root/home" LC_ALL=C.UTF-8 TMUX_TMPDIR="$root" XDG_STATE_HOME="$root" XDG_RUNTIME_DIR="$root"
client="$root/a place/bin/kovan" lib="$root/a place/lib/kovan"

put() { # SOURCE PLACE MODE: whole, as a new file
    cat "$1" > "$2.new"
    chmod "$3" "$2.new"
    mv -f "$2.new" "$2"
}
sum() { # FILE
    if command -v sha256sum > /dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}
core() { # pass|fail WORDS: what doctor says of the tmux; its exit goes with it
    local rc=0
    "$client" doctor --json > "$root/said" || rc=$?
    jq -e --arg status "$1" --arg words "$2" 'any(.checks[]; .id == "core" and .status == $status and .message == $words)' "$root/said" > /dev/null || fail "not: $1, $2"
    if [[ $1 == pass ]]; then [[ $rc == 0 ]] || fail "exit $rc"; else [[ $rc == 1 ]] || fail "exit $rc"; fi
}
decoy() { # FILE: whoever starts it leaves a mark
    printf '#!/bin/sh\necho "$0" >> "%s/started"\necho "tmux 3.8a"\n' "$root" > "$1"
    chmod 755 "$1"
}

put "$bin" "$client" 755
version=$("$client" --version | awk '{print $NF}')
own="tmux-$version"

# The installation of today, the plain name alone.
put "$tmux" "$lib/tmux" 755
core pass 'tmux 3.8a starts'

# The tmux of a later version is laid down beside it: nothing changes for this program.
decoy "$lib/tmux-9999.0.0"
sum "$lib/tmux-9999.0.0" > "$lib/tmux-9999.0.0.sha256"
core pass 'tmux 3.8a starts'
[[ ! -e $root/started ]] || fail 'the tmux of another version was started'
echo 'PASS  the plain tmux goes on, also beside the one of a later version'

# With its own number it takes that one. The plain one is of another program now.
put "$tmux" "$lib/$own" 755
sum "$lib/$own" > "$lib/$own.sha256"
decoy "$lib/tmux"
core pass "tmux 3.8a starts ($own)"
"$client" doctor --smoke --json > "$root/said" || fail 'no session with it'
jq -e '.ready and any(.checks[]; .id == "smoke" and .status == "pass")' "$root/said" > /dev/null || fail 'no session with it'
echo 'PASS  the tmux with its own number, and a session with it'

# It is gone, and the sum says that it ought to be there.
mv "$lib/$own" "$root/away/$own"
core fail "Bundled tmux is missing ($own)"
if "$client" -L nobody list > "$root/said" 2>&1; then fail 'a list without its tmux'; fi
grep -qF "$own is missing beside this KOVAN" "$root/said" || fail 'the missing one is not named'

# Other bytes under its name, no right to start it, no sum beside it.
decoy "$lib/$own"
core fail "Bundled tmux is not the one recorded for this version ($own)"
put "$root/away/$own" "$lib/$own" 644
core fail "Bundled tmux is not executable ($own)"
chmod 755 "$lib/$own"
mv "$lib/$own.sha256" "$root/away/"
core fail "Bundled tmux has no readable sum beside it ($own)"

# Both are gone, by one hand that cleaned up. The list of versions still names this one.
mv "$lib/$own" "$root/away/$own"
printf '0.0.1 a b\n%s c d\n' "$version" > "$lib/versions"
core fail "Bundled tmux is missing ($own)"
if "$client" -L nobody list > "$root/said" 2>&1; then fail 'a list without its tmux'; fi
grep -qF "$own is missing beside this KOVAN" "$root/said" || fail 'the missing one is not named'
mv "$root/away/$own" "$root/away/$own.sha256" "$lib/"
core pass "tmux 3.8a starts ($own)"

# A program that was put aside into lib is there to be laid back, and not to be called: it finds no tmux.
put "$bin" "$lib/kovan-$version" 755
if "$lib/kovan-$version" doctor --json > "$root/said"; then fail 'a program put aside calls itself whole'; fi

[[ ! -e $root/started ]] || fail "started in its place: $(cat "$root/started")"
echo 'PASS  a missing or a wrong one is named, and none is taken in its place'
