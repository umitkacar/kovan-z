#!/usr/bin/env bash
# The ways from source, each from beginning to end as a person takes it, before anything of it is public:
#   pinned    install.sh byte for byte as it lies here, with the commit and the sums that it names. This is what people get.
#   command   install.sh with its pin moved to this very commit: what the next pin will bring
#   checkout  Install.command in an unpacked copy of this very commit
# usage: TMUX_ARCHIVE=/path/tmux-3.8a.tar.gz bash tests/from-source.sh [pinned|command|checkout]
# Nobody who installs KOVAN has TMUX_ARCHIVE set, so the installers never see it here. The curl in front answers the addresses that are
# known from files and refuses every other one; what is asked for stands in "asked".
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
way=${1:-pinned}
[[ $way == pinned || $way == command || $way == checkout ]] || fail "no way is called $way"
archive=${TMUX_ARCHIVE:-}
unset TMUX_ARCHIVE TMUX TMUX_PANE KOVAN_PREFIX KOVAN_BUILD_REVISION
if [[ ! -f $archive ]]; then
    echo 'SKIP  set TMUX_ARCHIVE to the archive that vendor/tmux/KOVAN-BASE names'
    exit 0
fi
command -v cargo >/dev/null || fail 'cargo is not in PATH'
export CARGO_HOME=${CARGO_HOME:-"$HOME/.cargo"} RUSTUP_HOME=${RUSTUP_HOME:-"$HOME/.rustup"} CARGO_NET_OFFLINE=true
sum() { if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi | cut -d' ' -f1; }

root=$(mktemp -d "${TMPDIR:-/tmp}/kv-from.XXXXXX")
root=$(cd "$root" && pwd -P)
mkdir "$root/bin" "$root/home" "$root/work" "$root/run"
chmod 700 "$root/run"
: > "$root/asked"
if [[ $way == pinned ]]; then
    revision=$(awk -F= '/^    revision=/ {print $2}' install.sh)
    git cat-file -e "$revision^{commit}" || fail "the commit that install.sh names is not in this clone: $revision"
else
    # The files as they lie here, committed or not.
    commit=$(git stash create)
    commit=${commit:-$(git rev-parse HEAD)}
    revision=$(git rev-parse "$commit^{commit}")
fi
git archive --format=tar --prefix="kovan-z-$revision/" "$revision" > "$root/source.tar"
gzip -nc "$root/source.tar" > "$root/source.tar.gz"
cat "$archive" > "$root/tmux.tar.gz"
address=$(awk '$1 == "archive" {print $2}' vendor/tmux/KOVAN-BASE)

cat > "$root/bin/curl" <<CURL
#!/usr/bin/env bash
out= url=
while [[ \$# -gt 0 ]]; do
    case \$1 in
        -o) out=\$2; shift ;;
        https://*) url=\$1 ;;
    esac
    shift
done
printf '%s\n' "\$url" >> '$root/asked'
# "gone" holds the address that answers 404 in a trial.
if [[ -s '$root/gone' && \$url == "\$(cat '$root/gone')" ]]; then echo 'curl: (56) The requested URL returned error: 404' >&2; exit 56; fi
case \$url in
    'https://codeload.github.com/umitkacar/kovan-z/tar.gz/$revision') from='$root/source.tar.gz' ;;
    '$address') from='$root/tmux.tar.gz' ;;
    *) echo "curl: nobody answers at \$url" >&2; exit 6 ;;
esac
if [[ -n \$out ]]; then cat "\$from" > "\$out"; else cat "\$from"; fi
CURL
chmod 755 "$root/bin/curl"
export PATH="$root/bin:$PATH" HOME="$root/home" TMPDIR="$root/work" TMUX_TMPDIR="$root/run" XDG_RUNTIME_DIR="$root/run" SHELL=/bin/sh
unset XDG_STATE_HOME XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME

if [[ $way == pinned ]]; then
    cat install.sh > "$root/install.sh"
    run=(sh "$root/install.sh" --from-source)
elif [[ $way == command ]]; then
    # Nothing but the pin may differ.
    sed -e "s/^    revision=.*/    revision=$revision/" -e "s/^    digest_kovan_z=.*/    digest_kovan_z=$(sum < "$root/source.tar")/" \
        install.sh > "$root/install.sh"
    [[ $(diff install.sh "$root/install.sh" | grep -c '^>') -eq 2 ]] || fail 'the pin of install.sh is written in another way'
    run=(sh "$root/install.sh" --from-source)
else
    tar -xf "$root/source.tar" -C "$root/work"
    run=(bash "$root/work/kovan-z-$revision/Install.command")
fi
if [[ $way != checkout ]]; then
    # Whoever kept an old copy, or has no line, reads in plain words that nothing was installed.
    for gone in "https://codeload.github.com/umitkacar/kovan-z/tar.gz/$revision" "$address"; do
        printf '%s' "$gone" > "$root/gone"
        ! (cd "$root" && sh "$root/install.sh" --from-source) > "$root/said" 2>&1 < /dev/null || fail "installed although $gone does not answer"
        [[ $(tail -n 1 "$root/said") == *'Nothing was installed.'*'install.sh from the main branch'* ]] ||
            fail "no plain word at the end: $(tail -n 1 "$root/said")"
        [[ ! -e $root/home/.local/bin/kovan ]] || fail 'something was installed'
    done
    : > "$root/gone"
fi
if ! (cd "$root" && "${run[@]}") > "$root/said" 2>&1 < /dev/null; then
    tail -n 12 "$root/said" >&2
    fail "the $way stopped. Asked for: $(tr '\n' ' ' < "$root/asked")"
fi
kovan="$root/home/.local/bin/kovan"
[[ -x $kovan && $("$root/home/.local/lib/kovan/tmux" -V) == 'tmux 3.8a' ]] || fail 'nothing is installed where it was said'
version=$(git show "$revision:Cargo.toml" | awk -F '"' '/^version = "/ && !v {v = $2} END {print v}')
[[ $("$kovan" --version) == "kovan $version"* ]] || fail "installed: $("$kovan" --version)"
"$kovan" doctor --smoke > "$root/smoke" 2>&1 < /dev/null || { tail -n 12 "$root/smoke" >&2; fail 'doctor --smoke'; }
echo "PASS  from source, the $way: installed as $version, and doctor --smoke is content"
