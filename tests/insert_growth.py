#!/usr/bin/env python3
"""A growing glyph must not eat the next character of an edited command."""
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import time
import tty

warning = "\u26a0"
wide = warning + "\ufe0f"
clock = ["% " + warning + "10:15" + "\b" * 5, "\b" + warning, "\ufe0f\033[5C"]
cases = [
    ("insert", ["10:15 build\r\033[4h" + warning, "\ufe0f \033[4l"], wide + " 10:15 build"),
    ("flag", ["10:15\r\033[4h🇯🇵 \033[4l"], "🇯🇵 10:15"),
    ("shell", clock, "% " + wide + "10:15"),
    ("next key", clock + ["!"], "% " + wide + "10:15!"),
    ("full redraw", clock + ["\r\033[2K% " + wide + "10:15"], "% " + wide + "10:15"),
    ("redraw", [warning + " old text here\r" + wide + " new text"], wide + " new texthere"),
    ("absolute", [warning + " one two\033[1G" + wide + " three\033[K"], wide + " three"),
    ("overwrite", ["abcd\r" + wide], wide + "cd"),
    ("accent", ["xy\r\033[4he\u0301\033[4l"], "e\u0301xy"),
    ("wide suffix", ["界ab\r\033[4h" + wide + "\033[4l"], wide + "界ab"),
    ("wide at edge", ["a" * 37 + "界\r\033[4h" + wide + "\033[4l"], wide + "a" * 37),
    ("different base", ["x12\b\b\b" + wide], wide + "2"),
    ("backspace at left margin", [warning + "12\r\b" + wide], wide + "2"),
]


def write_rows():
    tty.setraw(0)
    for y, (_, steps, _) in enumerate(cases, 1):
        os.write(1, f"\033[{y};1H".encode())
        for step in steps:
            # Wait for the core to have parsed each part, including the base.
            os.write(1, step.encode() + b"\033[6n")
            reply = b""
            while not reply.endswith(b"R"):
                if not select.select([0], [], [], 2)[0]:
                    raise TimeoutError("cursor reply")
                reply += os.read(0, 64)
    os.write(1, b"\r\nREADY")
    select.select([0], [], [], 10)


def test_growth():
    core = str(Path(sys.argv[1]).absolute())
    root = Path(tempfile.mkdtemp(prefix="grow-"))
    env = dict(HOME=str(root), PATH="/usr/bin:/bin", LC_ALL="C.UTF-8", TERM="xterm-256color")
    server = (core, "-u", "-S", str(root / "s"), "-f", "/dev/null")

    def run(*args):
        return subprocess.check_output(server + args, cwd=root, env=env, timeout=5).decode()

    run("new-session", "-d", "-s", "edit", "-x", "40", "-y", str(len(cases) + 2),
        sys.executable, "-IB", str(Path(__file__).absolute()), "--writer")
    try:
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            rows = run("capture-pane", "-p", "-t", "edit:").splitlines()
            if "READY" in rows:
                break
            time.sleep(0.03)
        else:
            raise TimeoutError(rows)
        failures = []
        for y, (name, _, expected) in enumerate(cases):
            if rows[y] != expected:
                failures.append(f"{name}: wanted {expected!r}, got {rows[y]!r}")
        if failures:
            raise AssertionError("\n".join(failures))
        print(f"PASS {len(cases)} command-line edits and redraws")
    finally:
        run("kill-session", "-t", "edit")


if __name__ == "__main__":
    if sys.argv[1] == "--writer":
        write_rows()
    else:
        test_growth()
