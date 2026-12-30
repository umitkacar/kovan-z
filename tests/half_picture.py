#!/usr/bin/env python3
"""A program that is in the middle of a picture says so, and nobody sees the half of it.

The program fills the pane with one letter after the other. Between the upper and the lower half of each picture it rests for 40 ms. With
`ESC [ ? 2026 h` before and `ESC [ ? 2026 l` behind it the own view shows whole pictures alone. Without the words a half one is seen: that is
the test of this test. A slow program rests for a quarter of a second there, and its half is not seen either. A program that never says that
it is done is shown all the same, and by the view: tmux itself forgets the word after a second, so the picture has to come while it still
stands.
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
import time
from pathlib import Path

KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
ROWS, COLUMNS = 20, 60
PROGRAM = """
import os, sys, time
how, rows, columns = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
begin, end = (b"", b"") if how == "plain" else (b"\\x1b[?2026h", b"\\x1b[?2026l")
time.sleep(1)
def half(letter, first, last):
    return b"".join(b"\\x1b[%d;1H" % row + letter * (columns - 1) for row in range(first, last))
n = 0
while True:
    letter, n = bytes([65 + n % 26]), n + 1
    os.write(1, begin + half(letter, 1, rows // 2 + 1))
    if how == "forgets":
        time.sleep(60)
    rest = time.monotonic()
    time.sleep(0.25 if how == "slow" else 0.04)
    os.write(1, half(letter, rows // 2 + 1, rows + 1) + end)
    # On a busy computer the rest can take longer than the view waits: then a half picture is right.
    if time.monotonic() - rest > 0.35:
        with open(sys.argv[4], "ab") as late:
            late.write(letter)
    time.sleep(0.04)
"""


def fail(why):
    sys.exit(f"half picture: {why}")


if not shutil.which("tmux"):
    print("SKIP  half picture: no tmux")
    sys.exit()
root = Path(tempfile.mkdtemp(prefix="kv-half.", dir="/tmp" if len(os.environ.get("TMPDIR", "/tmp")) > 60 else None))
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env |= {"HOME": str(root), "XDG_RUNTIME_DIR": str(root), "TERM": "xterm-256color", "SHELL": "/bin/sh"}
socket = str(root / "s")
(root / "program.py").write_text(PROGRAM)


def tmux(*words):
    return subprocess.run(["tmux", "-S", socket, *words], env=env, capture_output=True, text=True, check=True).stdout.strip()


class Terminal:
    """As much of a terminal as the view needs: a place for each row, and the first letter of what stands in it."""

    def __init__(self):
        self.rows, self.row, self.rest = {}, 1, b""

    def write(self, part):
        data = self.rest + part
        cut = data.rfind(b"\x1b")
        # The last control sequence may still be on its way.
        self.rest, data = (data[cut:], data[:cut]) if cut >= 0 and len(data) - cut < 12 else (b"", data)
        for at, text in re.findall(rb"(?:\x1b\[(\d+)(?:;\d+)?H)|([A-Z]{10,})", data):
            if at:
                self.row = int(at)
            else:
                self.rows[self.row] = text[:1]


def pictures(how, seconds):
    """What stood on the terminal each time that nothing more came for a moment: the letters, each with the number of its rows."""
    name = f"p-{how}"
    program = f"exec '{sys.executable}' -I '{root}/program.py' {how} {ROWS} {COLUMNS} '{root}/late-{how}'"
    begin = [] if (root / "s").exists() else ["-f", "/dev/null"]
    tmux(*begin, "new-session", "-d", "-s", name, "-x", str(COLUMNS), "-y", str(ROWS + 1), program)
    pin = tmux("display-message", "-p", "-t", f"={name}:",
               "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}")
    ours, theirs = pty.openpty()
    fcntl.ioctl(theirs, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLUMNS, 0, 0))
    view = subprocess.Popen([KOVAN, "-S", socket, "machine-join", pin, "--interactive", "--own-window", "--sight", "--smooth"], stdin=theirs,
                            stdout=theirs, stderr=theirs, env=env, start_new_session=True)
    os.close(theirs)
    seen, terminal, asked, until, still = [], Terminal(), b"", time.monotonic() + seconds, None
    try:
        while time.monotonic() < until:
            if select.select([ours], [], [], 0.015)[0]:
                part = os.read(ours, 65536)
                terminal.write(part)
                asked = (asked + part)[-4000:]
                for ask, answer in ((b"\x1b[?2004$p", b"\x1b[?2004;2$y"), (b"\x1b[?1007$p", b"\x1b[?1007;2$y"), (b"\x1b[5n", b"\x1b[0n")):
                    while ask in asked:
                        asked = asked.replace(ask, b"", 1)
                        os.write(ours, answer)
                fresh = True
                continue
            if view.poll() is not None:
                fail(f"the view ended with {view.returncode}")
            if terminal.rows and (not seen or fresh):
                letters = list(terminal.rows.values())
                seen.append({one: letters.count(one) for one in letters})
                fresh = False
                if still is None and how == "forgets":
                    still = tmux("display-message", "-p", "-t", f"={name}:", "#{synchronized_output_flag}") == "1"
        return seen, still
    finally:
        view.kill()
        view.wait()
        os.close(ours)
        subprocess.run(["tmux", "-S", socket, "kill-session", "-t", f"={name}"], env=env, capture_output=True, check=False)


def torn(seen, late=b""):
    return sum(sum(rows >= 3 for rows in one.values()) > 1 and not any(letter in late for letter in one) for one in seen)


(plain, _), (said, _), (long, _) = pictures("plain", 6), pictures("says", 6), pictures("slow", 6)
slow, longer = (f.read_bytes() if f.exists() else b"" for f in (root / "late-says", root / "late-slow"))
if max(len(slow), len(longer)) > 5:
    print(f"SKIP  half picture: this computer is too busy, {len(slow + longer)} rests took longer than the view waits")
    sys.exit()
# A computer that stalls for half a second is no fault of the view.
for _ in range(3):
    forgets, still = pictures("forgets", 3)
    if still:
        break
if len(plain) < 20 or not torn(plain):
    fail(f"without the words {torn(plain)} of {len(plain)} pictures were half ones, so this test sees nothing")
if len(said) < 20:
    fail(f"only {len(said)} pictures came")
if torn(said, slow):
    fail(f"{torn(said, slow)} of {len(said)} pictures were half ones, first {next(one for one in said if torn([one], slow))}")
if len(long) < 8 or torn(long, longer):
    fail(f"{torn(long, longer)} of {len(long)} pictures of a slow program were half ones")
if not forgets or max(forgets[-1].values()) < ROWS // 2:
    fail(f"a program that does not say that it is done is not shown: {forgets[-1:]}")
if not still:
    fail("the picture that never ends came only when tmux had forgotten the word")
print(f"PASS  half picture: 0 of {len(said)} are half ones, 0 of {len(long)} of a slow program, {torn(plain)} of {len(plain)} where it says nothing"
      f"; {torn(said) + torn(long)} left out behind {len(slow + longer)} late rests")
