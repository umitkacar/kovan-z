#!/usr/bin/env python3
"""A pane that is smaller than the terminal of its view: the view says so once, says it again at another size, and says when it fits.

The view runs in a terminal of 60 columns and 20 rows. The size of the pane is what tmux is told, as when a phone looks at the same agent.
Nothing is said while it fits, nothing about a pane beside another one, and nothing to a window that has not asked.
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


def fail(why):
    sys.exit(f"sizes: {why}")


if not shutil.which("tmux"):
    print("SKIP  sizes: no tmux")
    sys.exit()
root = Path(tempfile.mkdtemp(prefix="kv-size.", dir="/tmp" if len(os.environ.get("TMPDIR", "/tmp")) > 60 else None))
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env |= {"HOME": str(root), "XDG_RUNTIME_DIR": str(root), "TERM": "xterm-256color", "SHELL": "/bin/sh"}
socket = str(root / "s")


def tmux(*words):
    return subprocess.run(["tmux", "-S", socket, *words], env=env, capture_output=True, text=True, check=True).stdout.strip()


class View:
    def __init__(self, pin, *flags):
        self.fd, theirs = pty.openpty()
        fcntl.ioctl(theirs, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLUMNS, 0, 0))
        self.process = subprocess.Popen([KOVAN, "-S", socket, "machine-join", pin, "--interactive", "--own-window", "--sight", *flags],
                                        stdin=theirs, stdout=theirs, stderr=theirs, env=env, start_new_session=True)
        os.close(theirs)
        self.heard = b""

    def words(self, seconds):
        """What the view says of the size within that time."""
        until, self.heard = time.monotonic() + seconds, b""
        while (left := until - time.monotonic()) > 0:
            if select.select([self.fd], [], [], left)[0]:
                try:
                    part = os.read(self.fd, 65536)
                except OSError:
                    fail(f"the view ended with {self.process.wait()}: {self.heard[-200:]!r}")
                self.heard += part
                for ask, answer in ((b"\x1b[?2004$p", b"\x1b[?2004;2$y"), (b"\x1b[?1007$p", b"\x1b[?1007;2$y"), (b"\x1b[5n", b"\x1b[0n")):
                    for _ in range(part.count(ask)):
                        os.write(self.fd, answer)
            if self.process.poll() is not None:
                fail(f"the view ended with {self.process.returncode}")
        return [tuple(map(int, found)) for found in re.findall(rb"\x1b\]5682;size;(\d+);(\d+)\x1b\\", self.heard)]

    def close(self):
        self.process.kill()
        self.process.wait()
        os.close(self.fd)


def expect(what, seen, wanted):
    if seen != wanted:
        fail(f"{what}: {seen}, wanted {wanted}")
    print(f"PASS  sizes: {what}")


tmux("-f", "/dev/null", "new-session", "-d", "-s", "one", "-x", str(COLUMNS), "-y", str(ROWS + 1), "exec sleep 600")
tmux("set-option", "-g", "window-size", "manual")
tmux("resize-window", "-t", "=one:", "-x", str(COLUMNS), "-y", str(ROWS + 1))
pin = tmux("display-message", "-p", "-t", "=one:", "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}")
view, silent = View(pin, "--present", "--sizes"), None
try:
    expect("nothing is said while it fits", view.words(2.5), [])
    tmux("resize-window", "-t", "=one:", "-x", "40", "-y", "15")
    small = tuple(map(int, tmux("display-message", "-p", "-t", "=one:", "#{pane_width} #{pane_height}").split()))
    expect("a smaller one is said once, with its size", view.words(3), [small])
    tmux("resize-window", "-t", "=one:", "-x", "30", "-y", "15")
    expect("another size is said again", view.words(3), [(30, small[1])])
    tmux("resize-window", "-t", "=one:", "-x", str(COLUMNS), "-y", str(ROWS + 1))
    expect("and that it fits again", view.words(3), [(0, 0)])
    silent = View(pin, "--present")
    silent.words(1)
    tmux("resize-window", "-t", "=one:", "-x", "40", "-y", "15")
    expect("a window that has not asked hears nothing", silent.words(2.5), [])
finally:
    view.close()
    if silent:
        silent.close()
    subprocess.run(["tmux", "-S", socket, "kill-session", "-t", "=one"], env=env, capture_output=True, check=False)
