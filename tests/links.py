#!/usr/bin/env python3
"""The address behind words comes through a view that is asked for it: `machine-join ... --own-window --links`. Run from the project root.

A shell on a private server writes words with an address behind them, as programs do (OSC 8). A real view of KOVAN stands in a terminal of this
test, once with the flag and once without. KOVAN_BIN names the program.
"""
import fcntl
import json
import os
import pathlib
import pty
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
root = pathlib.Path(tempfile.mkdtemp(prefix="kv-li-", dir=os.environ.get("TMPDIR") or "/tmp")).resolve()
SOCKET = str(root / "s")
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env.update(KOVAN_LANGUAGE="en", HOME=str(root), XDG_STATE_HOME=str(root / "state"), XDG_RUNTIME_DIR=str(root), SHELL="/bin/sh", TERM="xterm-256color", LC_ALL="C.UTF-8")
WEB = "https://a.example/way?x=m;1"


def tmux(*words):
    return subprocess.run([TMUX, "-S", SOCKET, *words], env=env, capture_output=True, text=True, timeout=20).stdout.strip()


def fail(*why):
    print("FAIL", *why, file=sys.stderr)
    tmux("kill-session", "-t", "=w")
    sys.exit(1)


def seen(pin, wanted, *flags, keys=b""):
    """What the view has written until `wanted` stands in it, and a moment longer."""
    child, master = pty.fork()
    if not child:
        os.execve(KOVAN, [KOVAN, "-S", SOCKET, "machine-join", pin, "--interactive", "--own-window", "--follow-pane", *flags], env)
    fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", 12, 60, 0, 0))
    out, end, sent = b"", time.monotonic() + 20, False
    while time.monotonic() < end:
        if select.select([master], [], [], 0.1)[0]:
            try:
                new = os.read(master, 65536)
            except OSError:
                break
            out += new
            # A terminal answers the question behind the first words of the view.
            for _ in range(new.count(b"\x1b[5n")):
                os.write(master, b"\x1b[0n")
        if keys and not sent and b"ready" in out:
            sent = True
            out = b""
            os.write(master, keys)
        if wanted in out and (sent or not keys) and end - time.monotonic() > 1:
            end = time.monotonic() + 1
    os.close(master)
    os.waitpid(child, 0)
    if wanted not in out:
        fail("not seen:", wanted, flags, out[-600:])
    return out


words = root / "words"
words.write_text(
    "\x1b]8;id=9;%s\x1b\\the report\x1b]8;;\x1b\\ and \x1b]8;;file:///etc/hosts\x1b\\a file\x1b]8;;\x1b\\ behind\n" % WEB)
tmux("-f", "/dev/null", "new-session", "-d", "-s", "w", "-x", "60", "-y", "12", "cat %s; seq 1 40; cat %s; echo ready; exec cat" % (words, words))
try:
    flags = json.loads(subprocess.run([KOVAN, "-S", SOCKET, "snapshot", "--views"], env=env, capture_output=True, text=True, timeout=20).stdout)
    if "--links" not in flags["own_view"]:
        fail("nobody can know that there is --links", flags["own_view"])
    pin = tmux("display-message", "-p", "-t", "=w:", "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}")
    alone = subprocess.run([KOVAN, "-S", SOCKET, "machine-join", pin, "--interactive", "--links"], env=env, capture_output=True, text=True, timeout=20)
    if alone.returncode == 0 or "need --own-window" not in alone.stderr:
        fail("--links alone:", alone.stderr)

    link = ("\x1b]8;;%s\x1b\\" % WEB).encode()
    with_them = seen(pin, b"ready", "--links")
    if link + b"the report\x1b]8;;\x1b\\ and a file behind" not in with_them:
        fail("the address did not come through:", with_them[-900:])
    if b"hosts" in with_them:
        fail("an address that is not of the web came through")
    without = seen(pin, b"ready")
    if b"]8;" in without or b"the report and a file behind" not in without:
        fail("nobody asked for the address:", without[-900:])
    # Shift+Home leads to the first line, far above the screen.
    if link + b"the report" not in seen(pin, b"the report", "--links", keys=b"\x1b[1;2H"):
        fail("a line of the past has lost its address")
finally:
    tmux("kill-session", "-t", "=w")
print("PASS  the address behind words comes through where it is wanted, and no other")
