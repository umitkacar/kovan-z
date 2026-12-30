#!/usr/bin/env bash
# kovan settings: all switches start at forbidden, a person changes them at a terminal, and nothing of a project does.
# A home and an /etc of its own come from two variables that only a debug build knows.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
source "$(dirname "$0")/stand-in.sh"
unset TMUX TMUX_PANE KOVAN_LANGUAGE KOVAN_WORKTREES KOVAN_LINKS KOVAN_CLIPBOARD XDG_CONFIG_HOME
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
[[ $bin == /* ]] || bin="$PWD/$bin"
base=${TMPDIR:-/tmp}
if [[ $base != /* || $(printf '%s' "$base" | wc -c) -gt 64 ]]; then base=/tmp; fi
root=$(mktemp -d "$base/kv-set.XXXXXX")
root=$(cd "$root" && pwd -P)
mkdir -p "$root/home" "$root/etc" "$root/repo"
export KOVAN_TEST_HOME="$root/home" KOVAN_TEST_ETC="$root/etc" LC_ALL=C.UTF-8 SHELL=/bin/sh
file="$root/home/.config/kovan/settings.toml"
sock="$root/s"
trap 'if [[ -S $sock ]]; then tmux -S "$sock" kill-session -t "=t" 2>/dev/null || true; fi' EXIT
if ! grep -aq 'KOVAN_TEST_' "$bin"; then echo "SKIP  a release build has no home for tests"; exit 0; fi
[[ $("$bin" settings --json | jq -r .path) == "$file" ]] || fail "asks for $("$bin" settings --json | jq -r .path)"

says() { # EXPECTED [NAME=VALUE...]: "state held_by fault" of worktrees and links
    local want=$1 got
    shift
    got=$(env "$@" "$bin" settings --json | jq -r '[.switches[:2][] | "\(.state) \(.held_by) \(.fault)"] | join(", ")')
    [[ $got == "$want" ]] || fail "expected '$want', got '$got'"
}
none='forbidden nobody null, forbidden nobody null'

says "$none"
[[ -z $(ls -A "$root/home") ]] || fail "a look has written something"
"$bin" settings | grep -q '^worktrees  Forbidden  nothing chosen yet$' || fail "$("$bin" settings)"
KOVAN_LANGUAGE=tr "$bin" settings | grep -q '^links  *Yasak  *henüz seçilmedi$' || fail "$(KOVAN_LANGUAGE=tr "$bin" settings)"
[[ $("$bin" settings --json | jq -c '[.switches[] | .name, .in_effect]') == '["worktrees",false,"links",false,"clipboard",false]' ]] || fail "$("$bin" settings --json)"
echo 'PASS  all start at forbidden, and a look writes nothing'

# A project tries everything that it can put into the surroundings of whoever works in it.
mkdir -p "$root/repo/.config/kovan" "$root/repo/kovan" "$root/repo/.kovan"
git init -q "$root/repo"
for try in .config/kovan kovan .kovan; do printf 'worktrees = "use"\nlinks = "use"\n' > "$root/repo/$try/settings.toml"; done
printf 'worktrees = "use"\nlinks = "use"\n' > "$root/repo/settings.toml"
printf 'KOVAN_WORKTREES=use\nKOVAN_LINKS=use\n' > "$root/repo/.env"
git -C "$root/repo" config kovan.worktrees use
here=$PWD
cd "$root/repo"
says "$none"
says "$none" HOME="$root/repo" XDG_CONFIG_HOME="$root/repo/.config" XDG_CONFIG_DIRS="$root/repo"
says "$none" XDG_CONFIG_HOME="$root/repo"
says 'forbidden variable null, forbidden variable null' KOVAN_WORKTREES=use KOVAN_LINKS=use
cd "$here"
echo 'PASS  nothing of a project turns a switch'

# At a terminal, by a person.
tmux -S "$sock" -f /dev/null new-session -d -s t -x 160 -y 40 /bin/sh
n=0
at_terminal() { # COMMAND: run it in the pane; its exit status in $rc, its words in $root/said
    n=$((n + 1))
    tmux -S "$sock" send-keys -t '=t:' -l "{ $1; } > '$root/said' 2>&1; echo \$? > '$root/rc$n.part'; mv '$root/rc$n.part' '$root/rc$n'"
    tmux -S "$sock" send-keys -t '=t:' Enter
    for _ in $(seq 200); do
        if [[ -f $root/rc$n ]]; then rc=$(cat "$root/rc$n"); return 0; fi
        sleep 0.05
    done
    fail "no answer to $1: $(tmux -S "$sock" capture-pane -p -t '=t:' | grep . | tail -3)"
}
if "$bin" settings links use </dev/null 2>"$root/said"; then fail 'changed without a terminal'; fi
grep -q 'at a terminal' "$root/said" || fail "$(cat "$root/said")"
[[ -z $(ls -A "$root/home") ]] || fail "a refusal has written something"
at_terminal "'$bin' settings worktrees use"
[[ $rc == 0 ]] || fail "$(cat "$root/said")"
says 'use person null, forbidden nobody null'
printf '# mine\nlinks = "forbidden" # why\nworktrees = "use"\nlater = [1, 2]\n' > "$file"
at_terminal "'$bin' settings links use"
[[ $rc == 0 && $(cat "$file") == $'# mine\nlinks = "use" # why\nworktrees = "use"\nlater = [1, 2]' ]] || fail "$(cat "$file")"
grep -q 'does not know these keys .*: later$' "$root/said" || fail "$(cat "$root/said")"
says 'use person null, use person null'
at_terminal "TMUX_TMPDIR='$root' '$bin' settings clipboard use"
[[ $rc == 0 && $("$bin" settings --json | jq -c '.switches[2] | [.state, .in_effect, .held_by]') == '["use",true,"person"]' ]] || fail "$(cat "$file")"
[[ $(KOVAN_CLIPBOARD=use "$bin" settings --json | jq .switches[2].in_effect) == false ]] || fail 'a variable has allowed it'
[[ $(tail -1 "$root/said") == Allowed. ]] || fail "$(cat "$root/said")"
# A window that turns the switch for a person reads the names in the JSON, and of the answer the first line behind the last empty one.
answer() { awk '/^$/ { getline line } END { print line }' "$root/said"; }
# It also offers for typing what begins with two blanks there, and nothing else. So a line to type always does, and a sentence never.
to_type() { awk '/^$/ { n = 0; next } { line[++n] = $0 } END { for (i = 1; i <= n; i++) if (line[i] ~ /^ /) print line[i] }' "$root/said"; }
sentences() { awk '/^$/ { n = 0; next } { line[++n] = $0 } END { for (i = 1; i <= n; i++) if (line[i] !~ /^  [^ ]/) print line[i] }' "$root/said"; }
speaks() { # LINES TO TYPE: so many, each with two blanks, and no command hides in a sentence
    [[ $(to_type | grep -c '') == "$1" ]] || fail "$1 lines to type: $(cat "$root/said")"
    if to_type | grep -v '^  [^ ]'; then fail "a line to type without its two blanks"; fi
    if sentences | grep -E 'set-option|set-hook'; then fail "a command in a sentence"; fi
}
speaks 0
[[ $(answer) == Allowed. ]] || fail "$(cat "$root/said")"
"$bin" settings --json | jq -e '.version == 1 and (.switches | map(keys) | unique == [["fault", "held_by", "in_effect", "name", "state", "variable"]]) and (.switches | map(.name) | index("clipboard") != null)' >/dev/null ||
    fail "$("$bin" settings --json)"
# To forbid it does not end a server that runs. The command says so, and its last line is the way to do it now.
export TMUX_TMPDIR="$root" XDG_STATE_HOME="$root" XDG_RUNTIME_DIR="$root"
own="$root/tmux-$(id -u)/kovan"
trap 'for s in "$sock" "$own"; do if [[ -S $s ]]; then for n in t main; do tmux -S "$s" kill-session -t "=$n" 2>/dev/null || true; done; fi; done' EXIT
"$bin" start --detach >/dev/null
[[ $(tmux -S "$own" show-options -sv set-clipboard) == on ]] || fail 'the server has not taken it'
# A KOVAN of a program's own beside it speaks of its own server, and none runs there.
mkdir -m 0700 "$root/private"
at_terminal "TMUX_TMPDIR='$root' KOVAN_SERVER_SOCKET='$root/private/s' '$bin' settings clipboard forbidden"
[[ $(tail -1 "$root/said") == Forbidden. ]] || fail "it speaks of the server of the person: $(cat "$root/said")"
at_terminal "TMUX_TMPDIR='$root' '$bin' settings clipboard forbidden"
[[ $(answer) == 'Forbidden. Agents that KOVAN started and that are running now can still copy until all of them have ended.' ]] || fail "$(cat "$root/said")"
[[ $(tmux -S "$own" show-options -sv set-clipboard) == on ]] || fail 'the command has changed a server that runs'
speaks 1
sh -c "$(to_type)" || fail "$(tail -1 "$root/said")"
[[ $(tmux -S "$own" show-options -sv set-clipboard) == external ]] || fail 'the line does not stop it'
at_terminal "TMUX_TMPDIR='$root' '$bin' settings clipboard forbidden"
[[ $(tail -1 "$root/said") == Forbidden. ]] || fail "$(cat "$root/said")"
at_terminal "TMUX_TMPDIR='$root' '$bin' settings clipboard use"
[[ $(answer) == 'Allowed. It begins once all agents that KOVAN started on this computer have ended.' ]] || fail "$(cat "$root/said")"
# The same when the lines for a server of one's own stand behind it.
tmux -S "$root/tmux-$(id -u)/beside" -f /dev/null new-session -d -s main 'exec sleep 300'
at_terminal "TMUX_TMPDIR='$root' '$bin' settings clipboard use"
tmux -S "$root/tmux-$(id -u)/beside" kill-session -t '=main'
speaks 2
grep -q '^  tmux set-hook -g ' "$root/said" || fail "$(cat "$root/said")"
[[ $(answer) == 'Allowed. It begins once all agents that KOVAN started on this computer have ended.' ]] || fail "$(cat "$root/said")"
at_terminal "TMUX_TMPDIR='$root' KOVAN_LANGUAGE=tr '$bin' settings clipboard forbidden"
[[ $(tail -1 "$root/said") == Yasaklandı. ]] || fail "$(cat "$root/said")"
echo 'PASS  whoever turns the clipboard hears what runs on, and how to stop it'
[[ $rc == 0 && $("$bin" settings --json | jq .switches[2].in_effect) == false ]] || fail "$(cat "$file")"
says 'use person null, use person null'
at_terminal "'$bin' settings links maybe"
[[ $rc == 1 ]] || fail 'took a word that it does not know'
echo 'PASS  a person changes one word at a terminal'

# An agent above, by a program of its name.
stand_in "$root/claude"
before=$(cat "$file")
at_terminal "'$root/claude' -c \"'$bin' settings links forbidden; exit \\\$?\""
[[ $rc == 1 ]] || fail 'an agent has changed it'
grep -q 'an agent has started' "$root/said" || fail "$(cat "$root/said")"
[[ $(cat "$file") == "$before" ]] || fail 'the file is another one'
echo 'PASS  not when an agent stands above'

# The owner of the computer, and a variable.
mkdir -m 0755 "$root/etc/kovan"
printf 'worktrees = "forbidden"\n' > "$root/etc/kovan/settings.toml"
chmod 0644 "$root/etc/kovan/settings.toml"
says 'forbidden owner null, use person null'
"$bin" settings --json | jq -e 'all(.switches[]; .in_effect == false)' >/dev/null || fail 'links have an effect without worktrees'
"$bin" settings | grep -q '^links .*; no effect while worktrees are forbidden$' || fail "$("$bin" settings)"
at_terminal "'$bin' settings worktrees use"
[[ $rc == 1 ]] || fail 'moved a switch that is locked'
grep -qF "$root/etc/kovan/settings.toml" "$root/said" || fail "$(cat "$root/said")"
printf 'worktree = "forbidden"\n' > "$root/etc/kovan/settings.toml"
says 'forbidden owner unknown_key, forbidden owner unknown_key'
printf '' > "$root/etc/kovan/settings.toml"
says 'use person null, use person null'
says 'use person null, forbidden variable null' KOVAN_LINKS=forbidden
if [[ $(id -u) != 0 ]]; then
    chmod 0000 "$root/etc/kovan"
    says 'forbidden owner unreadable, forbidden owner unreadable'
    chmod 0755 "$root/etc/kovan"
fi
[[ $(cat "$file") == "$before" ]] || fail 'the file is another one'
echo 'PASS  the owner and a variable only make it stricter'

# The release build beside this one does not know the two variables.
release=${bin%/debug/kovan}/release/kovan
if [[ $release != "$bin" && -x $release ]]; then
    if grep -aq 'KOVAN_TEST_' "$release"; then fail 'the release build knows the folders of the tests'; fi
    [[ $("$release" settings --json | jq -r .path) != "$root"/* ]] || fail 'the release build takes the home of the tests'
    echo 'PASS  the release build takes no other home'
fi
