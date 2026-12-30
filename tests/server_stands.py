#!/usr/bin/env python3
"""The server of a view stands still for some seconds, as on a computer under load. The agent in it lives on, and so does the view.

A private tmux server is stopped for five seconds while somebody looks at a pane through the own view, and goes on then. The view is
still there, the last picture stood meanwhile, and what the program writes afterwards comes. A key that is typed behind it arrives.
"""
import fcntl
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
STILL = 5  # seconds; one question waits for three


def fail(why):
    sys.exit(f"server stands: {why}")


if not shutil.which("tmux"):
    print("SKIP  server stands: no tmux")
    sys.exit()
root = Path(tempfile.mkdtemp(prefix="kv-stands.", dir="/tmp" if len(os.environ.get("TMPDIR", "/tmp")) > 60 else None))
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env |= {"HOME": str(root), "XDG_RUNTIME_DIR": str(root), "TERM": "xterm-256color", "SHELL": "/bin/sh"}
socket = str(root / "s")


def tmux(*words):
    return subprocess.run(["tmux", "-S", socket, *words], env=env, capture_output=True, text=True, check=True, timeout=20).stdout.strip()


tmux("-f", "/dev/null", "new-session", "-d", "-s", "still", "-x", "60", "-y", "12", f"echo BEFORE; exec cat > '{root}/typed'")
server = int(tmux("display-message", "-p", "#{pid}"))
view, seen = None, b""
try:
    pin = tmux("display-message", "-p", "-t", "=still:",
               "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}")
    ours, theirs = pty.openpty()
    fcntl.ioctl(theirs, termios.TIOCSWINSZ, struct.pack("HHHH", 11, 60, 0, 0))
    view = subprocess.Popen([KOVAN, "-S", socket, "machine-join", pin, "--interactive", "--own-window"], stdin=theirs, stdout=theirs,
                            stderr=theirs, env=env, start_new_session=True)
    os.close(theirs)

    def until(word, seconds):
        """Reads what the view writes until WORD has come, answers its questions, and says how it ended if it has."""
        global seen
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if word and word in seen:
                return
            if select.select([ours], [], [], 0.05)[0]:
                try:
                    part = os.read(ours, 65536)
                except OSError:
                    part = b""
                seen += part
                for ask, answer in ((b"\x1b[?2004$p", b"\x1b[?2004;2$y"), (b"\x1b[?1007$p", b"\x1b[?1007;2$y"), (b"\x1b[5n", b"\x1b[0n")):
                    if ask in part:
                        os.write(ours, answer)
            if view.poll() is not None:
                fail(f"the view ended with {view.returncode}: {seen[-200:]!r}")
        if word:
            fail(f"{word!r} did not come within {seconds} s: {seen[-200:]!r}")

    until(b"BEFORE", 10)
    os.kill(server, signal.SIGSTOP)
    try:
        until(None, STILL)
    finally:
        os.kill(server, signal.SIGCONT)
    os.write(ours, b"behind it\r")
    until(b"behind it", 10)
    for _ in range(100):
        if (root / "typed").read_bytes() == b"behind it\n":
            break
        time.sleep(0.05)
    else:
        fail(f"typed was {(root / 'typed').read_bytes()!r}")
    print(f"PASS  server stands: {STILL} s without an answer, the view stayed, and the key behind it arrived once")
finally:
    if view and view.poll() is None:
        view.kill()
        view.wait()
    subprocess.run(["tmux", "-S", socket, "kill-session", "-t", "=still"], env=env, capture_output=True, check=False, timeout=20)
