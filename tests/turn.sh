#!/usr/bin/env bash
# The program is changed while KOVAN is open: the old file is put aside under its own name, another one stands in its place. Whatever
# the old Home begins behind that is written down with the place of the installation, not with the one where the old file lies now,
# and `open --all` still knows the old sidebar.
set -euo pipefail
umask 022
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; picture >&2 || true; exit 1; }
unset TMUX TMUX_PANE KOVAN_LANGUAGE
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
[[ $bin == /* ]] || bin="$PWD/$bin"
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 50 ]]; then base=/tmp; fi
root=$(mktemp -d "$base/kv-turn.XXXXXX")
root=$(cd "$root" && pwd -P)
mkdir -p "$root/home" "$root/a place/bin" "$root/a place/lib/kovan"
export HOME="$root/home" LC_ALL=C.UTF-8 SHELL=/bin/sh TMUX_TMPDIR="$root" XDG_STATE_HOME="$root" XDG_RUNTIME_DIR="$root" KOVAN_LANGUAGE=en
client="$root/a place/bin/kovan" lib="$root/a place/lib/kovan"
tmux="$lib/tmux"
person="$root/s"                      # the terminal of the person
own="$root/tmux-$(id -u)/kovan"       # the server that KOVAN begins below this folder
trap '"$tmux" -S "$person" kill-session -t "=home" 2>/dev/null || true; for s in work main; do "$tmux" -S "$own" kill-session -t "=$s" 2>/dev/null || true; done' EXIT

put() { # SOURCE PLACE: whole, as a new file
    cat "$1" > "$2.new"
    chmod 755 "$2.new"
    mv -f "$2.new" "$2"
}
picture() { "$tmux" -S "$person" capture-pane -p -t '=home:'; }
k() { "$tmux" -S "$own" "$@"; }
await() { # COMMAND...: until it is true
    for _ in $(seq 200); do
        if "$@" 2>/dev/null; then return 0; fi
        sleep 0.05
    done
    fail "never: $*"
}
sees() { picture | grep -qF -- "$1"; }
sidebar() { k list-panes -t "$1" -F '#{?@kovan-sidebar,side,} #{pane_pid} #{pane_start_command}' | grep '^side '; }
shell() { k list-panes -t "$1" -F '#{?@kovan-sidebar,side,work} #{pane_pid}' | grep '^work '; }
has_sidebar() { [[ $(sidebar "$1" | wc -l) -eq 1 ]]; }

put "$bin" "$client"
put "$(dirname "$bin")/../core/tmux" "$tmux"
version=$("$client" --version | awk '{print $NF}')
"$client" start --detach work > /dev/null
await has_sidebar '=work:'
old=$(sidebar '=work:' | cut -d' ' -f2)
person_shell=$(shell '=work:')
"$tmux" -S "$person" -f /dev/null new-session -d -s home -x 100 -y 30 "/usr/bin/env -u TMUX -u TMUX_PANE '$client' home; exec /bin/cat"
await sees 'work'

# The turn. The old file keeps the name kovan, in a folder with its number: by that name a running sidebar is known.
mkdir "$lib/$version"
cat "$client" > "$client.next"
chmod 755 "$client.next"
mv "$client" "$lib/$version/kovan"
mv "$client.next" "$client"

# The old Home begins a session.
"$tmux" -S "$person" send-keys -t '=home:' w
await k has-session -t '=main'
await has_sidebar '=main:'
hook=$(k show-options -A -t '=main:' after-new-window)
[[ $hook == *"$client"* ]] || fail "the hook does not name the installation: $hook"
[[ $hook != *"$lib/$version"* ]] || fail "the hook names the file that was put aside: $hook"
[[ $(sidebar '=main:') == *"$client"* ]] || fail "the sidebar is another program: $(sidebar '=main:')"
k new-window -t '=main:'
await has_sidebar '=main:'
echo 'PASS  what an old Home begins behind the turn belongs to the installation'

# The sidebar of before is known and refreshed, the shell beside it goes on.
said=$("$client" -S "$own" open --all)
again() { has_sidebar '=work:' && [[ $(sidebar '=work:' | cut -d' ' -f2) != "$old" ]]; }
await again
[[ $said == 'Replaced 1, '* ]] || fail "open --all: $said"
[[ $(shell '=work:') == "$person_shell" ]] || fail 'the shell is another one'
"$client" doctor --json | jq -e '.ready' > /dev/null || fail 'doctor'
echo 'PASS  open --all knows the sidebar of before, and the shell beside it goes on'
