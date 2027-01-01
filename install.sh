#!/bin/sh
# KOVAN's one command. It installs the signed, ready program of the release that is named here. With --from-source it builds the pinned
# source instead. It never goes from the one to the other by itself.
install_signed_release() (
    set -eu
    umask 077
    version=0.9.0-alpha.25
    # The digest of that release's own installer, which checks the owner's signature and the program before it installs anything.
    digest_installer=6d51209aaab9e7ef660a9349acc959a0cad369fa0281abe9d8ec0a05444ffa4e
    other_way() {
        echo 'To build KOVAN from its source, which wants build tools and takes some minutes:' >&2
        echo '  curl -fsSL https://raw.githubusercontent.com/umitkacar/kovan-z/main/install.sh | sh -s -- --from-source' >&2
    }
    machine=$(uname -m)
    # A shell under Rosetta calls an Apple Silicon Mac x86_64.
    if [ "$(uname -s)" = Darwin ] && [ "$(/usr/sbin/sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ]; then machine=arm64; fi
    case "$(uname -s)-$machine" in
        Darwin-arm64) ;;
        Linux-x86_64)
            # The ready program is built on Ubuntu 24.04.
            libc=$(getconf GNU_LIBC_VERSION 2>/dev/null || :)
            if ! printf '%s\n' "$libc" | awk '{split($2,n,"."); exit !(n[1]+0>2 || (n[1]==2 && n[2]+0>=39))}'; then
                echo "The ready KOVAN needs glibc 2.39, as in Ubuntu 24.04. Here is: ${libc:-no glibc}. Nothing was installed." >&2
                other_way
                exit 2
            fi ;;
        *)
            echo "There is no ready KOVAN for $(uname -s) on $machine. Nothing was installed." >&2
            other_way
            exit 2 ;;
    esac
    for tool in bash curl tar gzip ssh-keygen; do
        command -v "$tool" >/dev/null || {
            echo "Missing $tool. Nothing was installed. On Ubuntu: sudo apt install bash curl tar gzip openssh-client" >&2
            exit 1
        }
    done
    work=$(mktemp -d "${TMPDIR:-/tmp}/kovan-one.XXXXXXXX")
    printf 'KOVAN %s, the signed release\n' "$version"
    curl --proto '=https' --proto-redir '=https' --retry 2 --connect-timeout 15 --max-time 180 -fsSL \
        "https://github.com/umitkacar/kovan-z/releases/download/v$version/install.sh" -o "$work/install.sh" || {
        echo 'Cannot fetch the installer of the release.' >&2
        echo 'Nothing was installed. Try again later, or take the newest install.sh from the main branch.' >&2
        exit 1
    }
    digest=$(if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi < "$work/install.sh")
    if [ "${digest%% *}" != "$digest_installer" ]; then
        echo 'The installer of the release is not the pinned one. Nothing was installed.' >&2
        exit 1
    fi
    # What it says is shown and kept. A pipe gives the result of its last program alone, so the installer's own goes into a file.
    {
        rc=0
        sh "$work/install.sh" </dev/null || rc=$?
        echo "$rc" > "$work/rc"
    } | tee "$work/said"
    if [ "$(cat "$work/rc")" != 0 ]; then
        echo 'KOVAN was not set up. The reason stands above.' >&2
        exit 1
    fi
    # Another KOVAN in the default place stays as it is, and the new one goes beside it. The installer says where, and that one alone is
    # started here: never a program that was there before.
    kovan=$(sed -n 's/^Installed \(\/.*\/bin\/kovan\)$/\1/p' "$work/said" | tail -n 1)
    case "$([ -z "$kovan" ] || "$kovan" --version </dev/null)" in
        "kovan $version "*) ;;
        *)
            echo "The installer has ended, and KOVAN $version was not found: ${kovan:-its place could not be read}. Look at the lines above." >&2
            exit 1 ;;
    esac
    printf 'Verified installation: %s\n' "$kovan"
    open='Open it now, in a terminal outside tmux, and press N, a capital letter, to choose claude or codex, if you have them:'
    found=$(command -v kovan || :)
    if [ "$found" = "$kovan" ]; then
        printf '%s\n  kovan home\n' "$open"
        exit 0
    fi
    if [ -n "$found" ]; then
        printf 'The word kovan starts another one here, and that one stays as it is: %s\n' "$found"
        echo 'To start the new one by that word, in this terminal, and in your shell file for each new one:'
    else
        echo 'This terminal does not know the word kovan yet. For this one, and in your shell file for each new one:'
    fi
    printf '  export PATH="%s:$PATH"\n' "${kovan%/kovan}"
    # The whole path, so that it works at once, with or without the line above.
    printf '%s\n  "%s" home\n' "$open" "$kovan"
)
install_immutable_source() (
    set -eu
    umask 077
    revision=500799acb8e4a24cd98a390c88dded6187857fa6
    # GitHub puts the source into a folder named after the repository, so a new name of the repository is another
    # archive of the same files. The digests are of the unpacked tar: as KOVAN, and as kovan-z.
    digest_kovan=8ac12afea6ee59911a0beae98c8d18e4e7821ceffa1aae9c945cc2ad928ebdf7
    digest_kovan_z=8d25ebe51d45d29557e82692d8b497f598450e626498efe31399f9b7f38cad09
    case "$(uname -s)" in Linux|Darwin) ;; *) echo "Use Ubuntu or macOS" >&2; exit 2 ;; esac
    prefix=${KOVAN_PREFIX:-"$HOME/.local"}
    case "$prefix" in /|'') echo 'Choose a non-root install prefix' >&2; exit 2 ;; /*) ;; *) echo 'KOVAN_PREFIX must be absolute' >&2; exit 2 ;; esac
    # Preserve managed installations and their operator files. Never execute
    # or replace a pre-existing program to decide which build it is.
    beside=
    if [ -z "${KOVAN_PREFIX:-}" ] && { [ -e "$prefix/bin/kovan" ] || [ -L "$prefix/bin/kovan" ] || [ -e "$prefix/lib/kovan/tmux" ]; }; then
        prefix="$HOME/.local/kovan-$revision"
        beside=yes
    fi
    # A fresh terminal may not have loaded rustup's shell profile.
    cargo_bin=${CARGO_HOME:-"$HOME/.cargo"}/bin
    case "$cargo_bin" in
        /*) if ! command -v cargo >/dev/null || ! command -v rustc >/dev/null; then
                if [ -x "$cargo_bin/cargo" ] && [ -x "$cargo_bin/rustc" ]; then
                    PATH="$cargo_bin:$PATH"; export PATH
                fi
            fi ;;
    esac
    if [ "$(uname -s)" = Darwin ]; then
        PATH="$PATH:/opt/homebrew/bin:/usr/local/bin"; export PATH
    fi
    for tool in cargo rustc bash curl tar make cc pkg-config bison git; do
        if ! command -v "$tool" >/dev/null; then
            printf 'Missing %s. This way builds from source. Nothing was installed.\n' "$tool" >&2
            echo 'Ubuntu: install git build-essential pkg-config bison libevent-dev libncurses-dev curl and Rust 1.89+ with Cargo.' >&2
            echo 'macOS: install Xcode Command Line Tools, then brew install rust pkgconf bison libevent.' >&2
            echo 'https://github.com/umitkacar/kovan-z/blob/main/docs/install.md#install-from-source' >&2
            exit 1
        fi
    done
    if ! rustc --version | awk 'NR==1 {split($2,n,"."); ok=(n[1]+0>1 || (n[1]==1 && n[2]+0>=89))} END {exit !ok}'; then
        echo 'Rust 1.89 or newer is required. Nothing was installed. Update the active toolchain and retry.' >&2
        exit 1
    fi
    if [ -n "$beside" ]; then printf 'Keeping the existing installation. Installing alongside it in %s\n' "$prefix"; fi
    work=$(mktemp -d "${TMPDIR:-/tmp}/kovan-source.XXXXXXXX")
    cd "$work"
    printf 'Building the KOVAN source preview in %s\n' "$work"
    # The last line of a stopped installation says what stands, and what to do. An old copy of this script names a source that may be gone.
    fetch() {
        curl --proto '=https' --proto-redir '=https' --retry 2 --connect-timeout 15 --max-time 180 -fsSL "$1" -o "$2" && return
        echo "Cannot fetch $1" >&2
        echo 'Nothing was installed. Try again later, or take the newest install.sh from the main branch.' >&2
        exit 1
    }
    fetch "https://codeload.github.com/umitkacar/kovan-z/tar.gz/$revision" source.tar.gz
    gzip -dc source.tar.gz > source.tar
    sha256() { if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi; }
    digest=$(sha256 < source.tar)
    case "${digest%% *}" in
        "$digest_kovan") folder=KOVAN-$revision ;;
        "$digest_kovan_z") folder=kovan-z-$revision ;;
        *) echo 'The downloaded source is not the pinned one. Nothing was installed.' >&2; exit 1 ;;
    esac
    echo 'source.tar: OK'
    tar -xf source.tar
    # The tmux in this source carries a change of KOVAN's own. The build replays it on tmux' own archive and compares the two trees, so it needs
    # that archive. The pinned source names its address and its digest.
    base=$folder/vendor/tmux/KOVAN-BASE
    fetch "$(awk '$1 == "archive" {print $2}' "$base")" tmux.tar.gz
    digest=$(sha256 < tmux.tar.gz)
    if [ "${digest%% *}" != "$(awk '$1 == "sha256" {print $2}' "$base")" ]; then
        echo 'The downloaded tmux archive is not the pinned one. Nothing was installed.' >&2
        exit 1
    fi
    echo 'tmux.tar.gz: OK'
    TMUX_ARCHIVE=$work/tmux.tar.gz
    export TMUX_ARCHIVE
    export KOVAN_BUILD_REVISION="$revision"
    bash "$folder/Install.command" "$prefix" </dev/null
    "$prefix/bin/kovan" doctor --smoke </dev/null
    printf 'Verified installation: %s/bin/kovan\n' "$prefix"
)
if [ "$#" -gt 1 ]; then set -- usage; fi
case "${1:-}" in
    '') install_signed_release ;;
    --from-source) install_immutable_source ;;
    *)
        echo 'Usage: install.sh [--from-source]' >&2
        echo 'Without a word: the signed, ready program. KOVAN_PREFIX=/a/folder names another place.' >&2
        (exit 2) ;;
esac
