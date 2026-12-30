#!/usr/bin/env python3
"""An own view that is told to end does so, also when nobody reads its terminal any more.

The program in the pane writes without a pause. A window that hangs, and has not gone, reads nothing: the view stands in the middle of a
picture then, and TERM or HUP alone does not get it out of there. How the terminal is read behind the signal:

  never    nobody reads. The view ends within seconds, and the terminal has its old settings back
  slowly   2 KB each 50 ms, far less than the view has written. All of it arrives, and the words that give the terminal back stand last:
           a slow reader is no missing one
  late     nothing for a second, and then all: the same
"""
import fcntl
import json
import os
import pty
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
ROWS, COLUMNS = 50, 200
PROGRAM = r"""
import os
n = 0
while True:
    n += 1
    os.write(1, b"\x1b[H" + b"\r\n".join(bytes([65 + (n + row) % 26]) * COLUMNS for row in range(ROWS)))
""".replace("COLUMNS", str(COLUMNS - 1)).replace("ROWS", str(ROWS - 1))
BACK = b"\x1b[?1049l"   # the screen of before
ENDS = 8


def fail(why):
    sys.exit(f"unread view: {why}")


if not shutil.which("tmux"):
    print("SKIP  unread view: no tmux")
    sys.exit()
root = Path(tempfile.mkdtemp(prefix="kv-unread.", dir="/tmp" if len(os.environ.get("TMPDIR", "/tmp")) > 60 else None))
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env |= {"HOME": str(root), "XDG_RUNTIME_DIR": str(root), "TERM": "xterm-256color", "SHELL": "/bin/sh"}
socket = str(root / "s")
(root / "program.py").write_text(PROGRAM)


def tmux(*words):
    return subprocess.run(["tmux", "-S", socket, *words], env=env, capture_output=True, text=True, check=True).stdout.strip()


def trial(how, sign):
    ours, theirs = pty.openpty()
    fcntl.ioctl(theirs, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLUMNS, 0, 0))
    before = termios.tcgetattr(theirs)
    view = subprocess.Popen([KOVAN, "-S", socket, "machine-join", pin, "--interactive", "--own-window", "--sight", "--smooth", "--last"],
                            stdin=theirs, stdout=theirs, stderr=subprocess.PIPE, env=env, start_new_session=True)
    try:
        # It shows pictures, and then nobody reads: it stands in a write that does not come back.
        seen, end = 0, time.monotonic() + 10
        while seen < 200_000 and time.monotonic() < end:
            if select.select([ours], [], [], 0.2)[0]:
                seen += len(os.read(ours, 65536))
        if seen < 200_000:
            fail(f"it has shown {seen} bytes only")
        time.sleep(1.5)
        if view.poll() is not None:
            fail(f"the view ended before it was told to: {view.stderr.read()[-300:]!r}")
        if select.select([], [theirs], [], 0)[1]:
            fail("the terminal has room for more, so the view does not stand in a write and this test sees nothing")
        if termios.tcgetattr(theirs) == before:
            fail("the terminal has its old settings while the view runs, so this test sees nothing")
        view.send_signal(sign)
        begun, last = time.monotonic(), b""
        time.sleep(1 if how == "late" else 0)
        while view.poll() is None and time.monotonic() - begun < ENDS:
            if how != "never" and select.select([ours], [], [], 0)[0]:
                last = (last + os.read(ours, 2048 if how == "slowly" else 65536))[-400:]
            time.sleep(0.05 if how != "late" else 0.002)
        took = time.monotonic() - begun
        if view.poll() is None:
            fail(f"{how}, {sign.name}: it has not ended after {ENDS} seconds")
        while how != "never" and select.select([ours], [], [], 0.2)[0]:
            last = (last + os.read(ours, 65536))[-400:]
        if how != "never" and BACK not in last:
            fail(f"{how}, {sign.name}: the terminal was not given back: {last[-120:]!r}")
        if termios.tcgetattr(theirs) != before:
            fail(f"{how}, {sign.name}: the terminal has not its old settings")
        return took
    finally:
        view.kill()
        view.wait()
        view.stderr.close()
        os.close(ours)
        os.close(theirs)


tmux("-f", "/dev/null", "new-session", "-d", "-s", "p", "-x", str(COLUMNS), "-y", str(ROWS), f"exec '{sys.executable}' -I '{root}/program.py'")
try:
    shot = subprocess.run([KOVAN, "-S", socket, "snapshot", "--json"], env=env, capture_output=True, text=True, check=True).stdout
    pin = json.loads(shot)["panes"][0]["pin"]
    pin = ".".join(str(pin[k]) for k in ("server", "started", "session", "window", "pane", "pid"))
    took = {f"{how} {sign.name}": trial(how, sign) for how, sign in (("slowly", signal.SIGTERM), ("late", signal.SIGTERM), ("never", signal.SIGTERM),
                                                                      ("never", signal.SIGHUP))}
finally:
    subprocess.run(["tmux", "-S", socket, "kill-session", "-t", "=p"], env=env, capture_output=True, check=False)
print("PASS  unread view: " + ", ".join(f"{name} {seconds:.1f} s" for name, seconds in took.items()))
