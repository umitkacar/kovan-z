#!/usr/bin/env bash
# The one command, without a network and without a build: which way it takes, and that it installs nothing when something is not right.
# The curl in front answers the release's installer from a file and refuses every other address; what is asked for stands in "asked".
# A small program that knows its version stands in for KOVAN. The true release is tried from its public address, by hand.
set -euo pipefail
fail() { printf 'FAIL %s:%s %s\n' "${0##*/}" "${BASH_LINENO[0]}" "$*" >&2; exit 1; }
unset KOVAN_PREFIX KOVAN_ARCHIVE_DIR TMUX TMUX_PANE
sum() { if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi | cut -d' ' -f1; }

root=$(mktemp -d "${TMPDIR:-/tmp}/kv-one.XXXXXX")
root=$(cd "$root" && pwd -P)
mkdir "$root/bin" "$root/work"
version=$(awk -F= '/^    version=/ {print $2}' install.sh)
[[ -n $version ]] || fail 'install.sh names no release'
address=https://github.com/umitkacar/kovan-z/releases/download/v$version/install.sh

# Stands in for the release's installer: another KOVAN in the default place stays, as with the true one.
cat > "$root/release.sh" <<RELEASE
#!/bin/sh
set -eu
prefix=\${KOVAN_PREFIX:-"\$HOME/.local"}
if [ -z "\${KOVAN_PREFIX:-}" ] && [ -e "\$prefix/bin/kovan" ] && ! grep -Fq 'kovan $version (stand-in)' "\$prefix/bin/kovan"; then
    prefix="\$HOME/.local/kovan-$version"
fi
mkdir -p "\$prefix/bin"
printf '#!/bin/sh\necho "kovan $version (stand-in)"\n' > "\$prefix/bin/kovan"
chmod 755 "\$prefix/bin/kovan"
if [ -e '$root/stops' ]; then echo 'Installation conflict' >&2; exit 1; fi
if [ ! -e '$root/silent' ]; then echo "Installed \$prefix/bin/kovan"; fi
RELEASE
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
if [[ \$url != '$address' || -e '$root/gone' ]]; then echo 'curl: (56) The requested URL returned error: 404' >&2; exit 56; fi
if [[ -e '$root/cut' ]]; then head -c 40 '$root/release.sh' > "\$out"; echo 'curl: (18) transfer closed' >&2; exit 18; fi
cat '$root/release.sh' > "\$out"
CURL
# The computer that a trial speaks of.
cat > "$root/bin/uname" <<'UNAME'
#!/bin/sh
case "${1:-}" in -m) echo "${TRY_MACHINE:-x86_64}" ;; *) echo "${TRY_SYSTEM:-Linux}" ;; esac
UNAME
cat > "$root/bin/getconf" <<'GETCONF'
#!/bin/sh
[ "${TRY_LIBC:-glibc 2.39}" != none ] && echo "${TRY_LIBC:-glibc 2.39}"
GETCONF
chmod 755 "$root/bin/"*
pinned=$(awk -F= '/^    digest_installer=/ {print $2}' install.sh)
[[ ${#pinned} == 64 ]] || fail 'install.sh does not pin the installer of the release'
sed "s/^    digest_installer=.*/    digest_installer=$(sum < "$root/release.sh")/" install.sh > "$root/install.sh"
[[ $(diff install.sh "$root/install.sh" | grep -c '^>') -eq 1 ]] || fail 'the pin is written in another way'

# A computer with these few tools and no ssh-keygen.
mkdir "$root/few"
for tool in awk bash cat curl getconf gzip tar uname; do
    from=$(PATH="$root/bin:/usr/bin:/bin" command -v "$tool")
    printf '#!/bin/sh\nexec "%s" "$@"\n' "$from" > "$root/few/$tool"
done
chmod 755 "$root/few/"*

# try NAME [WORD]: the script comes on standard input, as by a pipe, into a home of its own.
try() {
    home="$root/home-$1"
    mkdir -p "$home"
    : > "$root/asked"
    shift
    rc=0
    env HOME="$home" TMPDIR="$root/work" PATH="${TRY_PATH:-$root/bin:/usr/bin:/bin}" /bin/sh -s -- "$@" < "${TRY_SCRIPT:-$root/install.sh}" > "$root/said" 2>&1 || rc=$?
}
installs() {
    [[ $rc == 0 && -x $1 ]] && grep -Fqx "Verified installation: $1" "$root/said" &&
        grep -Fqx "  export PATH=\"${1%/kovan}:\$PATH\"" "$root/said" &&
        [[ $(tail -n 1 "$root/said") == "  \"$1\" home" ]] || { cat "$root/said" >&2; fail "$2"; }
}
nothing() {
    [[ $rc != 0 && ! -e $home/.local ]] || { cat "$root/said" >&2; fail "something was installed: $1"; }
    grep -Fq 'Nothing was installed' "$root/said" || { cat "$root/said" >&2; fail "no plain word: $1"; }
}
no_source() { ! grep -Fq codeload "$root/asked" || fail "it went over to the source by itself: $1"; }

try plain
installs "$home/.local/bin/kovan" 'the plain command'
[[ $(cat "$root/asked") == "$address" ]] || fail "asked for: $(cat "$root/asked")"
grep -Fq 'does not know the word kovan yet' "$root/said" || fail 'it does not say that the word is not known'
printf '#!/bin/sh\necho "kovan 0.0.1 (older)"\n' > "$root/bin/kovan"
chmod 755 "$root/bin/kovan"
try other-word
installs "$home/.local/bin/kovan" 'while the word starts another one'
grep -Fq "starts another one here, and that one stays as it is: $root/bin/kovan" "$root/said" || fail 'it does not name what the word starts'
mv "$root/bin/kovan" "$root/other-kovan"
echo 'PASS  the one command takes the signed release, names the program, and says what the word kovan starts'

mkdir -p "$root/home-beside/.local/bin"
# The older one can be started, and writes it down when somebody does.
printf '#!/bin/sh\necho started >> "%s"\necho "kovan 0.0.1 (older)"\n' "$root/older-started" > "$root/home-beside/.local/bin/kovan"
chmod 755 "$root/home-beside/.local/bin/kovan"
cat "$root/home-beside/.local/bin/kovan" > "$root/older"
try beside
installs "$home/.local/kovan-$version/bin/kovan" 'beside another KOVAN'
cmp "$root/older" "$home/.local/bin/kovan" || fail 'the older KOVAN was changed'
[[ ! -e $root/older-started ]] || fail 'the older KOVAN was started'
try "with  two spaces, a person's and ğüşıöç"
installs "$home/.local/bin/kovan" 'a home with spaces, an apostrophe and Turkish letters in its path'
# Both printed lines are typed as they stand, by a person who has just read them.
[[ $(PATH=/usr/bin:/bin /bin/sh -c "$(tail -n 1 "$root/said")") == "kovan $version (stand-in)" ]] || fail 'the line that opens it does not work'
[[ $(PATH=/usr/bin:/bin /bin/sh -c "$(grep '^  export PATH=' "$root/said")
kovan") == "kovan $version (stand-in)" ]] || fail 'the PATH line does not work'
# A terminal that knows the word already gets the short line and no other.
TRY_PATH="$root/home-plain/.local/bin:$root/bin:/usr/bin:/bin" try plain
[[ $rc == 0 && $(tail -n 1 "$root/said") == '  kovan home' ]] && ! grep -Fq 'export PATH' "$root/said" || { cat "$root/said" >&2; fail 'the word is known already'; }
export KOVAN_PREFIX="$root/of my own"
try named
installs "$KOVAN_PREFIX/bin/kovan" 'a folder with a name'
[[ ! -e $home/.local ]] || fail 'something lies in the default place too'
unset KOVAN_PREFIX
echo 'PASS  another KOVAN stays as it is and is not started; a home with a space and a folder with a name are heard'

# When the release's installer stops, or does not say where the program is, nobody reads "Verified installation".
for how in stops silent; do
    : > "$root/$how"
    try "$how"
    mv "$root/$how" "$root/was-$how"
    [[ $rc != 0 ]] && ! grep -Fq 'Verified installation' "$root/said" || { cat "$root/said" >&2; fail "content although the installer $how"; }
done
echo 'PASS  an installer that stops or names no place is not called a verified installation'

TRY_MACHINE=aarch64 try arm
nothing 'Linux on ARM'
grep -Fq -- '--from-source' "$root/said" || fail 'it does not name the other way'
[[ ! -s $root/asked ]] || fail 'it asked for a file that cannot exist'
TRY_LIBC='glibc 2.35' try older-libc
nothing 'an older glibc'
grep -Fq 'glibc 2.35' "$root/said" || fail 'it does not say what is here'
TRY_LIBC=none try other-libc
nothing 'no glibc'
TRY_PATH="$root/few" try no-ssh-keygen
nothing 'no ssh-keygen'
grep -Fq 'Missing ssh-keygen' "$root/said" || fail 'it does not name the missing tool'
[[ ! -s $root/asked ]] || fail 'it asked for a file before it looked at the tools'
# The script itself is cut off in the middle of its way: nothing of it runs.
head -c 2500 "$root/install.sh" > "$root/half.sh"
TRY_SCRIPT="$root/half.sh" try half
[[ ! -s $root/asked && ! -e $home/.local ]] || fail 'half of the script did something'
: > "$root/cut"
try cut
nothing 'a download that is cut off'
no_source 'a download that is cut off'
mv "$root/cut" "$root/was-cut"
: > "$root/gone"
try gone
nothing 'the release does not answer'
no_source 'the release does not answer'
mv "$root/gone" "$root/was-gone"
echo '# one line more' >> "$root/release.sh"
try changed
nothing 'another installer than the pinned one'
no_source 'another installer than the pinned one'
echo 'PASS  no package, an older system, a missing tool, a cut line, no answer and another file: nothing is installed'

try source --from-source
grep -Eq 'Missing |Rust 1\.89|codeload' "$root/said" "$root/asked" || { cat "$root/said" >&2; fail '--from-source does not take the source'; }
! grep -Fq "$address" "$root/asked" || fail '--from-source asked for the ready program'
# With an older KOVAN there and a build tool missing it does not say that it is installing.
mkdir -p "$root/home-source-beside/.local/bin"
cat "$root/older" > "$root/home-source-beside/.local/bin/kovan"
TRY_PATH="$root/few" try source-beside --from-source
[[ $rc != 0 ]] && grep -Fq 'Nothing was installed' "$root/said" && ! grep -Fq 'Installing alongside' "$root/said" || {
    cat "$root/said" >&2
    fail 'it says that it installs, and a tool is missing'
}
try unknown --form-source
[[ $rc == 2 && ! -s $root/asked && ! -e $home/.local ]] || fail 'a mistyped word was not refused'
grep -Fq 'Usage:' "$root/said" || fail 'a mistyped word gets no help'
echo 'PASS  the source only by its own word, and a mistyped word installs nothing'
