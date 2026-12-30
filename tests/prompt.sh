#!/usr/bin/env bash
# `prompt` in a snapshot: the shell of a pane is in front and its line editor reads. A question of the shell itself is none, nor is a program.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[*]}" "$*" >&2; exit 1; }
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE
bin=$(realpath "${KOVAN_BIN:-"$PWD/target/debug/kovan"}")
dir=$(mktemp -d "${TMPDIR:-/tmp}/kv-prompt.XXXXXX")
export HOME="$dir" SHELL=/bin/sh TERM=xterm-256color TMUX_TMPDIR="$dir" XDG_RUNTIME_DIR="$dir" XDG_STATE_HOME="$dir/state"
root="$dir"
source "$(dirname "$0")/own-server.sh"
trap 'own kovan kill-session -t "=prompt" 2>/dev/null || true' EXIT
bash=$(command -v bash) zsh=$(command -v zsh || true)
# On a Mac /bin/sh is a small program that becomes bash, and tmux says so.
sh=sh
[[ $(uname -s) != Darwin ]] || sh=bash
mkdir "$dir/work"
touch "$dir/work/one" "$dir/work/two"
printf 'read -p "Go? " a\n' > "$dir/work/steps.sh"
"$bin" start --detach prompt > /dev/null

pane() { # COMMAND...: a new window with this first process
    own kovan kill-window -t prompt:trial 2>/dev/null || true
    own kovan new-window -d -t prompt: -n trial -c "$dir/work" "$@"
}
type_() { own kovan send-keys -t prompt:trial -l "$1"; }
enter() { own kovan send-keys -t prompt:trial Enter; }
shown() { own kovan capture-pane -pJ -t prompt:trial; }   # a question is longer than the row
now() { "$bin" -L kovan snapshot --names | jq -r '.panes[] | select(.window | endswith(" trial")) | "\(.prompt // false) \(.program)"'; }
is() { # WANTED WHAT [TEXT]: TEXT stands on the screen, and soon it is so
    local told=""
    for _ in {1..150}; do
        if [[ $(shown) == *"${3:-}"* ]]; then
            told=$(now)
            [[ $told == "$1" ]] && return 0
        fi
        sleep 0.02
    done
    fail "$2: $told and not $1: $(shown | grep . | tail -n 2)"
}
asks() { # SHELL LINE TEXT [WANTED]: the line makes the shell itself ask, or run something
    type_ "$2"; enter
    is "${4:-false} $1" "$1, $2" "$3"
}

begin() { pane "$bash" --norc --noprofile -i; is "true bash" "bash at its prompt" '$'; }
begin; type_ 'echo ab'; is "true bash" "half a line" 'echo ab'
own kovan send-keys -t prompt:trial C-r; is "true bash" "a search back" 'search'
# A shell in a shell is one as well, and so is the one behind the sh of a command.
begin; asks bash 'PS1="in> " bash --norc --noprofile -i' $'\nin> ' true
pane "$bash --norc --noprofile -i"; is "true bash" "bash behind sh" '$'
begin; asks bash 'read -p "Go? " a' 'Go?'; type_ y; enter; is "true bash" "behind the answer" 'Go? y'
for line in 'read -n1 -p "Go? " a' 'read -s -p "Go? " a' 'read -s -n1 -p "Go? " a' '. ./steps.sh' 'exec bash steps.sh'; do begin; asks bash "$line" 'Go?'; done
begin; asks bash 'select a in yes no; do break; done' '#?'
# The program in front is another one, however the terminal is set.
begin; asks cat 'cat' 'cat'
begin; asks less 'less steps.sh' 'steps.sh'
pane less steps.sh; is "false less" "a program as the first process" 'steps.sh'
pane bash steps.sh; is "false bash" "a script as the first process" 'Go?'
# A script has its programs in its own job, and tmux calls that by the name of the shell. Such a program sets the terminal like a line editor.
printf 'less long\necho over\n' > "$dir/work/page.sh"
for n in {1..60}; do echo "Go on? $n"; done > "$dir/work/long"
for line in 'bash page.sh' 'exec bash page.sh' '(less long; echo over)' "sh -c 'less long; true'" "bash -c 'cat long | less; true'" 'a=$(less long > /dev/tty)'; do
    begin; type_ "$line"; is "true bash" "before $line" "${line##* }"; enter
    is "false $([[ $line == sh* ]] && echo "$sh" || echo bash)" "$line" 'Go on? 20'
    # Not only in the first moment.
    sleep 0.3
    [[ $(now) == false* ]] || fail "$line: $(now)"
done
# A job behind the prompt is none in front of it.
begin; asks bash 'sleep 60 &' '[1]' true
# The editor of the shell reads here as well, and nothing tells it from a prompt.
begin; asks bash 'read -e -p "Go? " a' 'Go?' true

if [[ -n $zsh ]]; then
    begin() { pane "$zsh" -f -i; is "true zsh" "zsh at its prompt" '%'; }
    begin; type_ 'echo ab'; is "true zsh" "half a line" 'echo ab'
    begin; asks zsh 'rm *' '[yn]?'; type_ n; is "true zsh" "behind the answer" '[yn]? n'
    [[ -e $dir/work/one ]] || fail "zsh has deleted"
    for line in 'read "a?Go? "' 'read -q "a?Go? "' 'read -k1 "a?Go? "' 'read -s -k1 "a?Go? "'; do begin; asks zsh "$line" 'Go?'; done
else
    echo 'SKIP no zsh on this computer'
fi
echo 'prompt: a line editor reads, and no question looks like it'
