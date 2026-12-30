#!/usr/bin/env python3
"""An agent beside others in one tmux window: `machine-join ... --beside`. Run from the project root.

Each pane writes down every byte that it gets. A real view of KOVAN stands in a terminal of this test and types numbered words into one pane,
while another hand splits the window, swaps the panes, enlarges one, moves the line between them and closes them again. The words have to come
to their pane, whole and in order, and to no other one. No size may change from here while somebody stands beside the pane. KOVAN_BIN names
the program. KOVAN_BESIDE_ROUNDS: how many words go out.
"""
import fcntl
import os
import pathlib
import pty
import re
import select
import shutil
import struct
import subprocess
import sys
import tempfile
import termios
import time

KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
CORE = os.path.join(os.path.dirname(os.path.dirname(KOVAN)), "core", "tmux")
TMUX = CORE if os.path.exists(CORE) else shutil.which("tmux")
ROUNDS = int(os.environ.get("KOVAN_BESIDE_ROUNDS", "400"))
root = pathlib.Path(tempfile.mkdtemp(prefix="kv-by-", dir=os.environ.get("TMPDIR") or "/tmp")).resolve()
SOCKET = str(root / "s")
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env.update(HOME=str(root), XDG_STATE_HOME=str(root / "state"), XDG_RUNTIME_DIR=str(root), SHELL="/bin/sh", TERM="xterm-256color", LC_ALL="C.UTF-8")
RECORD = "stty raw -echo; printf 'here is %s' {0}; exec cat > {1}/{0}"
views = []


def fail(*words):
    print("beside:", *words, file=sys.stderr)
    sys.exit(1)


def tmux(*words, good=True):
    done = subprocess.run([TMUX, "-S", SOCKET, *words], env=env, capture_output=True, text=True, timeout=20)
    if good and done.returncode:
        fail("tmux", *words, done.stderr)
    return done.stdout.rstrip("\n")


def until(what, seconds=5.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if what():
            return True
        time.sleep(0.01)
    return False


def got(name):
    path = root / name
    return path.read_bytes() if path.exists() else b""


def split(beside, name, *more):
    """One more pane that writes down what it gets."""
    pane = tmux("split-window", "-d", "-P", "-F", "#{pane_id}", "-t", beside, *more, "/bin/sh", "-c", RECORD.format(name, root))
    if not until(lambda: "here is" in tmux("capture-pane", "-p", "-t", pane) and (root / name).exists()):
        fail(name, "has not begun")
    return pane


def pin(pane):
    return tmux("display-message", "-p", "-t", pane, "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}")


def size(pane):
    return tmux("display-message", "-p", "-t", pane, "#{pane_width}x#{pane_height}")


class View:
    """A terminal with a view of KOVAN in it, as a window opens one."""

    def __init__(self, pane, *more, beside=True, words=()):
        self.fd, there = pty.openpty()
        self.resize(100, 30)
        words = words or ["machine-join", pin(pane), "--interactive", "--own-window", "--follow-pane", "--last", *more, *["--beside"] * beside]
        self.program = subprocess.Popen([KOVAN, "-S", SOCKET, *words], stdin=there, stdout=there, stderr=there, env=env, start_new_session=True)
        os.close(there)
        self.seen = b""
        views.append(self)

    def resize(self, columns, rows):
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))

    def read(self, wait=0.0):
        """Takes what the view writes, and answers as a terminal does. False when it has ended."""
        while select.select([self.fd], [], [], wait)[0]:
            wait = 0.0
            try:
                more = os.read(self.fd, 65536)
            except OSError:
                return False
            if not more:   # macOS says the end by an empty read, Linux by EIO
                return False
            self.seen += more
            while b"\x1b[5n" in self.seen:
                self.seen = self.seen.replace(b"\x1b[5n", b"", 1)
                os.write(self.fd, b"\x1b[0n")
        return True

    def shows(self, mark, seconds=5.0):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if mark in self.seen:
                return True
            if not self.read(0.02):
                return mark in self.seen
        return False

    def types(self, data):
        os.write(self.fd, data)
        self.read()

    def rest(self, seconds):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            self.read(0.05)

    def ended(self, seconds=5.0):
        """What it says at its end, or None while it goes on."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            self.read(0.02)
            if self.program.poll() is not None:
                self.read(0.05)
                return re.sub(rb"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b[()=>][A-Z0-9]?", b"", self.seen[-400:]).decode(errors="replace")
        return None

    def end(self):
        views.remove(self)
        self.program.terminate()
        until(lambda: not self.read(0.01) or self.program.poll() is not None)
        self.program.wait(5)
        os.close(self.fd)


try:
    tmux("-f", "/dev/null", "new-session", "-d", "-s", "w", "-x", "180", "-y", "44", "-P", "-F", "#{pane_id}", "/bin/sh", "-c", RECORD.format("mine", root))
    mine = tmux("list-panes", "-t", "=w:", "-F", "#{pane_id}")
    until(lambda: "here is" in tmux("capture-pane", "-p", "-t", mine))
    near = split(mine, "near", "-h")

    # Without the flag everything is as it was.
    view = View(mine, beside=False)
    said = view.ended()
    if not said or "single-pane" not in said:
        fail("without --beside it does not refuse:", said)
    view.end()
    flags = subprocess.run([KOVAN, "-S", SOCKET, "snapshot", "--views"], env=env, capture_output=True, text=True).stdout
    if '"--beside"' not in flags:
        fail("nobody can know that there is --beside", flags[-300:])
    alone = subprocess.run([KOVAN, "-S", SOCKET, "machine-join", pin(mine), "--interactive", "--beside"], env=env, capture_output=True, text=True)
    if alone.returncode == 0 or "need --own-window" not in alone.stderr:
        fail("--beside alone:", alone.stderr)

    # 1: words into one of them, while the other hand works on the window.
    view = View(mine, "--fit")
    if not view.shows(b"here is mine") or b"here is near" in view.seen:
        fail("it does not show its pane, or not that alone", view.seen[-300:])
    extra = []

    def another():
        extra.append(split(near, f"more{len(extra)}", "-v"))

    hands = [
        another,
        lambda: tmux("swap-pane", "-d", "-s", mine, "-t", near),
        lambda: tmux("resize-pane", "-Z", "-t", near),
        lambda: tmux("resize-pane", "-Z", "-t", near),
        lambda: tmux("resize-pane", "-t", near, "-x", "60"),
        lambda: tmux("select-pane", "-t", near),
        lambda: tmux("swap-pane", "-d", "-s", extra[-1], "-t", mine),
        lambda: tmux("resize-pane", "-Z", "-t", mine),
        lambda: tmux("resize-pane", "-Z", "-t", mine),
        lambda: tmux("select-layout", "-t", "=w:", "even-horizontal"),
        lambda: tmux("kill-pane", "-t", extra[-1]),
        lambda: tmux("select-pane", "-t", mine),
        lambda: tmux("select-layout", "-t", "=w:", "main-vertical"),
    ]
    sent = b""
    for n in range(ROUNDS):
        word = b"%04d " % n
        view.types(word)
        sent += word
        if n % 3 == 0:
            before = hands[n // 3 % len(hands)]
            before()
        if view.program.poll() is not None:
            fail("the view has ended in round", n, view.ended())
    until(lambda: (view.read(0.02) or True) and len(got("mine")) >= len(sent), 20)
    if b"here is near" in view.seen or b"here is more" in view.seen:
        fail("a neighbour has been shown")
    if got("mine") != sent:
        fail("not every word came once and in its place:", len(got("mine")), "of", len(sent), "bytes")
    others = ["near"] + [f"more{i}" for i in range(len(extra))]
    for name in others:
        if got(name):
            fail(name, "got", got(name)[:80])
    print(f"PASS  1 {ROUNDS} words to one pane while the window is worked on {ROUNDS // 3 + 1} times, and nothing to {len(others)} neighbours")

    # 2: no size changes from here, whoever types and however large the terminal is.
    for pane in tmux("list-panes", "-t", "=w:", "-F", "#{pane_id}").split("\n"):
        if pane not in (mine, near):
            tmux("kill-pane", "-t", pane)
    sizes = lambda: tmux("list-panes", "-t", "=w:", "-F", "#{pane_id} #{pane_width}x#{pane_height} #{pane_left}")
    before = sizes()
    for columns, rows in ((140, 40), (60, 15), (100, 30)):
        view.resize(columns, rows)
        view.rest(0.4)
        view.types(b"x")
        view.rest(1.2)
        if sizes() != before:
            fail("a size has changed beside a neighbour:", before, "|", sizes())
    if tmux("show-options", "-w", "-t", "=w:"):
        fail("an option is left:", tmux("show-options", "-w", "-t", "=w:"))
    # When it stands alone it gets the size of the terminal, and with the next neighbour that ends.
    tmux("kill-pane", "-t", near)
    if not until(lambda: (view.read(0.02) or True) and size(mine) == "100x30"):
        fail("alone, and it has", size(mine))
    # Also when somebody has given the window another size meanwhile, and nobody types.
    near = split(mine, "other", "-h")
    view.rest(0.3)
    tmux("resize-window", "-t", "=w:", "-x", "170", "-y", "42")
    tmux("set-option", "-wu", "-t", "=w:", "window-size")
    view.rest(1.3)
    if tmux("display-message", "-p", "-t", mine, "#{window_width}x#{window_height}") != "170x42":
        fail("the window has another size beside a neighbour")
    tmux("kill-pane", "-t", near)
    if not until(lambda: (view.read(0.02) or True) and size(mine) == "100x30"):
        fail("alone again, and it has", size(mine))
    near = split(mine, "near2", "-h")
    view.rest(0.3)
    before = sizes()
    view.types(b"y")
    view.rest(1.4)
    if sizes() != before:
        fail("a size has changed beside the next neighbour:", before, "|", sizes())
    print("PASS  2 no size changes beside a neighbour, and alone the pane fits again")

    # 3: two views on two panes of one window.
    second = View(near)
    if not second.shows(b"here is near2"):
        fail("no view of the neighbour", second.seen[-200:])
    had = got("mine")
    for n in range(40):
        view.types(b"a%d " % n)
        second.types(b"b%d " % n)
    for name, begin, letter in (("mine", had, b"a"), ("near2", b"", b"b")):
        wanted = begin + b"".join(letter + b"%d " % n for n in range(40))
        if not until(lambda: (view.read(0.01), second.read(0.01)) and len(got(name)) >= len(wanted)) or got(name) != wanted:
            fail(name, "has", got(name)[-120:])
    second.end()
    print("PASS  3 two views on two panes of one window, each its own keys")

    # 4: whoever ties the panes together ends the view. Not one key in the neighbour from then on.
    had = got("near2")
    for scope, where in (("-w", "=w:"), ("-p", mine)):
        if view.program.poll() is not None:
            view.end()
            view = View(mine)
            if not view.shows(b"here is mine"):
                fail("no view of the pane once more")
        mark, words = got("mine"), b""
        for n in range(12):
            words += b"c%d " % n
            view.types(b"c%d " % n)
            if n == 5:
                until(lambda: len(got("mine")) >= len(mark) + len(words))
                tmux("set-option", scope, "-t", where, "synchronize-panes", "on")
                tied = len(words)
        said = view.ended()
        if not said or "synchronize-panes" not in said:
            fail("tied together, and the view says", said)
        if got("near2") != had:
            fail("the neighbour got", got("near2")[len(had):])
        if got("mine") != mark + words[:tied]:
            fail("typed on behind it:", got("mine")[len(mark):], "of", words[:tied])
        tmux("set-option", scope + "u", "-t", where, "synchronize-panes")
    view.end()
    # The same for a view that begins.
    tmux("set-option", "-p", "-t", mine, "synchronize-panes", "on")
    late = View(mine)
    said = late.ended()
    if not said or "synchronize-panes" not in said:
        fail("the pane tied, and the view says", said)
    late.end()
    tmux("set-option", "-pu", "-t", mine, "synchronize-panes")
    print("PASS  4 panes that are tied together end the view, and the neighbour gets nothing")

    # 5: moved into another window it is another place, and the view ends there, as for a pane alone.
    view = View(mine)
    if not view.shows(b"here is mine"):
        fail("no view of the pane again")
    had = got("mine")
    tmux("break-pane", "-d", "-s", mine)
    view.types(b"z")
    said = view.ended()
    if not said or got("mine") != had or got("near2") != b"".join(b"b%d " % n for n in range(40)):
        fail("moved away, and the view says", said, got("mine")[len(had):])
    view.end()
    print("PASS  5 a pane that somebody moves into another window ends the view, and no key goes after it")

    # 6: the search in what a pane has written is a reading, and needs no flag for it.
    split(mine, "third", "-h")
    search = View(mine, words=["find", pin(mine), "--follow-pane"])
    if tmux("display-message", "-p", "-t", mine, "#{window_panes}") != "2" or not search.shows(b"here is mine"):
        fail("the search beside a neighbour:", search.seen[-300:])
    search.end()
    print("PASS  6 the search reads a pane beside others")

    # 7: two views with --fit look at one pane, and a neighbour comes and goes. The size stays with the hands and does not go to the other view.
    tmux("new-session", "-d", "-s", "two", "-x", "150", "-y", "45", "/bin/sh", "-c", RECORD.format("shared", root))
    shared = tmux("list-panes", "-t", "=two:", "-F", "#{pane_id}")
    until(lambda: "here is" in tmux("capture-pane", "-p", "-t", shared))
    idle, hand = View(shared, "--fit"), View(shared, "--fit")
    idle.resize(80, 24)

    def both(seconds):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            idle.read(0.02), hand.read(0.02)

    both(1.5)
    for n in range(2):
        hand.types(b"d%d " % n)
        both(1.2)
        hand.types(b"e%d " % n)
        if not until(lambda: both(0.02) or size(shared) == "100x30"):
            fail("who types has not the size, but", size(shared))
        near = split(shared, f"by{n}", "-h")
        both(0.5)
        tmux("kill-pane", "-t", near)
        for _ in range(12):
            both(0.1)
            if size(shared) != "100x30":
                fail("behind a neighbour the view without hands has taken the size:", size(shared))
    idle.end()
    hand.end()
    print("PASS  7 behind a neighbour the size stays with who types")
finally:
    for view in list(views):
        view.program.kill()
    for name in subprocess.run([TMUX, "-S", SOCKET, "list-sessions", "-F", "#{session_name}"], env=env, capture_output=True, text=True).stdout.split():
        subprocess.run([TMUX, "-S", SOCKET, "kill-session", "-t", "=" + name], env=env, capture_output=True)
