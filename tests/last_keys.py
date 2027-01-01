#!/usr/bin/env python3
"""A view that ends because tmux does not answer says whether the last keys may be lost: only where somebody has typed and nothing has been seen behind it.
KOVAN_BIN is the program. Each case has a server of its own, and all run beside each other; the longest waits half a minute.

    python3 tests/last_keys.py
"""
import fcntl
import os
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
from pathlib import Path

BIN = Path(os.environ.get("KOVAN_BIN", "target/debug/kovan")).absolute()
TMUX = next(file for file in (BIN.parent / "core/tmux", BIN.parent.parent / "core/tmux", BIN.parent.parent / "lib/kovan/tmux") if file.exists())
base = os.environ.get("TMPDIR", "/tmp")
ROOT = Path(tempfile.mkdtemp(prefix="kv-lk.", dir=base if len(base) <= 40 else "/tmp")).resolve()
ENV = {"HOME": str(ROOT), "PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "SHELL": "/bin/sh", "TERM": "xterm-256color", "TMPDIR": str(ROOT),
       "TMUX_TMPDIR": str(ROOT), "XDG_RUNTIME_DIR": str(ROOT), "XDG_STATE_HOME": str(ROOT), "KOVAN_LANGUAGE": "en"}
LATE = "did not answer in time"
SAYS = {"en": "Your last input may not have arrived. Reopen the view and check the prompt and recent output before sending it again.",
        "tr": "Son gönderdikleriniz ulaşmamış olabilir. Yeniden göndermeden önce görünümü yeniden açın, yazı satırına ve son çıktıya bakın."}
ASKED = re.compile(rb"\x1b\[\?2004(?P<marks>[hl])|\x1b\[\?(?P<mode>\d+)\$p|\x1b\[(?P<row>\d+);(?P<column>\d+)H\x1b\[6n|\x1b\[5n")
FORM = "#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}"


class View:
    """a server with one pane that shows what is typed, and a view of it in a terminal of its own"""

    def __init__(self, name, language="en", halts_behind=None):
        self.socket, self.seen, self.env = ROOT / name, b"", {**ENV, "KOVAN_LANGUAGE": language}
        # There is a past to look back to.
        first = "i=0; while [ $i -lt 60 ]; do echo line $i; i=$((i+1)); done; " if halts_behind else ""
        self.tmux("-f", "/dev/null", "new-session", "-d", "-s", "studio", "-x", "90", "-y", "24", "/bin/sh", "-c",
                  f"{first}printf '\\033[?2004h'; exec cat")
        pin, pane = self.tmux("display-message", "-p", "-t", "studio:", f"{FORM} #{{pane_pid}}").split()
        self.server, self.pane = int(pin.split(".")[0]), int(pane)
        program = BIN
        if halts_behind:
            program = self.between(halts_behind)
            self.env["KOVAN_ASK_BY_PROGRAM"] = "1"
        words = [str(program), "-S", str(self.socket), "machine-join", pin.translate(str.maketrans("", "", "@$%")), "--interactive", "--own-window", "--follow-pane"]
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            # A new one has no size, and nothing can be drawn in it.
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("4H", 24, 90, 0, 0))
            os.execve(program, words, self.env)
        self.code, self.answered, self.marks = None, 0, False
        # Before the view stands the terminal itself shows what somebody types, and that is no picture of ours.
        self.until(lambda: b"\x1b[?1049h" in self.seen, "the view does not begin")
        self.rest(1)
        assert self.shows(b"ready"), f"the view shows nothing: {self.seen[-600:]!r}"
        self.rest(1)

    def between(self, letter):
        """An installation whose tmux halts the server when that has said "ok" to this letter."""
        place = ROOT / f"{self.socket.name}-between"
        program, core = place / "bin/kovan", place / "lib/kovan/tmux"
        for file in (program, core):
            file.parent.mkdir(parents=True)
        program.write_bytes(BIN.read_bytes())
        core.write_text(f'''#!/bin/sh
case "$*" in *source-file*) ;; *) exec "{TMUX}" "$@";; esac
asked=$(cat)
printf '%s\\n' "$asked" | "{TMUX}" "$@"
ended=$?
case "$asked" in *" -H {letter.hex()} ;"*) kill -STOP {self.server};; esac
exit $ended
''')
        for file in (program, core):
            file.chmod(0o755)
        return program

    def tmux(self, *words):
        return subprocess.run([TMUX, "-S", self.socket, *map(str, words)], env=self.env, capture_output=True, text=True, timeout=30, stdin=subprocess.DEVNULL).stdout.strip()

    def types(self, keys):
        os.write(self.fd, keys)

    def read(self, seconds):
        if select.select([self.fd], [], [], seconds)[0]:
            try:
                data = os.read(self.fd, 65536)
            except OSError:
                data = b""
            self.seen += data
            self.answer()
            return bool(data)
        return True

    def answer(self):
        """What every terminal says when it is asked. Without that a view that ends has to wait for what may still be on its way."""
        said = b""
        for word in ASKED.finditer(self.seen, self.answered):
            self.answered = word.end()
            if word["marks"]:
                self.marks = word["marks"] == b"h"
            elif word["mode"]:
                on = word["mode"] == b"2004" and self.marks
                said += b"\x1b[?%s;%d$y" % (word["mode"], 1 if on else 2)
            elif word["row"]:
                said += b"\x1b[%s;%sR" % (word["row"], word["column"])
            else:
                said += b"\x1b[0n"
        try:
            os.write(self.fd, said)
        except OSError:
            pass  # the view has ended

    def rest(self, seconds):
        end = time.monotonic() + seconds
        while time.monotonic() < end and self.read(.05):
            pass

    def until(self, find, words, seconds=20):
        end = time.monotonic() + seconds
        while not find():
            if time.monotonic() > end or not self.read(.05):
                raise AssertionError(f"{words}: {self.seen[-600:]!r}")

    def ends(self, seconds=60):
        """What it says when it has ended, and how long that took."""
        begun, mark = time.monotonic(), len(self.seen)
        while time.monotonic() - begun < seconds and self.read(.05):
            pass
        done, state = os.waitpid(self.pid, os.WNOHANG)
        for _ in range(100):
            if done:
                break
            time.sleep(.05)
            done, state = os.waitpid(self.pid, os.WNOHANG)
        assert done, f"it does not end: {self.seen[-600:]!r}"
        self.code = os.waitstatus_to_exitcode(state)
        return self.seen[mark:].decode(errors="replace"), time.monotonic() - begun

    def shows(self, word):
        # One letter behind the other, as a hand does it: many at once could be a paste.
        for letter in word:
            mark = len(self.seen)
            self.types(bytes([letter]))
            self.until(lambda: letter in self.seen[mark:], f"{word} is not shown")
        return True

    def halt(self):
        os.kill(self.server, signal.SIGSTOP)

    def close(self):
        try:
            os.kill(self.server, signal.SIGCONT)
        except ProcessLookupError:
            pass  # it has ended with its last pane
        if self.code is None:
            os.kill(self.pid, signal.SIGKILL)
            os.waitpid(self.pid, 0)
        self.tmux("-N", "kill-server")


def warned(view, language="en", late=LATE):
    said, took = view.ends()
    assert view.code == 1 and late in said, f"it has not ended by the time: {view.code} {said[-400:]!r}"
    assert SAYS[language] in said, f"the last keys are not named: {said[-400:]!r}"
    assert said.index(late) < said.index(SAYS[language]), f"the reason comes first: {said[-400:]!r}"
    assert "all the same" not in said, f"two sentences on one thing: {said[-400:]!r}"
    return took


def quiet(view, reason=LATE):
    said, took = view.ends()
    assert view.code == 1 and reason in said, f"another end: {view.code} {said[-400:]!r}"
    assert not any(text in said for text in SAYS.values()), f"keys are named, and there were none: {said[-400:]!r}"
    return took


def letter(view):
    """a letter while tmux stands still"""
    view.halt()
    view.types(b"a")
    took = warned(view)
    assert took < 20, f"a key that nobody answers holds the view for {took:.0f} s"


def enter(view):
    """an Enter alone"""
    view.halt()
    view.types(b"\r")
    warned(view)


def turkish(view):
    """a letter, in Turkish"""
    view.halt()
    view.types(b"a")
    warned(view, "tr")


def while_it_waits(view):
    """a letter in the last look, when the view has waited for nearly half a minute and takes no key any more"""
    view.halt()
    view.rest(29)
    view.types(b"a")
    warned(view)


def paste(view):
    """a paste with its marks"""
    view.halt()
    view.types(b"\x1b[200~some words\x1b[201~")
    warned(view)


def nobody(view):
    """what was typed has been seen, and nobody types while tmux stands still"""
    view.shows(b"before")
    view.rest(1)
    view.halt()
    took = quiet(view)
    assert took > 20, f"the view has waited for {took:.0f} s only"


def mouse(view):
    """a report of the mouse is no key"""
    view.halt()
    view.types(b"\x1b[<0;5;5M")
    quiet(view)


def program(view):
    """the program in the pane has ended: that is said, and nothing of keys"""
    view.types(b"a")
    os.kill(view.pane, signal.SIGKILL)
    quiet(view, "has ended")


def wheel(view):
    """a letter that tmux has taken and nobody has seen, and then a turn of the wheel: that is for the view alone, and the letter is still open"""
    mark = len(view.seen)
    view.types(b"z")
    view.rest(5)
    # The view lives, for looks may fail for a while. So tmux has said "ok" to the letter, and no picture came behind it.
    assert os.waitpid(view.pid, os.WNOHANG)[0] == 0 and b"z" not in view.seen[mark:], "that moment was not met, so this row shows nothing"
    view.types(b"\x1b[<64;5;5M")
    warned(view, late="timed out")  # asked by its program KOVAN says it so


CASES = [letter, enter, turkish, while_it_waits, paste, nobody, mouse, program, wheel]
only = [word.removeprefix("only=") for word in sys.argv[1:] if word.startswith("only=")]
results = {}


def play(case):
    view = None
    try:
        view = View(case.__name__, "tr" if case is turkish else "en", b"z" if case is wheel else None)
        case(view)
        results[case] = None
    except Exception as why:  # noqa: BLE001  a case that breaks is red, whatever it breaks by
        results[case] = f"{type(why).__name__}: {why}"
    finally:
        if view is not None:
            view.close()


chosen = [case for case in CASES if not only or case.__name__ in only]
threads = []
for case in chosen:
    threads.append(threading.Thread(target=play, args=(case,)))
    threads[-1].start()
    time.sleep(.3)
for thread in threads:
    thread.join()
for case in chosen:
    print(f"{'PASS' if results[case] is None else 'FAIL'}  {case.__name__}: {case.__doc__}" + (f"\n      {results[case]}" if results[case] else ""))
sys.exit(any(results[case] for case in chosen))
