#!/usr/bin/env python3
"""A paste right behind a command arrives at the next prompt.

A shell wants paste marks at its prompt alone. While a command runs it wants none, and the terminal hears of that a moment later: a paste of
that moment has marks that nobody wants just now. It waits for the next prompt, and arrives whole, once and with its marks. The program here
leaves its marks at each `x`, for as long as the case says:

  short      0.12 s, and the paste comes 30 ms behind the x: it waits
  at-once    0.12 s, and the paste stands in the same write as the x: the view can meet the change between its look and its keys
  long       as short, with a paste of 3000 letters
  twice      a second x and a second paste behind the first ones
  for-good   it wants no marks any more: the view ends and says so, and the program gets nothing of the paste
  in-it      it leaves them when the first part of a long paste has arrived, for 0.12 s: the rest does not wait, for nobody knows what the
             program makes of it. The view ends as ever, and what the program has is the beginning of the paste

And a true shell, bash and zsh, gets eight commands, each pasted behind the Enter of the one before it.

Then the line stands still (the view is halted) while a command runs, and somebody types two more lines meanwhile. They come in one piece when
the prompt is there again, and nobody can tell them from a paste without marks: they stand at the prompt, nothing of them has run, the view
lives, and one Enter runs both, once. The same with a Ctrl-C behind them: that is a key, and takes them away.
"""
import fcntl
import json
import os
import pty
import re
import select
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time
from pathlib import Path

KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
PROGRAM = r"""
import os, select, sys, time, tty
how, record = sys.argv[1:3]
tty.setraw(0)
os.write(1, b"\x1b[?2004hASK")
count = 0
with open(record, "ab", 0) as file:
    back = None
    while True:
        if back and time.monotonic() >= back:
            back = None
            os.write(1, b"\x1b[?2004h READY")
        if not select.select([0], [], [], 0.005)[0]:
            continue
        part = os.read(0, 4096)
        file.write(part)
        before, count = count, count + len(part)
        if (part.startswith(b"x") and how != "in-it") or (how == "in-it" and before < 600 <= count):
            os.write(1, b"\x1b[?2004l BUSY")
            back = None if how == "for-good" else time.monotonic() + 0.12
"""
START, END = b"\x1b[200~", b"\x1b[201~"
ANSWERS = ((b"\x1b[?2004$p", b"\x1b[?2004;2$y"), (b"\x1b[?1007$p", b"\x1b[?1007;2$y"), (b"\x1b[5n", b"\x1b[0n"))


def fail(why):
    sys.exit(f"paste behind a command: {why}")


if not shutil.which("tmux"):
    print("SKIP  paste behind a command: no tmux")
    sys.exit()
root = Path(tempfile.mkdtemp(prefix="kv-paste.", dir="/tmp" if len(os.environ.get("TMPDIR", "/tmp")) > 60 else None))
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env |= {"HOME": str(root), "XDG_RUNTIME_DIR": str(root), "TERM": "xterm-256color", "SHELL": "/bin/sh", "KOVAN_LANGUAGE": "en", "PS1": "$ ", "HISTFILE": ""}
socket = str(root / "s")
(root / "program.py").write_text(PROGRAM)


def tmux(*words):
    return subprocess.run(["tmux", "-S", socket, "-f", "/dev/null", *words], env=env, capture_output=True, text=True, check=True).stdout.strip()


class View:
    """The view in a terminal that answers, and makes paste marks when it has been asked to."""

    def __init__(self, name, command, *more):
        self.name = name
        tmux("new-session", "-d", "-s", name, "-c", str(root), "-x", "90", "-y", "20", command)
        time.sleep(0.6)
        shot = subprocess.run([KOVAN, "-S", socket, "snapshot", "--json"], env=env, capture_output=True, text=True, check=True).stdout
        at = tmux("display-message", "-p", "-t", f"={name}:", "#{s/^.//:pane_id}")
        pin = next(one["pin"] for one in json.loads(shot)["panes"] if str(one["pin"]["pane"]) == at)
        pin = ".".join(str(pin[k]) for k in ("server", "started", "session", "window", "pane", "pid"))
        self.fd, theirs = pty.openpty()
        fcntl.ioctl(theirs, termios.TIOCSWINSZ, struct.pack("HHHH", 20, 90, 0, 0))
        self.child = subprocess.Popen([KOVAN, "-S", socket, "machine-join", pin, "--interactive", "--own-window", "--last", *more], stdin=theirs,
                                      stdout=theirs, stderr=subprocess.PIPE, env=env, start_new_session=True)
        os.close(theirs)
        self.asked, self.marks = b"", False
        self.read(1.2)

    def read(self, seconds):
        until = time.monotonic() + seconds
        while (left := until - time.monotonic()) > 0:
            if not select.select([self.fd], [], [], min(left, 0.05))[0]:
                continue
            try:
                part = os.read(self.fd, 65536)
            except OSError:
                return
            for wish in re.findall(rb"\x1b\[\?2004([hl])", part):
                self.marks = wish == b"h"
            self.asked = (self.asked + part)[-4000:]
            for ask, answer in ANSWERS:
                while ask in self.asked:
                    self.asked = self.asked.replace(ask, b"", 1)
                    os.write(self.fd, answer)

    def write(self, data):
        while data:
            data = data[os.write(self.fd, data[:1024]):]
            self.read(0.001)

    def ended(self):
        try:
            return self.child.wait(0.5) is not None
        except subprocess.TimeoutExpired:
            return False

    def close(self):
        if not self.ended():
            self.child.send_signal(signal.SIGTERM)
            self.read(1)
        self.child.kill()
        said = self.child.communicate()[1].decode()
        os.close(self.fd)
        subprocess.run(["tmux", "-S", socket, "kill-session", "-t", f"={self.name}"], env=env, capture_output=True, check=False)
        return said


# The view cannot say how much has gone in, so it sends nobody to paste again unseen.
WORDS = "a part of it may have arrived; look before you paste again"


def trial(how):
    record = root / f"record-{how}"
    view = View(how, f"exec '{sys.executable}' -I '{root}/program.py' {how} '{record}'")
    if not view.marks:
        fail(f"{how}: the view has not asked for marks, so this test sees nothing")
    text = b"echo " + (b"abcdefghi " * 300 if how in ("long", "in-it") else b"one two")
    paste, want = START + text + END, b""
    for _ in range(2 if how == "twice" else 1):
        if how == "at-once":
            view.write(b"x" + paste)
        elif how == "in-it":
            view.write(paste)
        else:
            view.write(b"x")
            view.read(0.03)
            view.write(paste)
        want += (b"" if how == "in-it" else b"x") + paste
        view.read(1)
    ended = view.ended()
    said = view.close()
    got = record.read_bytes()
    if how == "for-good":
        if not ended or WORDS not in said or got != b"x":
            fail(f"{how}: ended {ended}, said {said!r}, the program got {got!r}")
    elif how == "in-it":
        if not ended or WORDS not in said or not paste.startswith(got) or not 600 <= len(got) < len(paste):
            fail(f"{how}: ended {ended}, said {said!r}, the program got {len(got)} of {len(paste)} bytes, last {got[-40:]!r}")
    elif ended or got != want:
        fail(f"{how}: ended {ended}, said {said!r}, the program got {got[:80]!r}, {len(got)} of {len(want)} bytes")


SHELLS = {"bash": "exec bash --norc --noprofile -i", "zsh": "exec zsh -f -i"}


def shell(which):
    record, lines = root / f"record-{which}", 8
    view = View(which, SHELLS[which], "--follow-pane")
    for n in range(lines):
        text = f"echo {n} >> record-{which}".encode()
        # As the terminal knows it in that moment: it may not have heard yet that the command has begun.
        view.write(START + text + END if view.marks else text)
        view.read(0.25)
        view.write(b"\r")
        view.read((0.0, 0.004, 0.008, 0.012)[n % 4])
    view.read(1)
    ended = view.ended()
    said = view.close()
    got = record.read_text().split() if record.exists() else []
    if ended or got != [str(n) for n in range(lines)]:
        fail(f"a true {which}: ended {ended}, said {said!r}, it ran {got} of {lines}")


def wanted_now(name, marks):
    """Until the shell wants paste marks, as at its prompt, or none, as while a command runs."""
    for _ in range(500):
        if tmux("display-message", "-p", "-t", f"={name}:", "#{?bracket_paste_flag,1,0}").strip() == marks:
            return
        time.sleep(0.02)
    fail(f"{name}: the shell never came to {'its prompt' if marks == '1' else 'its command'}")


def stalled(which, rounds=6):
    record = root / f"held-{which}"
    record.write_text("")
    view = View(f"held-{which}", SHELLS[which], "--follow-pane")
    view.read(0.5)
    if which == "bash" and not view.marks:
        view.close()
        print("does not apply here: lines typed ahead in this bash, it knows no paste marks (3.2, as on macOS)")
        return
    for n in range(rounds):
        stop = n == rounds - 1
        before = record.read_text()
        wanted_now(view.name, "1")
        view.write(b"sleep 0.6\r")
        view.read(0.1)
        wanted_now(view.name, "0")
        view.child.send_signal(signal.SIGSTOP)
        view.write(f"echo {n}a >> held-{which}\recho {n}b >> held-{which}\r".encode() + (b"\x03" if stop else b""))
        wanted_now(view.name, "1")
        time.sleep(0.1)
        ran = record.read_text() != before
        view.child.send_signal(signal.SIGCONT)
        view.read(0.6)
        if view.ended():
            fail(f"stalled, {which}: the view ended: {view.close()!r}")
        if record.read_text() != before or ran:
            fail(f"stalled, {which}: lines without marks ran by themselves: {record.read_text()!r}")
        view.write(b"\r")
        view.read(0.4)
        want = before if stop else f"{before}{n}a\n{n}b\n"
        for _ in range(50):
            if record.read_text() == want:
                break
            view.read(0.1)
        if record.read_text() != want:
            fail(f"stalled, {which}, round {n}: behind one Enter it ran {record.read_text()!r} and not {want!r}")
    view.close()


CASES = ("short", "at-once", "long", "twice", "for-good", "in-it")
wanted = sys.argv[1:] or [*CASES, *SHELLS]
tmux("new-session", "-d", "-s", "keep", "exec sleep 600")   # a server ends with its last session, and the next one could meet it on its way out
try:
    for case in wanted:
        if case in CASES:
            trial(case)
        elif shutil.which(case):
            shell(case)
            stalled(case)
        else:
            print(f"SKIP  paste behind a command: no {case} on this computer")
finally:
    subprocess.run(["tmux", "-S", socket, "kill-session", "-t", "=keep"], env=env, capture_output=True, check=False)
print(f"PASS  paste behind a command: {', '.join(case for case in wanted if case in CASES or shutil.which(case))}")
