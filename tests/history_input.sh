#!/usr/bin/env bash
# A real prompt appears while another terminal is looking at history.
set -euo pipefail
unset TMUX TMUX_PANE KOVAN_ACTIVITY_FILE SSH_CONNECTION SSH_TTY STY ZELLIJ
export KOVAN_LANGUAGE=en
source tests/own-server.sh
bin=${KOVAN_BIN:-"$PWD/target/debug/kovan"}
export KV_CORE="${KV_CORE:-$(dirname "$bin")/../core/tmux}"
[[ -x $KV_CORE ]] || KV_CORE=tmux
export TERM=xterm-256color SHELL=/bin/sh
frame() { own viewer capture-pane -pt '=view:'; }
await() {
    local i
    for i in {1..160}; do
        if "$@"; then return 0; fi
        sleep .04
    done
    echo "timeout: $*" >&2
    return 1
}
shown() { [[ $(frame) == *"$1"* ]]; }
asked() { [[ $(own source capture-pane -pt '=source:') == *Choice-pending* ]]; }
cleanup() {
    own viewer kill-session -t '=view' 2>/dev/null || true
    own source kill-session -t '=source' 2>/dev/null || true
}
case_of() (
    root=$(mktemp -d "${TMPDIR:-/tmp}/kv-history.XXXXXX")
    export HOME="$root" TMUX_TMPDIR="$root" XDG_STATE_HOME="$root/state" XDG_RUNTIME_DIR="$root"
    trap cleanup EXIT
    own source -f /dev/null new-session -d -s source -x 100 -y 40 /bin/sh -c '
        stty -echo
        seq 1 500
        echo Before-menu
        while [ ! -f "$HOME/show" ]; do sleep .02; done
        echo "Choice-pending [0, 10 or 42, default 0]"
        IFS= read -r reply
        printf "<%s>\n" "$reply" > "$HOME/answer"
        exec cat'
    socket=$(own source display-message -p '#{socket_path}')
    pin=$(own source display-message -pt '=source:' '#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}')
    own viewer -f /dev/null new-session -d -s view -x 100 -y 40 \
        /usr/bin/env -u TMUX -u TMUX_PANE "$bin" -S "$socket" machine-join "$pin" \
        --interactive --own-window --follow-pane --last
    await shown Before-menu
    own viewer send-keys -t '=view:' -H 1b 5b 35 3b 32 7e
    await shown 'lines back'
    : > "$root/show"
    await asked
    shown 'lines back'
    if shown Choice-pending; then exit 2; fi
    own viewer send-keys -t '=view:' -H "$@"
    await shown Choice-pending
    # The hidden menu must not have received a partial answer or Enter.
    # A fresh, deliberate answer must reach it exactly, without a prefix.
    if [[ -e $root/answer ]]; then
        echo "FAIL history input $* answered the hidden prompt" >&2
        exit 1
    fi
    own viewer send-keys -t '=view:' -H 34 32 0d
    await test -s "$root/answer"
    if [[ $(cat "$root/answer") != '<42>' ]]; then
        echo "FAIL history input $* submitted $(cat "$root/answer")" >&2
        exit 1
    fi
    echo "PASS history input $* required a fresh answer"
)
case_of 31 30 0d 78
case_of 31 0d 78
case_of 79 65 73 0d 78
case_of 31 30 0d
case_of 31 30 0a 78
