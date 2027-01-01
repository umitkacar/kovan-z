#!/usr/bin/env python3
"""kovan update and kovan update --back, without a network: a folder in the place of the releases, a key made here, a home of its own.

The programs of the later versions are copies of the one that is tested, with another number of the same length in them. KOVAN_NEXT_BIN and
KOVAN_LATER_BIN name true builds of two later versions in their place, and the same rows are played with those. What is looked at: that each stop before the yes and each wrong file leaves everything as it was, that a stop at any step leaves a whole pair behind,
that at no moment there is no program at bin/kovan, and that what runs goes on.
"""
import fcntl
import hashlib
import io
import json
import os
import pty
import re
import select
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from pathlib import Path

BIN = Path(os.environ.get("KOVAN_BIN", "target/debug/kovan")).absolute()
CORE = BIN.parent.parent / "core"
base = os.environ.get("TMPDIR", "/tmp")
# Called by itself: the parts are played side by side, each by a process of its own that gets the folder with the releases.
# only=NAME,NAME plays some parts alone.
ONLY = sys.argv[1][5:].split(",") if sys.argv[1:] and sys.argv[1].startswith("only=") else []
PART = sys.argv[1] if len(sys.argv) > 1 and not ONLY else ""
SHARED = Path(sys.argv[2]) if PART else Path(tempfile.mkdtemp(prefix="kv-upd.", dir=base if len(base) <= 40 else "/tmp")).resolve()
ROOT = SHARED / PART
for name in ("home", "run", "tmp", "keys"):
    (ROOT / name).mkdir(mode=0o700, parents=True)
ENV = {
    "HOME": str(ROOT / "home"), "PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "SHELL": "/bin/sh", "TERM": "xterm-256color",
    "TMPDIR": str(ROOT / "tmp"), "TMUX_TMPDIR": str(ROOT / "run"), "XDG_RUNTIME_DIR": str(ROOT / "run"), "XDG_STATE_HOME": str(ROOT / "run"),
    "KOVAN_LANGUAGE": "en", "KOVAN_TEST_HOME": str(ROOT / "home"), "KOVAN_TEST_SIGNERS": str(SHARED / "keys/signers"),
}
SAID = [""]


def fail(words):
    print(f"FAIL  {words}\n{SAID[-1]}", file=sys.stderr)
    sys.exit(1)


def need(condition, words):
    if not condition:
        fail(words)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def out(*command, **more):
    return subprocess.run([str(part) for part in command], env=ENV, capture_output=True, text=True, timeout=60, **more)


# A release build knows none of the words for tests, so it can play one part alone: that it knows none.
RELEASE = not json.loads(out(BIN, "settings", "--json").stdout)["path"].startswith(str(ROOT))
NOW = out(BIN, "--version").stdout.split()[1]
TARGET = {"linux": "Linux-x86_64", "darwin": "Darwin-arm64"}[sys.platform]
BUILT = {out(os.environ[name], "--version").stdout.split()[1]: Path(os.environ[name]) for name in ("KOVAN_NEXT_BIN", "KOVAN_LATER_BIN") if name in os.environ}
NEXT, LATER = BUILT if BUILT else (NOW[:-2] + "97", NOW[:-2] + "98")
need(len(NOW) == len(NEXT) == len(LATER) and NOW < NEXT < LATER, f"no later numbers of the same length: {NOW} {NEXT} {LATER}")


def small(program):
    """A development build is three quarters words for a debugger. On a Mac it would want a new signature, so it stays as it is there."""
    if sys.platform != "linux" or not shutil.which("strip"):
        return program.read_bytes()
    file = ROOT / f"small-{program.stat().st_ino}"
    if not file.exists():
        subprocess.run(["strip", "-S", "-o", str(file), str(program)], check=True)
    return file.read_bytes()


# ---- made-up releases

def program(version):
    if version in BUILT:
        return small(BUILT[version])
    data = small(BIN)
    need(data.count(NOW.encode()) > 0, "the number does not stand in the program")
    file = ROOT / f"kovan-{version}"
    file.write_bytes(data.replace(NOW.encode(), version.encode()))
    file.chmod(0o755)
    if sys.platform == "darwin":
        subprocess.run(["codesign", "-s", "-", "-f", str(file)], check=True, capture_output=True)
    return file.read_bytes()


if not PART:
    for key in ("owner", "other"):
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "made up", "-f", str(SHARED / "keys" / key)], check=True)
    kind, body = (SHARED / "keys/owner.pub").read_text().split()[:2]
    (SHARED / "keys/signers").write_text(f'kovan-release namespaces="kovan-release" {kind} {body}\n')


def sign(folder, key="owner"):
    done = subprocess.run(["ssh-keygen", "-Y", "sign", "-f", str(SHARED / "keys" / key), "-n", "kovan-release"],
                          input=(folder / "SHA256SUMS").read_bytes(), capture_output=True, check=True)
    (folder / "SHA256SUMS.sig").write_bytes(done.stdout)


def release(name, version, core=None):
    folder = ROOT / name
    folder.mkdir()
    papers = {n: Path(n).read_bytes() for n in ("LICENSE", "NOTICE", "THIRD_PARTY.md", "vendor/tmux/COPYING")}
    papers |= {f"licenses/{p.name}": p.read_bytes() for p in Path("licenses").iterdir()}
    files = {**papers, "core/libevent-COPYING": (CORE / "libevent-COPYING").read_bytes(),
             "release/kovan": program(version), "core/tmux": core or (CORE / "tmux").read_bytes()}
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w:gz", compresslevel=1) as tar:
        for path, content in files.items():
            entry = tarfile.TarInfo(f"kovan-{version}-{TARGET}/{path}")
            entry.size, entry.mode = len(content), 0o755 if path in ("release/kovan", "core/tmux") else 0o644
            tar.addfile(entry, io.BytesIO(content))
    archive = f"kovan-{version}-{TARGET}.tar.gz"
    (folder / archive).write_bytes(data.getvalue())
    (folder / "SHA256SUMS").write_text(f"{digest(data.getvalue())}  {archive}\n")
    (folder / "install.sh").write_text(f"#!/bin/sh\n    version={version}\n")
    sign(folder)
    return folder


def copy(source, name):
    folder = ROOT / name
    folder.mkdir()
    for file in source.iterdir():
        (folder / file.name).write_bytes(file.read_bytes())
    return folder


# ---- an installation, and the command in a terminal

class Place:
    def __init__(self, name):
        self.prefix = ROOT / name
        self.bin, self.lib = self.prefix / "bin/kovan", self.prefix / "lib/kovan"
        self.bin.parent.mkdir(parents=True)
        self.lib.mkdir(parents=True)
        for data, to in ((small(BIN), self.bin), ((CORE / "tmux").read_bytes(), self.lib / "tmux")):
            to.write_bytes(data)
            to.chmod(0o755)

    def tree(self):
        """Every file with its bytes and its own identity: a file that was made anew is another one."""
        return {str(p.relative_to(self.prefix)): (p.stat().st_ino, p.stat().st_mode, digest(p.read_bytes()))
                for p in sorted(self.prefix.rglob("*")) if p.is_file()}

    def version(self):
        return out(self.bin, "--version").stdout.split()[1]

    def whole(self, version, words):
        done = out(self.bin, "doctor", "--json")
        need(done.returncode == 0 and json.loads(done.stdout)["ready"], f"{words}: not whole, {done.stdout[:300]}")
        need(json.loads(done.stdout)["version"] == version, f"{words}: {self.version()} and not {version}")

    def update(self, folder, answer="y", args=(), meanwhile=None, first=None, **env):
        """In a terminal of its own. `meanwhile` is done between the question and the answer. `first` stands at the front of PATH."""
        said = ""
        surroundings = {**ENV, **env, "PATH": f"{first or self.bin.parent}:{env.get('PATH', ENV['PATH'])}"}
        if folder:
            surroundings["KOVAN_ARCHIVE_DIR"] = str(folder)
        pid, terminal = pty.fork()
        if pid == 0:
            os.chdir(ROOT / "home")
            os.execve(self.bin, [str(self.bin), "update", *args], surroundings)
        asked, end = False, time.monotonic() + 90
        while time.monotonic() < end:
            if not select.select([terminal], [], [], 1)[0]:
                continue
            try:
                data = os.read(terminal, 65536)
            except OSError:
                break
            if not data:
                break
            said += data.decode(errors="replace")
            if "y/n:" in said and not asked:
                asked = True
                if meanwhile:
                    meanwhile()
                os.write(terminal, f"{answer}\n".encode())
        _, status = os.waitpid(pid, 0)
        os.close(terminal)
        SAID.append(said)
        return os.waitstatus_to_exitcode(status)


class Eyes:
    """Looks without pause whether a program that can be started stands at this place."""

    def __init__(self, file):
        self.file, self.looks, self.gone, self.on = file, 0, 0, True
        self.thread = threading.Thread(target=self.look)

    def look(self):
        while self.on:
            self.looks += 1
            self.gone += not os.access(self.file, os.X_OK)

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *_):
        self.on = False
        self.thread.join()
        need(self.looks > 1000, f"only {self.looks} looks")
        need(self.gone == 0, f"no program at its place in {self.gone} of {self.looks} looks")


def changed(before, after):
    return sorted(k for k in before.keys() | after.keys() if before.get(k) != after.get(k))


def untouched(place, before, words):
    after = place.tree()
    need(after == before, f"{words}: changed {changed(before, after)}")


def until(find, words, seconds=15):
    end = time.monotonic() + seconds
    while not find():
        need(time.monotonic() < end, f"never: {words}")
        time.sleep(.05)


def printed(command):
    """The command with this end, as the last answer shows it, to be copied."""
    found = re.search(rf": ((?:kovan|/\S+|'.+') {command})\r?$", SAID[-1], re.M)
    need(found, f"no command with {command!r} is shown")
    return found[1]


def typed(command, first):
    """A person types it into a shell whose PATH begins with this folder."""
    env = {**ENV, "PATH": f"{first}:{ENV['PATH']}"}
    return subprocess.run(["/bin/sh", "-c", command], env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60)


OFFLINE = {"PATH": "/nowhere", "KOVAN_ARCHIVE_DIR": "/nowhere"}


def asks(one, two):
    """no terminal, an equal and an older number, a no, another update, no way back yet: nothing is changed"""
    place = Place("a place")
    before = place.tree()
    done = out(place.bin, "update")
    need(done.returncode == 1 and "needs a terminal" in done.stderr, f"without a terminal: {done.stderr}")
    untouched(place, before, "without a terminal")
    for name, version in (("same", NOW), ("older", NOW[:-2] + "01")):
        folder = copy(one, name)
        (folder / "install.sh").write_text(f"version='{version}'\n")
        need(place.update(folder) == 0 and f"no newer version of KOVAN. You have {NOW}." in SAID[-1], f"an {name} number")
        untouched(place, before, f"an {name} number")
    for answer in ("n", "", "yesterday"):
        need(place.update(one, answer=answer) == 0 and "This command has not changed the program." in SAID[-1], f"the answer {answer!r}")
        untouched(place, before, f"the answer {answer!r}")
    folder = os.open(place.lib, os.O_RDONLY)
    fcntl.flock(folder, fcntl.LOCK_EX)
    need(place.update(one) == 1 and "Another update" in SAID[-1], "beside another one")
    os.close(folder)
    untouched(place, before, "beside another one")
    need(place.update(None, args=["--back"]) == 1 and "No whole version of before" in SAID[-1], "back without a before")
    untouched(place, before, "back without a before")


def wrong(one, two):
    """eleven wrong releases, each by its name, and nothing is changed"""
    place = Place("a place")
    before = place.tree()
    archive = f"kovan-{NEXT}-{TARGET}.tar.gz"

    def try_one(name, words, change, source=one):
        folder = copy(source, f"wrong-{name}")
        change(folder)
        need(place.update(folder) == 1, f"{name}: went on")
        need(words in SAID[-1] and "This command has not changed the program." in SAID[-1], f"{name}: {words!r} is not said")
        need("y/n:" not in SAID[-1], f"{name}: a question all the same")
        untouched(place, before, name)

    def text(file, edit):
        file.write_text(edit(file.read_text()))

    def another_list(folder):
        text(folder / "SHA256SUMS", lambda t: t.replace(NEXT, LATER))
        sign(folder)

    def another_sum(folder):
        text(folder / "SHA256SUMS", lambda t: "0" * 64 + t[64:])
        sign(folder)

    try_one("no answer", "Cannot fetch", lambda f: (f / "install.sh").rename(f / "away"))
    try_one("no number", "No version number", lambda f: (f / "install.sh").write_text("version=$(date)\n"))
    try_one("no list", "Cannot fetch", lambda f: (f / "SHA256SUMS").rename(f / "away"))
    try_one("no signature", "Cannot fetch", lambda f: (f / "SHA256SUMS.sig").rename(f / "away"))
    try_one("another key", "signature of the release is wrong", lambda f: sign(f, "other"))
    try_one("a list that was changed", "signature of the release is wrong", lambda f: text(f / "SHA256SUMS", lambda t: t + "\n"))
    try_one("the list of another version", "does not name this package", another_list)
    try_one("another sum in the list", "not the signed one", another_sum)
    try_one("no archive", "Cannot fetch", lambda f: (f / archive).rename(f / "away"))
    try_one("half an archive", "not the signed one", lambda f: (f / archive).write_bytes((f / archive).read_bytes()[:-5000]))
    try_one("a tmux that does not start", "did not pass its check on this computer: tmux could not start", lambda f: None, release("lame", NEXT, core=b"#!/bin/sh\nexit 1\n"))


def grants(one, two):
    """the grants are named before the question, looked at again behind it, and stay as they are"""
    words = {
        "machine-operator.toml": 'socket = "/tmp/a server"\nkeyboard = true\nsessions = ["garden", "study"]\n',
        "operator.toml": 'socket = "/tmp/a server"\nkeyboard = false\n',
        "activity.toml": 'socket = "/tmp/a server"\nfile = "/tmp/activity.json"\n',
    }
    place = Place("granted")
    for name, text in words.items():
        (place.lib / name).write_text(text)
        (place.lib / name).chmod(0o600)
    quiet = place.tree()
    for name, text in words.items():
        file = place.lib / name

        def change():
            file.write_text(text + "# another word\n")

        need(place.update(one, meanwhile=change) == 1 and "Meanwhile a file of this installation has changed" in SAID[-1], f"{name} changed behind the words")
        need(place.version() == NOW, f"{name} changed, and the program too")
        file.write_text(text)
    (place.lib / "operator.toml").write_text("not a grant\n")
    need(place.update(one, answer="n") == 0 and "operator.toml cannot be read or is not valid" in SAID[-1], "a grant that is none")
    (place.lib / "operator.toml").write_text(words["operator.toml"])
    need(place.update(one) == 0, "with grants")
    asked = SAID[-1].index("y/n:")
    for line in ("machine-operator.toml allows an operator desk, also on another computer, to type into the sessions garden, study on the server /tmp/a server.",
                 "operator.toml allows no typing from a desk on the server /tmp/a server.", "activity.toml grants nothing, it limits"):
        need(line in SAID[-1][:asked], f"not said before the question: {line}")
    place.whole(NEXT, "with grants")
    need(place.update(None, args=["--back"]) == 0 and "machine-operator.toml, operator.toml, activity.toml" in SAID[-1], "back, and the grants by name")
    after = place.tree()
    need(all(after[f"lib/kovan/{name}"] == quiet[f"lib/kovan/{name}"] for name in words), "a grant file is another one")


def goes_on(one, two):
    """two changes and the ways back: the server, the shell and the sidebar go on, and a program always stands at its place"""
    place = Place("a place")
    before = place.tree()
    tmux, server = place.lib / "tmux", ROOT / f"run/tmux-{os.getuid()}/kovan"

    def panes():
        rows = out(tmux, "-S", server, "list-panes", "-t", "=work:", "-F", "#{?@kovan-sidebar,side,work} #{pane_pid}").stdout.split("\n")
        return dict(row.split() for row in rows if row)

    try:
        need(out(place.bin, "start", "--detach", "work").returncode == 0, "no session")
        until(lambda: "side" in panes(), "a sidebar")
        first, inode = panes(), place.bin.stat().st_ino
        with Eyes(place.bin):
            need(place.update(one) == 0, "the first change")
        need(f"KOVAN {NOW} → {NEXT}" in SAID[-1] and f"The word kovan starts version {NEXT}" in SAID[-1], "the words of the first change")
        place.whole(NEXT, "behind the first change")
        need((place.lib / NOW / "kovan").stat().st_ino == inode, "the program of before is another file")
        need(panes() == first, "somebody was ended")
        after = place.tree()
        need(after["lib/kovan/tmux"] == before["lib/kovan/tmux"], "the tmux of before is another file")
        need(f"share/doc/kovan/{NEXT}/licenses/libevent-COPYING" in after, "the papers do not lie there")
        need((place.lib / "versions").read_text().split()[0] == NEXT, "the list of versions does not name it")
        need(printed("open --all") == "kovan open --all" and printed("update --back") == "kovan update --back", "the short commands")
        refreshed = typed(printed("open --all"), place.bin.parent)
        need(refreshed.stdout.startswith("Replaced 1, "), f"the sidebar of before is not known: {refreshed.stdout}{refreshed.stderr}")
        until(lambda: panes().get("side") not in (None, first["side"]), "a new sidebar")
        need(panes()["work"] == first["work"], "the shell is another one")

        need(place.update(one) == 0 and f"no newer version of KOVAN. You have {NEXT}." in SAID[-1], "the same once more")
        untouched(place, after, "the same once more")
        with Eyes(place.bin):
            need(place.update(two) == 0, "the second change")
        place.whole(LATER, "behind the second change")
        with Eyes(place.bin):
            need(place.update(None, args=["--back"], **OFFLINE) == 0, "the way back")
        place.whole(NEXT, "back")
        after = place.tree()
        need(place.update(None, args=["--back"], **OFFLINE) == 0 and f"KOVAN {NEXT} is back already." in SAID[-1], "back twice")
        untouched(place, after, "back twice")
        need(place.update(two) == 0, "on again behind a way back")
        place.whole(LATER, "on again")
        need(place.update(None, args=["--back"]) == 0, "and back again")
        place.whole(NEXT, "and back again")
        need(panes()["work"] == first["work"], "the shell is another one behind all of it")
    finally:
        out(tmux, "-S", server, "kill-session", "-t", "=work")


def another_first(one, two):
    """another installation comes first, or none is on PATH: what is printed reaches the one that was changed"""
    other = Place("another's")
    quiet = other.tree()
    for case, first, step in (("another first", other.bin.parent, ""), ("none on PATH", ROOT / "home", ""), ("another first, copied", other.bin.parent, "copies")):
        place = Place(f"it's {case}")
        need(place.update(one, first=first, KOVAN_TEST_STEP=step) == 0, case)
        need(f"KOVAN {NEXT} stands at its place now: {place.bin}" in SAID[-1], f"{case}: the new version is not named with its place")
        need((f"The word kovan starts another one here: {other.bin}" in SAID[-1]) == (first == other.bin.parent), f"{case}: the word kovan")
        need(typed(printed("open --all").replace("open --all", "--version"), first).stdout.split()[1] == NEXT, f"{case}: open --all is another program")
        back = typed(printed("update --back"), first)
        need(back.returncode == 0, f"{case}: the printed way back, {back.stdout}{back.stderr}")
        place.whole(NOW, f"{case}: back")
        SAID.append(back.stdout)
        need(f"KOVAN {NOW} stands at its place now: {place.bin}" in back.stdout, f"{case}: the version behind the way back")
        need(typed(printed("open --all").replace("open --all", "--version"), first).stdout.split()[1] == NOW, f"{case}: open --all behind the way back")
        untouched(other, quiet, f"{case}: the other installation")
    place = Place("not whole")
    os.replace(place.lib / "tmux", place.lib / "tmux-away")
    need(place.update(one, first=other.bin.parent) == 1, "an installation without its tmux")
    said = typed(printed("doctor"), other.bin.parent)
    need(said.returncode == 1 and "Bundled tmux is missing" in said.stdout, f"doctor is asked of another one: {said.stdout[:200]}")


STEPS = ("papers", "tmux", "sum", "versions", "program", "remembered", "changed", "aside")


def stops(one, two, name):
    place = Place("stopped")
    with Eyes(place.bin):
        need(place.update(one, KOVAN_TEST_STEP=name) == 9, f"{name}: no stop")
    place.whole(NEXT if name in ("changed", "aside") else NOW, f"stopped at {name}")
    need(place.update(one) == 0, f"{name}: the same command again")
    place.whole(NEXT, f"again behind {name}")
    need(place.update(None, args=["--back"]) == 0, f"{name}: the way back")
    place.whole(NOW, f"back behind {name}")
    need(digest(place.bin.read_bytes()) == digest(small(BIN)), f"{name}: back is another program")


def gives_way(one, two):
    """a version that is not good at its place gives way to the one of before, and where even that fails, a person reads what to do"""
    # The program stands still behind its change until the spoiler has done its work, however busy the computer is.
    signs = [ROOT / f"spoiled-{n}" for n in range(3)]

    def spoil(place, sign, close, version=NEXT, core=f"tmux-{NEXT}"):
        until(lambda: place.version() == version, "the change", 60)
        fresh = place.lib / "fresh"
        fresh.write_bytes(b"#!/bin/sh\nexit 1\n")
        fresh.chmod(0o755)
        os.replace(fresh, place.lib / core)
        if close:
            place.bin.parent.chmod(0o555)
        sign.touch()

    place = Place("stuck")
    spoiler = threading.Thread(target=spoil, args=(place, signs[0], True))
    rc = place.update(one, meanwhile=spoiler.start, KOVAN_TEST_STEP=f"aside+{signs[0]}")
    spoiler.join()
    need(rc == 1 and "still stands there, because the change back failed" in SAID[-1] and "Permission denied" in SAID[-1], "the change back that fails")
    need(f"The program of before lies here: {place.lib / NOW / 'kovan'}" in SAID[-1] and "has not changed" not in SAID[-1], "where the good one lies")
    need(place.version() == NEXT, "the refused one is not there")
    need(printed("update --back") == "kovan update --back", "what to type")
    place.bin.parent.chmod(0o755)
    need(place.update(None, args=["--back"], **OFFLINE) == 0, "the way back when the reason is gone")
    place.whole(NOW, "behind a change back that failed")

    # The same on the way back: that command would answer "is back already", so it is not named.
    place = Place("stuck on the way back")
    need(place.update(one) == 0, "a change")
    spoiler = threading.Thread(target=spoil, args=(place, signs[1], True, NOW, "tmux"))
    spoiler.start()
    rc = place.update(None, args=["--back"], KOVAN_TEST_STEP=f"aside+{signs[1]}")
    spoiler.join()
    place.bin.parent.chmod(0o755)
    need(rc == 1 and "still stands there, because the change back failed" in SAID[-1], "the way back that fails twice")
    need(f"The program of before lies here: {place.lib / NEXT / 'kovan'}" in SAID[-1], "where the good one lies on the way back")
    need("update --back" not in SAID[-1], "a command that leads nowhere")

    place = Place("bad")
    spoiler = threading.Thread(target=spoil, args=(place, signs[2], False))
    with Eyes(place.bin):
        rc = place.update(one, meanwhile=spoiler.start, KOVAN_TEST_STEP=f"aside+{signs[2]}")
        spoiler.join()
    need(rc == 1 and "stands there again" in SAID[-1] and "has not changed" not in SAID[-1], "a bad one stays")
    place.whole(NOW, "behind a bad one")
    need(place.update(None, args=["--back"]) == 1 and "No whole version" in SAID[-1], "back behind a bad one")


def copies(one, two):
    """a disk on which two files cannot change places"""
    place = Place("copied")
    with Eyes(place.bin):
        need(place.update(one, KOVAN_TEST_STEP="copies") == 0 and "copied aside" in SAID[-1], "without the one step")
        place.whole(NEXT, "without the one step")
        need(place.update(None, args=["--back"], KOVAN_TEST_STEP="copies") == 0, "back without the one step")
    place.whole(NOW, "back without the one step")


def broken(one, two):
    """from a version that is not whole any more the way back is open, and a stop behind the yes says where"""
    for case in ("gone", "other bytes", "no sum"):
        place = Place(f"broken, {case}")
        need(place.update(one) == 0, "a change")
        core = place.lib / f"tmux-{NEXT}"
        if case == "no sum":
            os.replace(place.lib / f"tmux-{NEXT}.sha256", place.lib / "away")
        else:
            os.replace(core, place.lib / "away")
        if case == "other bytes":
            core.write_bytes(b"#!/bin/sh\nexit 1\n")
            core.chmod(0o755)
        need(place.update(two) == 1 and "This installation is not whole" in SAID[-1], f"{case}: an update from it")
        need(printed("update --back") == "kovan update --back", f"{case}: the way back is not named")
        need(place.update(None, args=["--back"], **OFFLINE) == 0, f"{case}: the way back")
        place.whole(NOW, f"{case}: back")
    place = Place("closed")
    before = place.tree()
    place.bin.parent.chmod(0o555)
    rc = place.update(one)
    place.bin.parent.chmod(0o755)
    need(rc == 1 and f"{place.bin}: Permission denied" in SAID[-1] and "This command has not changed the program." in SAID[-1], "a folder that nobody may write into")
    after = place.tree()
    need(all(after[name] == before[name] for name in before), "a file of before is another one")
    place.whole(NOW, "behind a closed folder")
    # The reason of doctor goes to the person, with its cure.
    deep = ROOT / ("deep" * 25)
    deep.mkdir()
    need(place.update(one, TMPDIR=str(deep)) == 1 and "TMPDIR path is too long" in SAID[-1] and "shorter temporary directory" in SAID[-1], "a long TMPDIR")
    need("The downloaded files are no longer needed and lie here: " in SAID[-1], "the folder with the download is not named behind an error")
    need(place.update(one, answer="n") == 0 and "The downloaded files are no longer needed and lie here: " in SAID[-1], "nor behind a no")


def release_build(one, two):
    """a release build knows no word for tests: neither stands in it, and a list signed with a key of the tests is refused"""
    words = [word for word in (b"KOVAN_TEST_SIGNERS", b"KOVAN_TEST_STEP") if word in BIN.read_bytes()]
    need(not words, f"in the program: {words}")
    place = Place("released")
    before = place.tree()
    need(place.update(one, KOVAN_TEST_STEP="papers") == 1 and "The signature of the release is wrong." in SAID[-1], "a key of the tests opens a release build")
    untouched(place, before, "a release build")


def half(one, two):
    """no way back to half a pair"""
    place = Place("half")
    need(place.update(one) == 0, "a change")
    os.replace(place.lib / "tmux", place.lib / "tmux-away")
    after = place.tree()
    need(place.update(None, args=["--back"]) == 1 and "No whole version of before" in SAID[-1], "back to half a pair")
    untouched(place, after, "back to half a pair")
    place.whole(NEXT, "behind half a pair")


def looks(one, two):
    """--check looks and changes nothing: what is offered, signed and for this computer, or why that is not known. An older one is never advised"""
    place = Place("looked at")
    before, held = place.tree(), lambda: sorted(str(p) for top in ("tmp", "home", "run") for p in (ROOT / top).rglob("*"))
    left = held()
    FIELDS = ["schema", "here", "offered", "state", "why", "how", "observed_at_ms"]

    def check(folder, *words, program=place.bin, code=0, **env):
        """Called as a program calls it: no terminal, and nothing on its standard input."""
        more = {**ENV, **({"KOVAN_ARCHIVE_DIR": str(folder)} if folder else {}), **env}
        begun = time.monotonic()
        done = subprocess.run([str(program), "update", "--check", *words], env=more, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60)
        SAID.append(f"{done.returncode}\n{done.stdout}{done.stderr}")
        need(done.returncode == code, f"{words}: the exit status is not {code}")
        untouched(place, before, f"a look {words}")
        need(held() == left, f"something was left behind: {sorted(set(held()) - set(left))}")
        return done, time.monotonic() - begun

    def says(words, folder, state, offered, why, how="kovan-update", **more):
        done, took = check(folder, "--json", **more)
        now = int(time.time() * 1000)
        said = json.loads(done.stdout)
        need(list(said) == FIELDS and len(done.stdout.splitlines()) == 1, f"{words}: other fields, {list(said)}")
        need((said["schema"], said["here"], said["state"], said["offered"], said["why"], said["how"]) == ("kovan.update.check/1", NOW, state, offered, why, how), f"{words}: {said}")
        need(now - 60_000 < said["observed_at_ms"] <= now, f"{words}: the time of the look")
        return took

    def changed_copy(name, change, source=one):
        folder = copy(source, f"looked-{name}")
        change(folder)
        return folder

    def text(name, edit, signed=True):
        def change(folder):
            file = folder / name
            file.write_text(edit(file.read_text()))
            if signed and name == "SHA256SUMS":
                sign(folder)
        return change

    # 1 to 3. The archive is not wanted for a look, so it is not there.
    def bare(folder):
        (folder / f"kovan-{NEXT}-{TARGET}.tar.gz").rename(ROOT / f"away-{folder.name}")
    newer = changed_copy("bare", bare)
    says("a newer one", newer, "newer", NEXT, None)
    for name, version in (("same", NOW), ("older", NOW[:-2] + "01")):
        def older(folder):
            (folder / "install.sh").write_text(f"version='{version}'\n")
            (folder / "SHA256SUMS").write_text(f"{'0' * 64}  kovan-{version}-{TARGET}.tar.gz\n")
            sign(folder)
        says(f"the {name} number", changed_copy(name, older), "current", version, None)
        done, _ = check(ROOT / f"looked-{name}")
        need("No newer version was offered." in done.stdout and "up to date" not in done.stdout.lower(), f"{name}: the sentence")
        need(name == "same" or version not in done.stdout, "an older one is named to a person")

    # 4 to 8, 18: not known, each with its reason, and never a word of a newer one.
    unknown = [
        ("a wrong signature", changed_copy("signature", text("SHA256SUMS", lambda t: t + "\n", signed=False)), "not-signed"),
        ("another key", changed_copy("key", lambda folder: sign(folder, "other")), "not-signed"),
        ("no archive for this system", changed_copy("system", text("SHA256SUMS", lambda t: t.replace(TARGET, "Plan9-mips"))), "not-for-this-computer"),
        ("the list of one version under the number of a later one", changed_copy("number", text("install.sh", lambda t: t.replace(NEXT, LATER))), "not-for-this-computer"),
        ("no number", changed_copy("none", text("install.sh", lambda t: "#!/bin/sh\n")), "no-number"),
        ("a file that is missing", changed_copy("missing", lambda folder: (folder / "SHA256SUMS.sig").rename(ROOT / "sig-away")), "wrong-folder"),
        ("a folder that is no whole path", Path("here"), "wrong-folder"),
    ]
    for words, folder, why in unknown:
        says(words, folder, "unknown", None, why)
        done, _ = check(folder)
        need("Could not find out whether there is a newer KOVAN" in done.stdout and NOW in done.stdout, f"{words}: what a person reads")
        need(NEXT not in done.stdout and LATER not in done.stdout, f"{words}: a number that nobody has checked is named")

    # 9, 10: without curl, and a page that never ends. A curl of our own stands in front.
    tools = ROOT / "tools"
    tools.mkdir()
    def front(words):
        """A curl of our own that ends as the true one does."""
        own = tools / "curl"
        own.write_text(f"#!/bin/sh\n{words}\n")
        own.chmod(0o755)
        return f"{tools}:{ENV['PATH']}"
    says("no curl", None, "unknown", None, "no-tool", PATH=str(tools))
    took = says("a page that never ends", None, "unknown", None, "too-late", PATH=front("exec sleep 50"))
    need(15 < took < 27, f"the look took {took:.0f} s")

    # The name is not found, the page is not there, and the release has no signed list: three things for a person.
    def answers(number, script=f"version={NEXT}"):
        """The page is there, and for all else the other side answers with this number, as curl says it with -f and --write-out."""
        return f"case \"$*\" in *install.sh) printf '{script}\\n\\n200';; *) printf '\\n{number}'; exit 22;; esac"
    for words, end, why in (("no network", "printf '\\n000'; exit 6", "not-reached"), ("no page", "printf '\\n404'; exit 22", "no-number"),
                            ("no signed list", answers(404), "not-signed"), ("a list that was taken away", answers(410), "not-signed"),
                            *((f"the page, {n}", f"printf '\\n{n}'; exit 22", "not-now") for n in (403, 429, 500, 503)),
                            *((f"the list, {n}", answers(n), "not-now") for n in (429, 503)),
                            ("an answer without its number", "echo version=9.9.9", "not-reached"), ("a page too long", "exit 63", "no-number")):
        says(words, None, "unknown", None, why, PATH=front(end))
    done, _ = check(None, PATH=front("printf '\\n503'; exit 22"))
    need("GitHub answered, but it does not give the page now." in done.stdout, "what a person reads when GitHub is out of order")
    # A pipe under the name of a file holds nobody up.
    pipe = copy(one, "looked-pipe")
    (pipe / "install.sh").rename(ROOT / "install-away")
    os.mkfifo(pipe / "install.sh")
    need(says("a pipe in the folder", pipe, "unknown", None, "wrong-folder") < 5, "a pipe holds the look up")
    # What goes out: two addresses, and no word of this KOVAN or of this person.
    asked = ROOT / "asked"
    says("what is asked", None, "unknown", None, "not-signed", PATH=front(f"printf '%s\\n' \"$*\" >> {asked}; {answers(404)}"))
    lines = asked.read_text()
    asked.rename(ROOT / "asked-seen")
    lines = lines.replace("\\n%{http_code}", "NUMBER")
    need(len(lines.splitlines()) == 2 and NOW not in lines and "-H" not in lines and "-A" not in lines.split() and "user-agent" not in lines.lower(), f"what goes out: {lines}")
    need(all("https://" in line and "github" in line for line in lines.splitlines()), f"another address: {lines}")

    # 12: beside an update that holds the lock.
    folder = os.open(place.lib, os.O_RDONLY)
    fcntl.flock(folder, fcntl.LOCK_EX)
    says("beside an update", newer, "newer", NEXT, None)
    os.close(folder)

    # 14: how this copy gets a newer one.
    for how, where in (("homebrew", "Cellar/kovan/1/bin"), ("npm", "node_modules/kovan/bin"), ("source", "checkout/target/debug")):
        other = ROOT / "other" / where / "kovan"
        other.parent.mkdir(parents=True)
        other.write_bytes(place.bin.read_bytes())
        other.chmod(0o755)
        says(f"the way of {how}", newer, "newer", NEXT, None, how=how, program=other)

    # 15, 16: Turkish for a person, the same words for a program; and a wrong word.
    done, _ = check(ROOT / "looked-same", KOVAN_LANGUAGE="tr")
    need("Daha yeni bir sürüm sunulmuyor." in done.stdout, "in Turkish")
    says("in Turkish for a program", newer, "newer", NEXT, None, KOVAN_LANGUAGE="tr")
    check(newer, "--now", code=2)


PARTS = {"release_build": release_build} if RELEASE else {part.__name__: part for part in (asks, looks, wrong, grants, goes_on, another_first, broken, gives_way, copies, half)}
if PART:
    releases = SHARED / "one", SHARED / "two"
    if PART in PARTS:
        PARTS[PART](*releases)
        print(f"PASS  {PARTS[PART].__doc__}")
    else:
        stops(*releases, PART.removeprefix("stop-"))
        print(f"PASS  a stop at the step {PART.removeprefix('stop-')}: a whole pair, and the same command and the way back end well")
    sys.exit(0)

release("one", NEXT)
release("two", LATER)
# Four at a time: each one starts programs, and asks how fast they answer.
waiting = ONLY or [*PARTS, *(f"stop-{step}" for step in ([] if RELEASE else STEPS))]
running, red = {}, 0
while waiting or running:
    while waiting and len(running) < 4:
        name = waiting.pop(0)
        running[name] = subprocess.Popen([sys.executable, "-B", __file__, name, str(SHARED)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True), time.monotonic()
    for name, (part, begun) in list(running.items()):
        if part.poll() is None and time.monotonic() - begun < 200:
            continue
        if part.poll() is None:
            part.kill()
        print(part.communicate()[0].rstrip(), f"  ({time.monotonic() - begun:.0f} s)", flush=True)
        red += part.returncode != 0
        running.pop(name)
    time.sleep(.05)
if red:
    print(f"FAIL  {red} parts")
sys.exit(red != 0)
