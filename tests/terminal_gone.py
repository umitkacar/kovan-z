#!/usr/bin/env python3
"""A page ends with its terminal, also when nobody tells it (src/raw.rs). A tab that is closed, a line that breaks: the system says so
by SIGHUP, but nohup and some services have it ignored, and then a page read its keys for ever and took a whole processor.

Each page stands in a terminal of its own, which goes. The sidebar and the panes of the demo begin only inside of tmux and are not here."""
import os
import pty
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

KOVAN = os.path.realpath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
CORE = shutil.which("tmux")
base = os.path.realpath(os.environ.get("TMPDIR") or "/tmp")
ROOT = Path(tempfile.mkdtemp(prefix="kv-gone.", dir=base if len(base) <= 60 else "/tmp"))
(ROOT / "run").mkdir(mode=0o700)
S = str(ROOT / "run/s")
ENV = {"PATH": os.environ["PATH"], "HOME": str(ROOT), "XDG_CONFIG_HOME": str(ROOT / "config"), "XDG_STATE_HOME": str(ROOT / "state"),
       "XDG_RUNTIME_DIR": str(ROOT / "run"), "TMUX_TMPDIR": str(ROOT / "run"), "SHELL": "/bin/sh", "TERM": "xterm-256color", "LANG": "en_US.UTF-8",
       "KOVAN_LANGUAGE": "en"}
RAW = b"\x1b[?1049h"   # each page has a screen of its own


def fail(why):
    print(f"FAIL terminal_gone.py: {why}", file=sys.stderr)
    sys.exit(1)


def run(*args):
    done = subprocess.run([str(a) for a in args], env=ENV, capture_output=True, text=True, timeout=30)
    if done.returncode:
        fail(f"{args}: {done.stderr}")
    return done.stdout.strip()


def alive(pid):
    return os.waitpid(pid, os.WNOHANG)[0] == 0


def begin(words, ignored):
    """The page, when it shows itself."""
    pid, fd = pty.fork()
    if not pid:
        signal.signal(signal.SIGHUP, signal.SIG_IGN if ignored else signal.SIG_DFL)
        os.chdir(ROOT / "project")
        os.execve(KOVAN, [KOVAN, *words], ENV)
    seen, end = b"", time.monotonic() + 10
    os.set_blocking(fd, False)
    while RAW not in seen and time.monotonic() < end:
        try:
            seen += os.read(fd, 65536)
        except BlockingIOError:
            time.sleep(0.02)
        except OSError:
            break
    if RAW not in seen:
        fail(f"{words}: it did not show itself: {seen[-300:]!r}")
    # It reads its keys by now, and nothing has ended it.
    for _ in range(10):
        time.sleep(0.05)
        try:
            os.read(fd, 65536)
        except OSError:
            pass
    if not alive(pid):
        fail(f"{words}: it ended while its terminal was there")
    return pid, fd


project = ROOT / "project"
project.mkdir()
(ROOT / ".gitconfig").write_text("[user]\n\tname = Someone\n\temail = someone@example.com\n")
run("git", "-C", project, "init", "-q")
(project / "a").write_text("one\n")
run("git", "-C", project, "add", "a")
run("git", "-C", project, "commit", "-qm", "one")
(project / "a").write_text("two\n")
run(CORE, "-S", S, "-f", "/dev/null", "new-session", "-d", "-s", "a", "-x", "80", "-y", "24", "/bin/cat")
pin = run(CORE, "-S", S, "display-message", "-pt", "=a:", "#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}")
pin = pin.translate({ord(c): None for c in "@$%"})
PAGES = {"home": ["-S", S, "home"], "desk": ["-S", S, "desk"], "board": ["-S", S, "board"], "settings": ["settings", "--screen"], "review": ["review"],
         "find": ["-S", S, "find", pin, "--follow-pane"]}
left = []
try:
    for name, words in PAGES.items():
        for ignored in (False, True):
            left[:] = begin(words, ignored)
            os.close(left[1])
            for _ in range(60):
                if not alive(left[0]):
                    left.clear()
                    break
                time.sleep(0.05)
            else:
                fail(f"{name}: its terminal has gone{' and SIGHUP is ignored' if ignored else ''}, and it runs on")
    print(f"PASS  {', '.join(PAGES)}: each ends with its terminal, also when nobody hears that it went")
finally:
    if left:
        os.kill(left[0], signal.SIGKILL)
        os.waitpid(left[0], 0)
    run(CORE, "-S", S, "kill-session", "-t", "=a")
