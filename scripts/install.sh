#!/usr/bin/env bash
# Existing files must match exactly or be a verified prefix left by a short copy.
set -euo pipefail
bin=${1:?expected built kovan}
prefix=${2:?expected install prefix}
core="$(dirname "$bin")/../core/tmux"
base=$(cd "$(dirname "$0")/.." && pwd -P)
[[ $prefix == /* && $prefix != / && -x $bin && -x $core ]] || {
    echo "Expected an absolute user prefix and both executables" >&2
    exit 1
}
version=$(awk -F '"' '/^version = "/ {print $2; exit}' "$base/Cargo.toml")
actual=$("$bin" --version)
if [[ $("$core" -V) != 'tmux 3.8a' ]]; then
    echo "Expected the bundled tmux 3.8a core" >&2
    exit 1
fi
# A revision-stamped build appends (SHA) to the package version.
if [[ ! $version =~ ^[0-9][a-zA-Z0-9.+-]*$ || ( $actual != "kovan $version" && $actual != "kovan $version ("*")" ) ]]; then
    echo "Binary and source versions differ. Rebuild before installing." >&2
    exit 1
fi
doc="$prefix/share/doc/kovan/$version"
set -- "$base/LICENSE" "$base/NOTICE" "$base/THIRD_PARTY.md" "$base/vendor/tmux/COPYING" "$base"/licenses/*
cmp "$base/vendor/tmux/COPYING" "$base/licenses/tmux-COPYING"

# Check the complete destination before installing any files.
for path in "$prefix" "$prefix/bin" "$prefix/lib" "$prefix/lib/kovan" \
    "$prefix/share" "$prefix/share/doc" "$prefix/share/doc/kovan" \
    "$doc" "$doc/licenses" "$doc/vendor" "$doc/vendor/tmux"; do
    if [[ -L $path || ( -e $path && ! -d $path ) ]]; then
        echo "Expected an unlinked directory at $path" >&2
        exit 1
    fi
done
partial_size() {
    local have total
    # Only resume an owned, nonempty short copy with a single file name.
    [[ -f $2 && ! -L $2 && -O $2 && -w $2 && ! -x $2 ]] || return 1
    [[ -n $(find "$2" -links 1 -print) ]] || return 1
    have=$(wc -c < "$2") || return 1
    total=$(wc -c < "$1") || return 1
    (( have > 0 && have < total )) || return 1
    head -c "$((have))" "$1" | cmp -s - "$2" || return 1
    printf '%s\n' "$have"
}
complete_file() {
    [[ ! -L $2 && -f $2 && ( $3 != 755 || -x $2 ) ]] && cmp -s "$1" "$2"
}
check_file() {
    [[ -f $1 && ! -L $1 && -r $1 ]] || { echo "Invalid install source $1" >&2; exit 1; }
    if [[ ! -L $2 && ! -e $2 ]]; then return 0; fi
    if complete_file "$1" "$2" "$3"; then return 0; fi
    if partial_size "$1" "$2" >/dev/null; then return 0; fi
    echo "Installation conflict at $2. Choose a fresh PREFIX." >&2
    exit 1
}
check_file "$bin" "$prefix/bin/kovan" 755
check_file "$core" "$prefix/lib/kovan/tmux" 755
# A program takes the tmux with its own number before the plain one, and where the file, its sum or the list of versions names one it
# takes no other. So all of it has to be there and right, or this build would be laid down and not start.
own="$prefix/lib/kovan/tmux-$version" list="$prefix/lib/kovan/versions"
sum_of() { if command -v sha256sum >/dev/null; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi | awk '{print $1}'; }
named() {
    [[ -e $own || -L $own || -e $own.sha256 || -L $own.sha256 ]] && return
    # A list that cannot be read is no no.
    [[ -e $list || -L $list ]] && ! awk -v version="$version" '$1 == version {found = 1} END {exit found}' "$list" 2>/dev/null
}
if named && ! { complete_file "$core" "$own" 755 && [[ $(cat "$own.sha256" 2>/dev/null) == "$(sum_of "$core")" ]]; }; then
    for there in "$own" "$own.sha256" "$list"; do if [[ -e $there || -L $there ]]; then break; fi; done
    echo "Installation conflict at $there. Choose a fresh PREFIX." >&2
    exit 1
fi
check_file "$(dirname "$core")/libevent-COPYING" "$doc/licenses/libevent-COPYING" 644
for file in "$@"; do check_file "$file" "$doc/${file#"$base"/}" 644; done
mkdir -p "$prefix/bin" "$prefix/lib/kovan" "$doc/licenses" "$doc/vendor/tmux"
set -C
copy_file() {
    local have
    if [[ ! -e $2 && ! -L $2 ]]; then
        cat "$1" > "$2"
        chmod "$3" "$2"
    elif complete_file "$1" "$2" "$3"; then
        return 0
    elif have=$(partial_size "$1" "$2"); then
        tail -c "+$((have + 1))" "$1" >> "$2"
        cmp "$1" "$2"
        chmod "$3" "$2"
    else
        echo "Installation conflict at $2. Choose a fresh PREFIX." >&2
        exit 1
    fi
    cmp "$1" "$2"
}
for file in "$@"; do copy_file "$file" "$doc/${file#"$base"/}" 644; done
copy_file "$(dirname "$core")/libevent-COPYING" "$doc/licenses/libevent-COPYING" 644
copy_file "$core" "$prefix/lib/kovan/tmux" 755
"$prefix/lib/kovan/tmux" -V
copy_file "$bin" "$prefix/bin/kovan" 755
"$prefix/bin/kovan" --version
# Installed means that it can be used: the program that was laid is asked itself.
"$prefix/bin/kovan" doctor --json >/dev/null || {
    echo "KOVAN was laid down, and it is not whole: $prefix/bin/kovan doctor" >&2
    exit 1
}
printf 'Licenses and notices in %s\n' "$doc"
printf 'Installed %s/bin/kovan\nAdd %s/bin to PATH if needed.\n' "$prefix" "$prefix"
# A grant belongs to one installation. Whoever installs beside another one reads which files stay behind there.
here=$(cd "$prefix" && pwd -P)
seen=
for other in "$(command -v kovan || true)" "${HOME:-}/.local/bin/kovan"; do
    [[ $other == /*/bin/kovan && -x $other ]] || continue
    other=$(cd "${other%/bin/kovan}" && pwd -P) || continue
    [[ $other != "$here" && $other != "$seen" ]] || continue
    seen=$other stay=
    for file in operator.toml machine-operator.toml activity.toml; do
        if [[ -e $other/lib/kovan/$file && ! -e $prefix/lib/kovan/$file ]]; then stay+=" $file"; fi
    done
    [[ -z $stay ]] || printf 'Not taken along from %s/lib/kovan:%s\nThe new program does not read them there. Copy what it needs to %s/lib/kovan with cp -p.\n' \
        "$other" "$stay" "$prefix"
done
