#!/usr/bin/env bash
# Sourced by tests that ask tmux themselves, behind the line that sets $root and TMUX_TMPDIR="$root".
# Where the folder of TMUX_TMPDIR has gone, tmux takes /tmp and says nothing. "tmux -L kovan" is the server of the person there, with
# their work in it, and a test that ends "its" server would end that one. So a test names its server by the whole path.
#
# own NAME ARGS...: tmux on the server NAME of this test, or a failure.
own() {
    local name=$1 dir
    shift
    dir=$(cd "$root" 2>/dev/null && pwd -P) || return 1
    dir="$dir/tmux-$(id -u)"
    mkdir -p -m 0700 "$dir" || return 1
    "${KV_CORE:-tmux}" -S "$dir/$name" "$@"
}
