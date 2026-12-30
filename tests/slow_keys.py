#!/usr/bin/env python3
"""Keys behind a picture that a slow terminal takes long to take.

The program in the pane writes a line every 20 ms, and the terminal around the own view takes 30 kB in a second. Each picture stands in the
way for a while then. The keys that came meanwhile go to the program together, and not one behind each picture: a hand that types 30
letters in two seconds is not followed for ten more. What it types comes whole and in order, and the pictures go on.
"""
import fcntl
import os
import pty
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

KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
ROOM = 30_000  # bytes in a second
TEXT = b"abcdefghijklmnopqrstuvwxyzabcd"
LATE = 6.0  # seconds behind the last key; it was ten, and is a part of one
PROGRAM = """
import os, select, sys, time, tty
tty.setraw(0)
typed, at, n = open(sys.argv[1], "ab", 0), time.time(), 0
while True:
    if select.select([0], [], [], max(0, at - time.time()))[0]:
        typed.write(os.read(0, 4096))
    if time.time() >= at:
        at, n = time.time() + 0.02, n + 1
        os.write(1, b"%06d " % n + bytes(65 + (n * 7 + i * i) % 26 for i in range(120)) + b"\\r\\n")
"""


def fail(why):
    sys.exit(f"slow keys: {why}")


if not shutil.which("tmux"):
    print("SKIP  slow keys: no tmux")
    sys.exit()
root = Path(tempfile.mkdtemp(prefix="kv-slowkeys.", dir="/tmp" if len(os.environ.get("TMPDIR", "/tmp")) > 60 else None))
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env |= {"HOME": str(root), "XDG_RUNTIME_DIR": str(root), "TERM": "xterm-256color", "SHELL": "/bin/sh"}
typed, socket = root / "typed", str(root / "s")


def tmux(*words):
    return subprocess.run(["tmux", "-S", socket, *words], env=env, capture_output=True, text=True, check=True).stdout.strip()


(root / "program.py").write_text(PROGRAM)
tmux("-f", "/dev/null", "new-session", "-d", "-s", "busy", "-x", "141", "-y", "180", f"exec '{sys.executable}' -I '{root}/program.py' '{typed}'")
view, over = None, threading.Event()
try:
    pin = tmux("display-message", "-p", "-t", "=busy:", "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}")
    ours, theirs = pty.openpty()
    fcntl.ioctl(theirs, termios.TIOCSWINSZ, struct.pack("HHHH", 180, 141, 0, 0))
    view = subprocess.Popen([KOVAN, "-S", socket, "machine-join", pin, "--interactive", "--own-window"], stdin=theirs, stdout=theirs, stderr=theirs,
                            env=env, start_new_session=True)
    os.close(theirs)
    taken = []

    def terminal():
        seen = b""
        while not over.is_set():
            if not select.select([ours], [], [], 0.05)[0]:
                continue
            try:
                part = os.read(ours, ROOM // 50)
            except OSError:
                return
            time.sleep(len(part) / ROOM)
            taken.append((time.monotonic(), len(part)))
            seen = (seen + part)[-4000:]
            for ask, answer in ((b"\x1b[?2004$p", b"\x1b[?2004;2$y"), (b"\x1b[?1007$p", b"\x1b[?1007;2$y"), (b"\x1b[5n", b"\x1b[0n")):
                while ask in seen:
                    seen = seen.replace(ask, b"", 1)
                    os.write(ours, answer)

    reader = threading.Thread(target=terminal, daemon=True)
    reader.start()
    time.sleep(6)
    begun = time.monotonic()
    for letter in TEXT:
        os.write(ours, bytes([letter]))
        time.sleep(0.06)
    hand = time.monotonic()
    while time.monotonic() - hand < 30 and (not typed.exists() or typed.stat().st_size < len(TEXT)):
        if view.poll() is not None:
            fail(f"the view ended with {view.returncode}")
        time.sleep(0.02)
    late = time.monotonic() - hand
    if typed.read_bytes() != TEXT:
        fail(f"{typed.read_bytes()!r} came after {late:.1f} s")
    # The test itself: the line was full while the hand typed, so that each picture was in the way. And the pictures went on.
    shown = sum(size for at, size in taken if begun <= at <= hand) / (hand - begun)
    if shown < ROOM / 3:
        fail(f"only {shown:.0f} bytes a second were shown, so nothing was in the way")
    if late > LATE:
        fail(f"the last letter came {late:.1f} s behind the hand")
    print(f"PASS  slow keys: whole and in order, the last {late:.1f} s behind the hand, at {shown / 1000:.0f} kB a second")
finally:
    over.set()
    if view and view.poll() is None:
        view.kill()
        view.wait()
    subprocess.run(["tmux", "-S", socket, "kill-session", "-t", "=busy"], env=env, capture_output=True, check=False)
