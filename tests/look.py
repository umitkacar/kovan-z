#!/usr/bin/env python3
"""A program in a tab asks for the colours that it is painted in, and gets those of the window around the view.

tmux knows them from the terminal of an attached client. A view is no client, so nobody answered, and an agent chose its colours blindly. With
`--look` the window says them. The program here asks as agents do: OSC 10 and 11, and the light or dark mode (CSI ? 996 n), with word of a change
(mode 2031). A terminal that is attached knows better, and its answer comes first.
"""
import fcntl
import os
import pty
import re
import select
import shutil
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
from pathlib import Path

CORE = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else shutil.which("tmux")   # that of KOVAN: another one does not answer
KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
root = Path(tempfile.mkdtemp(prefix="kv-look.", dir="/tmp" if len(os.environ.get("TMPDIR", "/tmp")) > 60 else None))
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env |= {"HOME": str(root), "XDG_RUNTIME_DIR": str(root), "TERM": "xterm-256color", "SHELL": "/bin/sh"}
socket = str(root / "s")
LIGHT, DARK = ("102030", "faf0e6"), ("e0e0e0", "101418")
PROGRAM = r'''
import os, select, sys, time, tty
from pathlib import Path
tty.setraw(0)
box, n = Path(sys.argv[1]), 0
os.write(1, b"\x1b[?2031h")
while True:
    ask = box / f"ask{n}"
    if ask.exists():
        ask.unlink()
        n += 1
        os.write(1, b"\x1b]10;?\x1b\\\x1b]11;?\x1b\\\x1b[?996n\x1b[5n")
    if select.select([0], [], [], 0.02)[0]:
        with open(box / "heard", "ab") as f:
            f.write(os.read(0, 4096))
'''
(root / "program.py").write_text(PROGRAM)


def fail(why):
    sys.exit(f"look: {why}")


def expect(what, seen, wanted):
    if seen != wanted:
        fail(f"{what}: {seen}, wanted {wanted}")
    print(f"PASS  look: {what}")


def tmux(*words):
    return subprocess.run([CORE, "-S", socket, "-f", "/dev/null", *words], env=env, capture_output=True, text=True, check=True).stdout.strip()


class Pane:
    def __init__(self, name):
        self.box, self.n = root / name, 0
        self.box.mkdir()
        tmux("new-session", "-d", "-s", name, "-x", "60", "-y", "20", f"exec '{sys.executable}' -I '{root}/program.py' '{self.box}'")
        self.pin = tmux("display-message", "-p", "-t", f"={name}:", "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}")

    def heard(self):
        file = self.box / "heard"
        return file.read_bytes() if file.exists() else b""

    def ask(self):
        """The text, the ground and the mode that the program is told. The status answer behind them says that no more comes."""
        before = len(self.heard())
        (self.box / f"ask{self.n}").touch()
        self.n += 1
        until = time.monotonic() + 5
        while b"\x1b[0n" not in (said := self.heard()[before:]):
            if time.monotonic() > until:
                fail(f"no answer to the status question: {said!r}")
            time.sleep(0.02)
        said = said.split(b"\x1b[0n")[0]   # word of a change can come right behind it
        colours = {int(which): r[:2] + g[:2] + b[:2] for which, r, g, b in re.findall(r"\x1b\](1[01]);rgb:(\w{4})/(\w{4})/(\w{4})", said.decode())}
        mode = re.search(rb"\x1b\[\?997;(\d)n", said)
        return colours.get(10), colours.get(11), mode and {b"1": "dark", b"2": "light"}[mode[1]]


class Terminal:
    """A terminal around a program. It answers what every terminal is asked, and for its colours only when it has some."""

    def __init__(self, *command, colours=None):
        self.fd, theirs = pty.openpty()
        fcntl.ioctl(theirs, termios.TIOCSWINSZ, struct.pack("HHHH", 20, 60, 0, 0))
        self.process = subprocess.Popen(command, stdin=theirs, stdout=theirs, stderr=theirs, env=env, start_new_session=True)
        os.close(theirs)
        self.answers = [(b"\x1b[?2004$p", b"\x1b[?2004;2$y"), (b"\x1b[?1007$p", b"\x1b[?1007;2$y"), (b"\x1b[5n", b"\x1b[0n")]
        if colours:
            both = [b"/".join(c[i:i + 2].encode() * 2 for i in (0, 2, 4)) for c in colours]
            self.answers += [(b"\x1b]%d;?" % n, b"\x1b]%d;rgb:%s\x1b\\" % (n, c)) for n, c in zip((10, 11), both)]
        self.seen = b""
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        while True:
            try:
                part = os.read(self.fd, 65536)
            except OSError:
                return
            self.seen += part
            for ask, answer in self.answers:
                for _ in range(part.count(ask)):
                    os.write(self.fd, answer)

    def says(self, text):
        os.write(self.fd, text.encode())

    def close(self):
        self.process.kill()
        self.process.wait()


def view(pane, *flags):
    seen = Terminal(KOVAN, "-S", socket, "machine-join", pane.pin, "--interactive", "--own-window", "--follow-pane", "--sight", "--present", *flags)
    seen.says("\x1b[1t")
    until = time.monotonic() + 10
    while b"\x1b]5682;present\x1b\\" not in seen.seen:
        if seen.process.poll() is not None or time.monotonic() > until:
            fail(f"the view did not begin: {seen.seen[-300:]!r}")
        time.sleep(0.02)
    return seen


def told(pane, wanted):
    """What the program is told, as soon as it is that, or what it is told after five seconds."""
    until = time.monotonic() + 5
    while (said := pane.ask()) != wanted and time.monotonic() < until:
        time.sleep(0.05)
    return said


first, open_ones = Pane("first"), []
try:
    expect("nobody has said anything", first.ask(), (None, None, None))
    silent = view(first, "--escape")
    open_ones.append(silent)
    silent.says("\x1b]5682;look;102030;faf0e6\x1b\\")
    time.sleep(0.5)
    expect("nor does a view that was not begun for it", first.ask(), (None, None, None))
    silent.close()
    window = view(first, "--look")
    open_ones.append(window)
    window.says("\x1b]5682;look;{};{}\x1b\\".format(*LIGHT))
    expect("the program gets the colours of the window", told(first, (*LIGHT, "light")), (*LIGHT, "light"))
    before = len(first.heard())
    window.says("\x1b]5682;look;{};{}\x1b\\".format(*DARK))
    until = time.monotonic() + 5
    while b"\x1b[?997;1n" not in first.heard()[before:] and time.monotonic() < until:
        time.sleep(0.02)
    expect("it hears of a change without asking", first.heard()[before:].count(b"\x1b[?997;1n"), 1)
    expect("and then gets the new ones", first.ask(), (*DARK, "dark"))
    expect("nothing is painted for it", tmux("show-options", "-p", "-t", "=first:", "window-style"), "")
    second = Pane("second")
    expect("a program that begins behind it gets them as well", second.ask(), (*DARK, "dark"))
    tmux("new-session", "-d", "-s", "shell", "-x", "60", "-y", "20", "exec env PS1='ready> ' bash --norc --noprofile -i")
    killed = f"'{sys.executable}' -Ic 'import os; os.write(1, bytes([27]) + b\"[?2031h\"); input(); os.kill(os.getpid(), 9)'"
    tmux("send-keys", "-t", "=shell:", "-l", killed)
    tmux("send-keys", "-t", "=shell:", "Enter")
    time.sleep(0.7)
    tmux("send-keys", "-t", "=shell:", "Enter")
    until = time.monotonic() + 10
    while not (shown := tmux("capture-pane", "-p", "-t", "=shell:")).endswith("ready>") or "illed" not in shown:
        if time.monotonic() > until:
            fail(f"the program in the shell did not end: {shown!r}")
        time.sleep(0.05)
    before = len(first.heard())
    window.says("\x1b]5682;look;{};{}\x1b\\".format(*LIGHT))
    until = time.monotonic() + 5
    while b"\x1b[?997;2n" not in first.heard()[before:] and time.monotonic() < until:
        time.sleep(0.02)
    time.sleep(0.5)
    expect("a shell behind a program that was killed gets no keys of it", tmux("capture-pane", "-p", "-t", "=shell:").splitlines()[-1], "ready>")
    expect("while another one that listens hears it", first.heard()[before:].count(b"\x1b[?997;2n"), 1)
    window.says("\x1b]5682;look;{};{}\x1b\\".format(*DARK))
    told(first, (*DARK, "dark"))
    window.close()
    expect("and when the view has gone", first.ask(), (*DARK, "dark"))
    client = Terminal(CORE, "-S", socket, "attach-session", "-t", "=first", colours=("202020", "ffffff"))
    open_ones.append(client)
    expect("a terminal that is attached knows better", told(first, ("202020", "ffffff", "light")), ("202020", "ffffff", "light"))
    expect("for its own pane alone", second.ask(), (*DARK, "dark"))
finally:
    for one in open_ones:
        one.close()
    for name in ("first", "second", "shell"):
        subprocess.run([CORE, "-S", socket, "kill-session", "-t", f"={name}"], env=env, capture_output=True, check=False)
