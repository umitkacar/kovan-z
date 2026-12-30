#!/usr/bin/env python3
"""A bar beside a view: `machine-join ... --past`. Run from the project root.

A real view of KOVAN stands in a terminal of this test, which says `ESC ] 5682 ; past ; N ESC \\` as a window does whose bar somebody pulls at.
The view says where it is, shows those lines, and the program in the pane gets nothing of it. KOVAN_BIN names the program.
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
root = pathlib.Path(tempfile.mkdtemp(prefix="kv-pa-", dir=os.environ.get("TMPDIR") or "/tmp")).resolve()
SOCKET = str(root / "s")
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env.update(KOVAN_LANGUAGE="en", HOME=str(root), XDG_STATE_HOME=str(root / "state"), XDG_RUNTIME_DIR=str(root), SHELL="/bin/sh", TERM="xterm-256color", LC_ALL="C.UTF-8")
SAID = re.compile(rb"\x1b\]5682;past;(\d+);(\d+)(?:;(\d+))?\x1b\\")
# 500 lines, and then it writes down each key. Three keys have a meaning: more lines, the other screen, and back.
PROGRAM = r'''
import os, sys, tty
tty.setraw(0)
lines = 0
def more(n):
    global lines
    for _ in range(n):
        lines += 1
        os.write(1, b"line %d.\r\n" % lines)
more(500)
log = open(sys.argv[1] + "/keys", "ab", buffering=0)
log.write(b"!")
while True:
    for key in os.read(0, 1024):
        log.write(bytes([key]))
        if key == ord("m"): more(5)
        if key == ord("o"): os.write(1, b"\x1b[?1049h\x1b[Hother")
        if key == ord("p"): os.write(1, b"\x1b[?1049l")
'''


def fail(*words):
    print("past:", *words, file=sys.stderr)
    sys.exit(1)


def tmux(*words):
    return subprocess.run([TMUX, "-S", SOCKET, *words], env=env, capture_output=True, text=True, timeout=20).stdout.rstrip("\n")


def keys():
    return (root / "keys").read_bytes()[1:] if (root / "keys").exists() else None


class View:
    def __init__(self, pin, *more):
        self.fd, there = pty.openpty()
        fcntl.ioctl(there, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 100, 0, 0))
        words = [KOVAN, "-S", SOCKET, "machine-join", pin, "--interactive", "--own-window", "--follow-pane", "--last", *more]
        self.program = subprocess.Popen(words, stdin=there, stdout=there, stderr=there, env=env, start_new_session=True)
        os.close(there)
        self.seen = b""

    def read(self, wait):
        if select.select([self.fd], [], [], wait)[0]:
            try:
                self.seen += os.read(self.fd, 65536)
            except OSError:   # Linux says the end so, macOS by an empty read
                return
            while b"\x1b[5n" in self.seen:
                self.seen = self.seen.replace(b"\x1b[5n", b"", 1)
                os.write(self.fd, b"\x1b[0n")

    def until(self, what, seconds=5.0):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if what():
                return True
            self.read(0.02)
        return False

    def gives(self, typed, below, most, *shown, wish=None):
        """What it says behind these bytes, and the lines that it shows with it. A wish is answered once, behind its picture."""
        wanted = place(below, most, wish)
        self.seen = b""
        os.write(self.fd, typed)
        if not self.until(lambda: (SAID.findall(self.seen) or [None])[-1] == wanted and all(b"line %d." % n in self.seen for n in shown)):
            fail(typed, "gives", SAID.findall(self.seen), "in place of", wanted, "with the lines", shown, self.seen[-3000:])
        if wish is not None:
            before = self.seen[:SAID.search(self.seen).start()]
            if not all(b"line %d." % n in before for n in shown):
                fail(typed, "is answered before its picture is there")
            self.until(lambda: False, 0.1)
            if len(SAID.findall(self.seen)) != 1:
                fail(typed, "is answered by", SAID.findall(self.seen))

    def end(self):
        # It gives the terminal back only when all it wrote has been read, and on a Mac it waits for that.
        self.program.terminate()
        self.until(lambda: self.program.poll() is not None)
        self.program.wait(1)
        os.close(self.fd)


def word(n):
    return b"\x1b]5682;past;%d\x1b\\" % n


def place(below, most, wish=None):
    return (b"%d" % below, b"%d" % most, b"" if wish is None else b"%d" % wish)


try:
    (root / "program.py").write_text(PROGRAM)
    tmux("-f", "/dev/null", "new-session", "-d", "-s", "w", "-x", "100", "-y", "40", sys.executable, "-I", str(root / "program.py"), str(root))
    end = time.monotonic() + 5
    while keys() is None and time.monotonic() < end:
        time.sleep(0.01)
    pin = tmux("display-message", "-p", "-t", "=w:", "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}")
    # 500 lines and the row of the cursor. The view has 39 rows for them when it looks back, and one for its words.
    most = 501 - 39
    view = View(pin, "--sight", "--past")
    if not view.until(lambda: b"line 500." in view.seen and SAID.findall(view.seen) == [place(0, most)]):
        fail("the present is told as", SAID.findall(view.seen), view.seen[-2000:])
    view.gives(b"\x1b[5;2~", 38, most, 463 - 38, 501 - 38)
    view.gives(word(200), 200, most, 263, 301, wish=200)
    if b"line 302." in view.seen:
        fail("a line too many")
    view.gives(word(most), most, most, 1, 39, wish=most)
    view.gives(word(99999), most, most, wish=99999)
    view.gives(b"\x1b[1;6B", most - 1, most, 40)
    # What the pane writes meanwhile lies below: the lines stay, and both numbers grow.
    view.seen = b""
    tmux("send-keys", "-t", "=w:", "m")
    if not view.until(lambda: SAID.findall(view.seen)[-1:] == [place(most + 4, most + 5)]):
        fail("new lines are not told", SAID.findall(view.seen))
    most += 5
    view.gives(word(0), 0, most, 505, wish=0)
    # At the present a key is one for the program again, also at once behind the word.
    view.gives(word(10), 10, most, 496, wish=10)
    view.gives(word(0) + b"x", 0, most, wish=0)
    if not view.until(lambda: keys() == b"mx"):
        fail("the program has", keys())
    # Nobody sees it: nobody has pulled.
    view.gives(b"\x1b[2t" + word(10), 0, most, wish=10)
    view.gives(b"\x1b[1t" + word(10), 10, most, 496, wish=10)
    # A program takes the other screen, and there is no past any more. The next key only shows that, and a word moves nothing.
    view.seen = b""
    tmux("send-keys", "-t", "=w:", "o")
    if not view.until(lambda: SAID.findall(view.seen)[-1:] == [place(0, 0)] and b"other" in view.seen):
        fail("the other screen is not told", SAID.findall(view.seen))
    os.write(view.fd, b"z")
    view.gives(word(10), 0, 0, wish=10)
    os.write(view.fd, b"k")
    if not view.until(lambda: keys() == b"mxok"):
        fail("on the other screen the program has", keys())
    view.gives(b"p", 0, most)
    view.end()
    # One flag is no other. Neither word is typed, and nobody is told anything.
    view = View(pin, "--sight", "--answer")
    if not view.until(lambda: b"line 505." in view.seen):
        fail("no picture", view.seen[-2000:])
    os.write(view.fd, word(10) + b"\x1b[5;2~")
    if not view.until(lambda: b"lines back" in view.seen):
        fail("without the flag it does not look back", view.seen[-2000:])
    os.write(view.fd, b" y")
    if not view.until(lambda: keys() == b"mxokpy") or SAID.search(view.seen):
        fail("without the flag the program has", keys(), "and the terminal", SAID.findall(view.seen))
    view.end()
    # A line that stands still right behind the first byte. With --escape the terminal says which lone one is a key.
    view = View(pin, "--sight", "--past", "--escape")
    if not view.until(lambda: b"line 505." in view.seen):
        fail("no picture", view.seen[-2000:])
    had = keys()
    for gap in (0.03, 0.5):
        for whole, wanted in ((b"\x1b[C", b"\x1b[C"), (word(0), b""), (b"\x1b[1t", b""), (b"\x1b\x1b]5682;escape\x1b\\", b"\x1b")):
            os.write(view.fd, whole[:1])
            view.until(lambda: False, gap)
            os.write(view.fd, whole[1:] + b"y")
            had += wanted + b"y"
            if not view.until(lambda: len(keys()) >= len(had)) or keys() != had:
                fail("cut behind the first byte for", gap, "s", whole, "gives", keys()[-20:], "in place of", had[-20:])
    view.end()
    without = subprocess.run([KOVAN, "-S", SOCKET, "machine-join", pin, "--interactive", "--own-window", "--past"], env=env, capture_output=True, text=True)
    if without.returncode == 0 or "--past needs --sight" not in without.stderr:
        fail("--past alone", without)
    print("past: a bar says where a view looks and leads it there, and the program in the pane gets nothing of it")
finally:
    tmux("kill-session", "-t", "=w")
