#!/usr/bin/env python3
"""A view with --fresh-input takes the keys of a hand while the program writes without a pause. Run from the project root.

A key is sent only when tmux has written nothing since the look that it was judged by. A program at work writes in between again and again, and
that is no reason to refuse a key: the same question stands there, or none. So KOVAN asks again for a moment. What must stay refused is a key
for a question that has changed meanwhile.

The program is a stand-in that draws as an agent does while it answers. This script stands for the window: it answers each picture with its
receipt. KOVAN_BIN names the program.
"""
import fcntl
import json
import os
import pathlib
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
import threading
import time
import tty

KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
CORE = os.path.join(os.path.dirname(KOVAN), "core", "tmux")
BESIDE = os.path.join(os.path.dirname(os.path.dirname(KOVAN)), "lib", "kovan", "tmux")
TMUX = next((t for t in (CORE, BESIDE) if os.path.exists(t)), None) or shutil.which("tmux")
LINE = "please do not delete the old folder here"
PASTE = b"\x1b[200~" + b"".join(b"row %02d of a paste\r" % i for i in range(12)) + b"\x1b[201~"

PROGRAM = r'''
import os, select, sys, time, tty
place, pause, whole = sys.argv[1], float(sys.argv[2]), sys.argv[3] == "whole"
tty.setraw(0)
heard = open(place + "/heard", "ab", buffering=0)
os.write(1, b"\x1b[?2004h\x1b[2J")
n = 0
while True:
    n += 1
    rows = "".join(f"\x1b[{y};1H row {n + y} of a long answer that goes on and on \x1b[K" for y in range(1, 9))
    if os.path.exists(place + "/ask"):
        rows += "\x1b[10;1H Do you want to proceed?\x1b[11;1H \u276f 1. Yes\x1b[12;1H   2. No\x1b[14;1H Esc to cancel"
    os.write(1, (("\x1b[?2026h" if whole else "") + rows + ("\x1b[?2026l" if whole else "")).encode())
    if select.select([0], [], [], pause)[0]:
        heard.write(os.read(0, 65536))
'''

# Says how much it has heard, and shows a kept question when it is told to.
QUIET = r'''
import os, select, sys, time, tty
place, screen = sys.argv[1:3]
tty.setraw(0)
heard = open(place + "/heard", "ab", buffering=0)
os.write(1, b"\x1b[?2004h\x1b[2J\x1b[H ready")
n, dips, asked = 0, 0, False
while True:
    if select.select([0], [], [], 0.02)[0]:
        got = os.read(0, 65536)
        heard.write(got)
        n += len(got)
        if not asked:
            os.write(1, b"\r %d letters" % n)
    if os.path.exists(f"{place}/dip-{dips}"):
        os.write(1, b"\x1b[?2004l")
        open(f"{place}/dipped-{dips}", "w").close()
        dips += 1
        time.sleep(0.15)
        os.write(1, b"\x1b[?2004h")
    if not asked and os.path.exists(place + "/ask"):
        asked = True
        os.write(1, b"\x1b[2J\x1b[H" + open(screen, "rb").read().rstrip(b"\n").replace(b"\n", b"\r\n"))
'''

# Begins without paste marks, and a moment later it wants them and has a question.
BEGINS = r'''
import os, signal, sys, time, tty
# script(1) keeps its terminal open, so nothing else would end this one.
signal.alarm(10)
tty.setraw(0)
time.sleep(0.12)
os.write(1, b"\x1b[?2004h\x1b[2J\x1b[H Bash command\r\n\r\n   cat notes.txt\r\n\r\n Do you want to proceed?\r\n \xe2\x9d\xaf 1. Yes\r\n   2. No\r\n\r\n Esc to cancel")
open(sys.argv[1] + "/stands", "w").close()
while True:
    open(sys.argv[1] + "/heard", "ab", buffering=0).write(os.read(0, 65536))
'''

# Is called as Codex is, and writes down when each key came.
CLOCK = r'''
import json, os, pathlib, sys, time, tty
pathlib.Path("/proc/self/comm").write_text("codex")
tty.setraw(0)
os.write(1, b"\x1b[?2004h\x1b[2J\x1b[H ready")
heard = open(sys.argv[1] + "/clock", "a", buffering=1)
while True:
    got = os.read(0, 65536)
    heard.write(json.dumps([time.monotonic(), got.decode()]) + "\n")
    os.write(1, b"\r\n" if got == b"\r" else got)
'''

# Is called as Codex is. So long behind the last letter of a word it has a question, and behind a `1` it has the next one.
ASKS = r'''
import os, pathlib, sys, time, tty
place, screen, first, slow = sys.argv[1], open(sys.argv[2], encoding="utf-8").read().rstrip("\n"), sys.argv[3] in ("first", "now"), sys.argv[3] == "half"
pathlib.Path("/proc/self/comm").write_text("codex")
tty.setraw(0)
heard = open(place + "/heard", "ab", buffering=0)

def show(text):
    os.write(1, ("\x1b[2J\x1b[H" + text.replace("\n", "\r\n")).encode())

os.write(1, b"\x1b[?2004h")
show(screen if first else "ready")
got = b""
while True:
    new = os.read(0, 65536)
    got += new
    heard.write(new)
    if got.endswith(b"there" if not first else b"1"):
        time.sleep(0.06 if sys.argv[3] != "now" else 0)
        if slow:
            # The picture is begun, and its question comes with the rest of it a quarter of a second later.
            lines = screen.replace("\n", "\r\n").split("\r\n")
            os.write(1, ("\x1b[?2026h\x1b[2J\x1b[H" + "\r\n".join(lines[:5])).encode())
            time.sleep(0.25)
            os.write(1, ("\r\n" + "\r\n".join(lines[5:]) + "\x1b[?2026l").encode())
        else:
            show(screen.replace("head -40", "head -41") if first else screen)
'''

root = pathlib.Path(tempfile.mkdtemp(prefix="kv-fb-", dir=os.environ.get("TMPDIR") or "/tmp")).resolve()
os.chmod(root, 0o700)
(root / "program.py").write_text(PROGRAM, encoding="utf-8")
(root / "quiet.py").write_text(QUIET, encoding="utf-8")
(root / "begins.py").write_text(BEGINS, encoding="utf-8")
(root / "clock.py").write_text(CLOCK, encoding="utf-8")
(root / "other.py").write_text(CLOCK.replace('pathlib.Path("/proc/self/comm").write_text("codex")', ""), encoding="utf-8")
(root / "asks.py").write_text(ASKS, encoding="utf-8")
env = {"PATH": "/usr/bin:/bin", "TERM": "xterm-256color", "LANG": "C.UTF-8", "HOME": str(root), "TMPDIR": str(root), "SHELL": "/bin/sh",
       "XDG_RUNTIME_DIR": str(root), "XDG_STATE_HOME": str(root / "state")}
failures = []


class View:
    """One pane with a program, and KOVAN's own view of it in a terminal of this script."""

    def __init__(self, name, *program, flags=(), rows=24, fresh=True):
        self.place = root / name.replace(" ", "-")
        self.place.mkdir(mode=0o700)
        self.tmux = [TMUX, "-S", str(self.place / "s"), "-f", "/dev/null"]
        subprocess.run([*self.tmux, "new-session", "-d", "-s", "one", "-x", "90", "-y", str(rows), "-c", str(self.place), *program], env=env, check=True)
        time.sleep(0.5)
        asked = subprocess.run([KOVAN, "-S", str(self.place / "s"), "snapshot", "--json"], env=env, capture_output=True, text=True)
        if asked.returncode:
            subprocess.run([*self.tmux, "kill-session", "-t", "=one"], env=env, capture_output=True)
            sys.exit(f"{name}: no reading: {asked.stderr.strip()[-300:]}")
        pin = json.loads(asked.stdout)["panes"][0]["pin"]
        pin = ".".join(str(pin[k]) for k in ("server", "started", "session", "window", "pane", "pid"))
        self.pid, self.me = pty.fork()
        if self.pid == 0:
            os.execve(KOVAN, [KOVAN, "-S", str(self.place / "s"), "machine-join", pin, "--interactive", "--own-window", "--sight", "--smooth",
                              "--frame-ack", "--last", *(["--fresh-input"] if fresh else []), *flags], env)
        tty.setraw(self.me)
        self.size(rows)
        self.seen, self.tail, self.wire, self.lock, self.over = b"", b"", b"", threading.Lock(), False
        # The receipts that wait while a paste is on its way in parts. Inside one they would be a part of its text. None: no paste is open.
        self.kept = None
        os.set_blocking(self.me, False)
        self.reader = threading.Thread(target=self.run, daemon=True)
        self.reader.start()
        time.sleep(1.5)

    def run(self):
        while not self.over:
            if select.select([self.me], [], [], 0.002)[0]:
                try:
                    got = os.read(self.me, 65536)
                except OSError:
                    return
                self.seen += got
                self.tail += got
                # A receipt for each picture, and the answer of a terminal that has heard the new wish for paste marks.
                while found := re.search(rb"\x1b\]5682;frame;(\d+)\x1b\\|\x1b\[5n", self.tail):
                    self.answer(b"\x1b]5682;ack;" + found[1] + b"\x1b\\" if found[1] else b"\x1b[0n")
                    self.tail = self.tail[found.end():]
            with self.lock:
                while self.wire:
                    try:
                        self.wire = self.wire[os.write(self.me, self.wire[:4096]):]
                    except BlockingIOError:
                        break
                    except OSError:
                        return

    def size(self, rows):
        fcntl.ioctl(self.me, termios.TIOCSWINSZ, struct.pack("HHHH", rows, 90, 0, 0))

    def send(self, data):
        with self.lock:
            self.wire += data

    def answer(self, data):
        with self.lock:
            if self.kept is None:
                self.wire += data
            else:
                self.kept += data

    def begin_paste(self, data):
        with self.lock:
            self.wire += data
            self.kept = b""

    def end_paste(self, data):
        with self.lock:
            self.wire += data + self.kept
            self.kept = None

    def heard(self):
        path = self.place / "heard"
        return path.read_bytes() if path.exists() else b""

    def refused(self):
        return self.seen.count(b"5682;refused;stale;")

    def end(self):
        # Its last words need a reader: the pipe of a Mac's terminal is short, and whoever waits for the end without reading waits for ever.
        os.kill(self.pid, 15)
        end = time.monotonic() + 10
        while os.waitpid(self.pid, os.WNOHANG) == (0, 0):
            if time.monotonic() > end:
                os.kill(self.pid, 9)
                os.waitpid(self.pid, 0)
                failures.append(f"{self.place.name}: the view does not end when it is told to")
                break
            time.sleep(0.02)
        self.over = True
        self.reader.join(3)
        subprocess.run([*self.tmux, "kill-session", "-t", "=one"], env=env, capture_output=True)


def case(name, pause, whole):
    view = View(name, sys.executable, "-I", str(root / "program.py"), str(root / name.replace(" ", "-")), str(pause), whole)
    try:
        for letter in LINE:
            view.send(letter.encode())
            time.sleep(0.06)
        time.sleep(1)
        got = view.heard()
        if got != LINE.encode() or view.refused():
            failures.append(f"{name}: a line typed: {len(got)} of {len(LINE)} letters, {view.refused()} refusals")
            return
        # A paste, and two keys in the same breath.
        view.send(PASTE + b"Zz")
        time.sleep(2)
        got = view.heard()[len(LINE):]
        if got != PASTE + b"Zz" or view.refused():
            failures.append(f"{name}: a paste and two keys: {len(got)} of {len(PASTE) + 2} bytes, {view.refused()} refusals")
            return
        # What it is all for: a key that was typed before a question came does not answer it.
        with view.lock:
            (view.place / "ask").touch()
            time.sleep(0.3)          # the question stands, and no receipt for it has gone out
            view.wire += b"1"
        time.sleep(1.2)
        got = view.heard()[len(LINE) + len(PASTE) + 2:]
        if got or not view.refused():
            failures.append(f"{name}: a key from before the question: {got!r} arrived, {view.refused()} refusals")
    finally:
        view.end()


def slow(name):
    """The computer has no time for tmux while somebody types. The keys came in time, and it is not their fault that they lie in KOVAN's line."""
    view = View(name, sys.executable, "-I", str(root / "program.py"), str(root / name.replace(" ", "-")), "0.05", "whole")
    server = int(subprocess.run([*view.tmux, "display-message", "-p", "#{pid}"], env=env, capture_output=True, text=True, check=True).stdout)

    def held(keys, before=lambda: None):
        before()
        os.kill(server, signal.SIGSTOP)
        try:
            for letter in keys:
                view.send(bytes([letter]))
                time.sleep(0.06)
            time.sleep(1.4)
        finally:
            os.kill(server, signal.SIGCONT)
        time.sleep(1)

    try:
        held(b"right")
        if view.heard() != b"right" or view.refused():
            failures.append(f"{name}: a word while tmux gets no time: {view.heard()!r}, {view.refused()} refusals")
            return
        # The same with a question that comes meanwhile. The word was not for that.
        held(b"1", (view.place / "ask").touch)
        if view.heard() != b"right" or not view.refused():
            failures.append(f"{name}: a key from before a question that came meanwhile: {view.heard()[5:]!r} arrived, {view.refused()} refusals")
    finally:
        view.end()


def halting(name, stop, pause, question=False):
    """tmux gets a few ms (LET), stands still for `stop` seconds, and so on, while the program draws every `pause` seconds and somebody types. A look and
    a key need a moment each. So with one key at a time KOVAN is slower than the hand, and a picture can come between the two again and again."""
    view = View(name, sys.executable, "-I", str(root / "program.py"), str(root / name.replace(" ", "-")), str(pause), "whole")
    server = int(subprocess.run([*view.tmux, "display-message", "-p", "#{pid}"], env=env, capture_output=True, text=True, check=True).stdout)
    over = threading.Event()

    def halts():
        while not over.is_set():
            os.kill(server, signal.SIGSTOP)
            time.sleep(stop)
            os.kill(server, signal.SIGCONT)
            time.sleep(LET)

    text = ", ".join([LINE] * 3).encode()
    helper = threading.Thread(target=halts, daemon=True)
    helper.start()
    try:
        for n, letter in enumerate(text):
            if question and n == len(text) // 2:
                (view.place / "ask").touch()
            view.send(bytes([letter]))
            time.sleep(0.03)
        time.sleep(3)
    finally:
        over.set()
        helper.join()
        os.kill(server, signal.SIGCONT)
    try:
        time.sleep(0.5)
        got = view.heard()
        if b"synchronize-panes" in view.seen:
            failures.append(f"{name}: the view has ended, and nobody has synchronized a pane")
        elif question:
            # What was typed behind the question was not typed for it. What has arrived is the beginning of the line, in its order.
            if not view.refused() or not text.startswith(got) or len(got) == len(text):
                failures.append(f"{name}: {len(got)} of {len(text)} letters, {view.refused()} refusals, {got[-30:]!r}")
        elif got != text or view.refused():
            failures.append(f"{name}: {len(got)} of {len(text)} letters, {view.refused()} refusals")
    finally:
        view.end()


ASK = r'''
question() { printf '\033[2J\033[H Bash command\n\n   %s\n\n Do you want to proceed?\n \342\235\257 1. Yes\n   2. No\n\n Esc to cancel' "$1"; }
[ "$1" = first ] && question 'cat notes.txt'
[ "$1" = left ] && question 'cat notes.txt' && printf '\n' && exit
while [ ! -e "ask-$1" ]; do sleep 0.02; done
question 'cat report.txt'
read -r answer
printf '%s' "$answer" > "answered-$1"
'''


def shell(name, *program):
    """A shell wants paste marks at its prompt and none while a program runs. What is typed right behind a command meets that change."""
    view = View(name, *program, flags=["--follow-pane"])     # as for a shell: its programs come and go
    try:
        for n in range(12):
            view.send(b"stty size\r")
            time.sleep(0.004 * (n + 1))    # behind the end of the program, or before it
            for letter in b"echo %d >> heard" % n:
                view.send(bytes([letter]))
                time.sleep(0.002)
            view.send(b"\r")
            time.sleep(0.5)
        got = view.heard().split()
        if got != [b"%d" % n for n in range(12)] or view.refused():
            failures.append(f"{name}: a line right behind a command: {len(got)} of 12, {view.refused()} refusals, {view.seen[-90:]!r}")
            return
        # One Ctrl+C stops a program that writes without end.
        for n, flood in enumerate((b"yes a line", b"while :; do echo a line; done", b"yes again")):
            view.send(flood + b"\r")
            time.sleep(0.7)
            view.send(b"\x03")
            time.sleep(0.7)
            view.send(b"echo stopped-%d >> heard\r" % n)
            time.sleep(0.6)
            if not view.heard().endswith(b"stopped-%d\n" % n) or view.refused():
                failures.append(f"{name}: one Ctrl+C into {flood.decode()!r} did not stop it, {view.refused()} refusals")
                view.send(b"\x03" * 9)
                return
        # A paste below an old line that asks something: a shell's own picture counts for nothing.
        rows = b"".join(b"row %03d of a paste\r" % n for n in range(300))
        view.send(b"read -p 'Go on? [y/N] ' x\r")
        time.sleep(0.5)
        view.send(b"y\r")
        time.sleep(0.5)
        view.send(b"cat > pasted\r")
        time.sleep(0.5)
        view.send(rows)
        time.sleep(2)
        view.send(b"\x04")
        time.sleep(0.5)
        got = (view.place / "pasted").read_bytes()
        if got != rows.replace(b"\r", b"\n") or view.refused():
            failures.append(f"{name}: a paste below an old question: {len(got)} of {len(rows)} bytes, {view.refused()} refusals")
            return
        # What is typed ahead of a long listing is for the shell behind it.
        view.send(b"seq 1 1500000\r")
        time.sleep(0.3)
        for letter in b"echo ahead >> heard\r":
            view.send(bytes([letter]))
            time.sleep(0.03)
        # How long the listing takes is the computer's matter. Late is not lost.
        end = time.monotonic() + 30
        while not view.heard().endswith(b"ahead\n") and time.monotonic() < end:
            time.sleep(0.1)
        time.sleep(0.3)
        if not view.heard().endswith(b"ahead\n") or view.refused():
            failures.append(f"{name}: a line typed ahead of a long listing: {view.heard()[-20:]!r}, {view.refused()} refusals")
            view.send(b"\x03" * 9)
            return
        # An agent that has ended in its question leaves it on the screen, above the prompt and what a person does there.
        (view.place / "ask.sh").write_text(ASK, encoding="utf-8")
        # Here it comes while somebody types on, and for a second it is the last thing there.
        view.send(b"clear; sh ask.sh left; sleep 1\r")
        for letter in b"echo below >> heard\r":
            view.send(bytes([letter]))
            time.sleep(0.01)
        time.sleep(1)
        time.sleep(0.5)
        view.send(b"cat >> heard\r")
        time.sleep(0.4)
        view.send(b"row of a paste\r" * 300)
        time.sleep(1)
        view.send(b"\x04")
        time.sleep(0.5)
        if not view.heard().endswith(b"below\n" + b"row of a paste\n" * 300) or view.refused():
            failures.append(f"{name}: below the last question of an agent that has ended: {view.heard()[-30:]!r}, {view.refused()} refusals")
            return
        # The question of an agent that nobody finds here: another program has begun it under the name of its Python, or it stands behind
        # another terminal, as it would behind ssh. A key from before it, or for the one before it, is refused all the same.
        (view.place / "hides.py").write_text("import subprocess, sys\nsubprocess.call(['sh', 'ask.sh', sys.argv[1]])\n", encoding="utf-8")
        ways = [("xargs", b"echo %s | xargs -o " + sys.executable.encode() + b" -I hides.py")]
        if shutil.which("script"):
            behind = b"script -q /dev/null sh ask.sh %s" if sys.platform == "darwin" else b"script -qec 'sh ask.sh %s' /dev/null"
            ways += [("none", behind), ("first", behind)]
        else:
            print("SKIP  no script(1): a question behind another terminal is not tried")
        for before, way in ways:
            view.send(b"clear; " + way % before.encode() + b"\r")
            time.sleep(1)
            count = view.refused()
            with view.lock:
                (view.place / f"ask-{before}").touch()
                time.sleep(0.3)
                view.wire += b"1"
            time.sleep(1.2)
            if (view.place / f"answered-{before}").exists() or view.refused() != count + 1:
                failures.append(f"{name}: a late key at the question of an agent, {before} before it: {view.refused() - count} refusals")
                return
            newest = max(int(n) for n in re.findall(rb"5682;frame;(\d+)", view.seen))
            view.send(b"\x1b]5682;resume;%d\x1b\\" % newest)
            time.sleep(0.5)
            view.send(b"\r")
            time.sleep(0.7)
            if not (view.place / f"answered-{before}").exists():
                failures.append(f"{name}: behind a refusal and a resume no key arrives any more")
                return
    finally:
        view.end()


def waiting():
    """A paste right behind a command waits for the next prompt. When a question comes in its place, the paste is not for that."""
    if not shutil.which("script") or not shutil.which("bash"):
        print("SKIP  no script(1) or no bash: a paste that waits for a prompt and meets a question is not tried")
        return
    for n in range(4):
        name = f"a paste that waits {n}"
        view = View(name, "bash", "--norc", "--noprofile", flags=["--follow-pane"])
        try:
            run = f"{sys.executable} -I {root}/begins.py {view.place}"
            view.send((f"script -q /dev/null {run}" if sys.platform == "darwin" else f"script -qec '{run}' /dev/null").encode() + b"\r")
            time.sleep(0.03 + 0.02 * n)
            view.send(PASTE)
            time.sleep(1.5)
            if not (view.place / "stands").exists():
                failures.append(f"{name}: the question never came")
            elif view.heard() or not view.refused():
                failures.append(f"{name}: {len(view.heard())} bytes at the question, {view.refused()} refusals, {view.seen[-90:]!r}")
        finally:
            view.end()


def flood():
    """An agent that never rests, faster than any look: one Ctrl+C arrives, and a key from before a question does not answer it."""
    name = "a flood"
    view = View(name, sys.executable, "-I", str(root / "program.py"), str(root / name.replace(" ", "-")), "0", "parts")
    try:
        for _ in range(5):
            view.send(b"\x03")
            time.sleep(0.3)
        got = view.heard()
        if got != b"\x03" * 5 or view.refused():
            failures.append(f"{name}: Ctrl+C: {len(got)} of 5, {view.refused()} refusals")
            return
        with view.lock:
            (view.place / "ask").touch()
            time.sleep(0.2)
            view.wire += b"1"
        time.sleep(1.2)
        got = view.heard()[5:]
        if got or not view.refused():
            failures.append(f"{name}: a key from before the question: {got!r} arrived, {view.refused()} refusals")
    finally:
        view.end()


def stop_behind(letters, question=False):
    """Beside a program that never rests a letter finds no moment and is refused. The Ctrl+C right behind it was typed to stop that program: it
    arrives all the same, behind the letters and never before them. At a question that has come meanwhile it does not."""
    name = f"Ctrl+C behind {letters} letters{' and a question' if question else ''}"
    view = View(name, sys.executable, "-I", str(root / "program.py"), str(root / name.replace(" ", "-")), "0", "parts")
    try:
        for _ in range(letters):
            view.send(b"k")
            time.sleep(0.01)
        view.send(b"\x03")
        if question:
            time.sleep(0.1)
            early = view.heard()
            (view.place / "ask").touch()
        time.sleep(2.2)
        got = view.heard()
        if question and early:
            print(f"SKIP  {name}: {early!r} arrived before the question, so it is no trial")
        elif question and (got or view.refused() < 2):
            failures.append(f"{name}: {got!r} arrived at the question, {view.refused()} refusals")
        elif not question and (got.count(b"\x03") != 1 or not got.endswith(b"\x03")):
            failures.append(f"{name}: {got!r} arrived, {view.refused()} refusals")
    finally:
        view.end()


def pause(fresh):
    """A true Codex takes letters that come at once for a paste, and an Enter less than some 130 ms behind them for a line of it: nothing is sent.
    A hand leaves that much. Letters that had to wait for tmux go out close together, and the Enter behind them keeps its distance all the same.
    Where nothing had to wait nobody waits for the Enter either."""
    if not os.path.exists("/proc/self/comm"):
        print("SKIP  no program can take the name of another here: the pause before an Enter is not tried")
        return
    # It is a folder for a socket as well, and the path of one has to be short.
    name = f"Enter{'' if fresh else ' without flag'}"
    begin = f"exec -a codex '{sys.executable}' -I '{root}/clock.py' '{root / name.replace(' ', '-')}'"
    view = View(name, "bash", "-c", begin, fresh=fresh)
    server = int(subprocess.run([*view.tmux, "display-message", "-p", "#{pid}"], env=env, capture_output=True, text=True, check=True).stdout)
    over = threading.Event()

    def halts():
        while not over.is_set():
            os.kill(server, signal.SIGSTOP)
            time.sleep(0.25)
            os.kill(server, signal.SIGCONT)
            time.sleep(LET)

    def lines(count, behind):
        for _ in range(count):
            for letter in b"hello there":
                view.send(bytes([letter]))
                time.sleep(0.06)
            time.sleep(behind - 0.06)
            view.send(b"\r")
            time.sleep(0.4)

    helper = threading.Thread(target=halts, daemon=True)
    try:
        lines(4, 0.06)
        helper.start()
        lines(6, 0.15)
    finally:
        over.set()
        if helper.ident:
            helper.join()
        os.kill(server, signal.SIGCONT)
    try:
        # One key at a time the view is slower than the hand here, so the last lines still lie in it.
        end = time.monotonic() + 20
        heard = []
        while sum(keys == "\r" for _, keys in heard) < 10 and time.monotonic() < end:
            time.sleep(0.1)
            heard = [json.loads(line) for line in (view.place / "clock").read_text(encoding="utf-8").splitlines()]
        # A busy computer can let the program read a letter and the Enter behind it at once. Then nobody has waited: that is right for the first
        # four lines, and wrong for the others.
        gaps = [now[0] - before[0] if now[1] == "\r" else 0 for before, now in zip(heard, heard[1:]) for _ in range(now[1].count("\r"))]
        said = "".join(keys for _, keys in heard)
        if said != "hello there\r" * 10 or len(gaps) != 10 or view.refused():
            failures.append(f"{name}: {said!r}, {len(gaps)} times Enter, {view.refused()} refusals")
        elif max(gaps[:4]) > 0.15:
            failures.append(f"{name}: nothing had to wait, and the Enter came {[round(gap * 1000) for gap in gaps[:4]]} ms behind the letters")
        elif min(gaps[4:]) < 0.15:
            failures.append(f"{name}: letters that had to wait, and the Enter {[round(gap * 1000) for gap in gaps[4:]]} ms behind them")
    finally:
        view.end()


def together(fresh):
    """An ssh line that stands still for a moment brings the letters and the Enter behind them at once, or some ms apart. Codex would take that for a
    paste, so the Enter keeps its distance here too. Any other program gets them as they come."""
    if not os.path.exists("/proc/self/comm"):
        print("SKIP  no program can take the name of another here: letters and an Enter that come together are not tried")
        return
    for codex in (True, False):
        name = f"together{'' if fresh else ' without flag'}{'' if codex else ' beside another'}"
        clock = f"'{sys.executable}' -I '{root}/{'clock' if codex else 'other'}.py' '{root / name.replace(' ', '-')}'"
        view = View(name, "bash", "-c", f"exec {'-a codex ' if codex else ''}{clock}", fresh=fresh)
        try:
            for first, wait in ((b"hello there\r", 0), (b"hello there", 0.005), (b"e", 0.005), ("çok güzel\r".encode(), 0)):
                view.send(first)
                if wait:
                    time.sleep(wait)
                    view.send(b"\r")
                time.sleep(0.9)
            heard = [json.loads(line) for line in (view.place / "clock").read_text(encoding="utf-8").splitlines()]
            said = "".join(keys for _, keys in heard)
            gaps = [round((now[0] - before[0]) * 1000) if now[1] == "\r" else 0 for before, now in zip(heard, heard[1:]) if "\r" in now[1]]
            if said != "hello there\r" * 2 + "e\rçok güzel\r" or view.refused():
                failures.append(f"{name}: {said!r}, {view.refused()} refusals")
            elif codex and (len(gaps) != 4 or min(gaps) < 150):
                failures.append(f"{name}: the Enter {gaps} ms behind letters that came with it")
            elif not codex and max(gaps, default=0) > 100:
                failures.append(f"{name}: no Codex stands there, and the Enter came {gaps} ms behind the letters")
        finally:
            view.end()


def asked_meanwhile(fresh, how="none"):
    """An Enter that waits for its pause was typed for the line. A question that comes in that moment gets no yes of it, nor does the next question
    behind one that a digit has just answered, nor one that is drawn to the half when the pause is over. An Enter at a question that stands
    there does."""
    if not os.path.exists("/proc/self/comm"):
        print("SKIP  no program can take the name of another here: a question in the pause before an Enter is not tried")
        return
    first = how == "first"
    name = f"asked {how}{'' if fresh else ' without flag'}"
    screen = pathlib.Path(__file__).resolve().parent / "questions" / "codex-command.txt"
    begin = f"exec -a codex '{sys.executable}' -I '{root}/asks.py' '{root / name.replace(' ', '-')}' '{screen}' {how}"
    view = View(name, "bash", "-c", begin, fresh=fresh, rows=30)
    server = int(subprocess.run([*view.tmux, "display-message", "-p", "#{pid}"], env=env, capture_output=True, text=True, check=True).stdout)
    word = b"1" if first else b"hello there"
    try:
        os.kill(server, signal.SIGSTOP)
        for letter in word:
            view.send(bytes([letter]))
            time.sleep(0.03)
        time.sleep(0.12)
        view.send(b"\r")
        time.sleep(0.1)
        os.kill(server, signal.SIGCONT)
        time.sleep(1.2)
        got = view.heard()
        if got != word or fresh and not view.refused():
            failures.append(f"{name}: {got!r} arrived, {view.refused()} refusals")
        elif not fresh:
            # Now the question has been seen.
            view.send(b"\r")
            time.sleep(0.5)
            if view.heard() != word + b"\r":
                failures.append(f"{name}: an Enter at the question that stands there: {view.heard()!r}")
    finally:
        os.kill(server, signal.SIGCONT)
        view.end()


def unread(fresh, apart):
    """A line that stood still brings a `1` and an Enter at once, or `apart` ms from one another. The digit answers the question that somebody has read,
    and the next one stands there in the same moment. Nobody has read that one, so the Enter does not answer it, also when the window has shown it
    already. A busy computer can pull the two keys apart, and then a hand may have typed them: so there are three trials for those with a distance."""
    for trial in range(3 if apart else 1):
        if not (said := unread_once(fresh, apart, trial)):
            return
    failures.append(said)


def unread_once(fresh, apart, trial):
    if not os.path.exists("/proc/self/comm"):
        print("SKIP  no program can take the name of another here: an Enter at a question that nobody has read is not tried")
        return ""
    name = f"unread {f'{apart} ms {trial}' if apart else 'one read'}{'' if fresh else ' without flag'}"
    screen = pathlib.Path(__file__).resolve().parent / "questions" / "codex-command.txt"
    begin = f"exec -a codex '{sys.executable}' -I '{root}/asks.py' '{root / name.replace(' ', '-')}' '{screen}' now"
    view = View(name, "bash", "-c", begin, fresh=fresh, rows=30)
    try:
        view.send(b"1" if apart else b"1\r")
        if apart:
            time.sleep(apart / 1000)
            view.send(b"\r")
        time.sleep(1.2)
        got = view.heard()
        if got != b"1" or fresh and not view.refused():
            return f"{name}: {got!r} arrived, {view.refused()} refusals"
        # Now it has been read. Behind a refusal the window has to say so, with its newest picture, and before that nothing goes through.
        if fresh:
            newest = max(int(n) for n in re.findall(rb"5682;frame;(\d+)", view.seen))
            view.send(b"\x1b]5682;resume;%d\x1b\\" % newest)
            time.sleep(0.3)
        view.send(b"\r")
        time.sleep(0.5)
        if view.heard() != b"1\r":
            return f"{name}: an Enter at the question that stands there: {view.heard()!r}"
        return ""
    finally:
        view.end()


def another_size():
    """The terminal grows when a line above it goes, and it gets smaller when one comes."""
    name = "another size"
    screen = pathlib.Path(__file__).resolve().parent / "questions" / "codex-command-cut.txt"
    view = View(name, sys.executable, "-I", str(root / "quiet.py"), str(root / name.replace(" ", "-")), str(screen), flags=["--fit"], rows=20)
    try:
        text = b"\x1b[200~" + b"".join(b"%04d " % n for n in range(1000)) + b"\x1b[201~"
        view.begin_paste(text[:256])
        time.sleep(0.02)
        view.size(22)
        time.sleep(0.02)
        view.end_paste(text[256:])
        time.sleep(2)
        got = view.heard()
        if got != text or view.refused():
            failures.append(f"{name}: a paste while the terminal grows: {len(got)} of {len(text)} bytes, {view.refused()} refusals")
            return
        for n in range(16):
            if n % 4 == 0:
                view.size(23 + n // 4)
            view.send(b"k")
            time.sleep(0.1)
        time.sleep(0.5)
        got = view.heard()[len(text):]
        if got != b"k" * 16 or view.refused():
            failures.append(f"{name}: keys while the terminal grows: {len(got)} of 16, {view.refused()} refusals")
            return
        # A paste comes while the program wants no marks for a moment. It waits for them.
        before = len(view.heard())
        text = b"\x1b[200~one\rtwo\rthree\x1b[201~"
        for n in range(3):
            (view.place / f"dip-{n}").touch()
            while not (view.place / f"dipped-{n}").exists():
                time.sleep(0.005)
            time.sleep(0.03)
            view.send(text)
            time.sleep(0.8)
        got = view.heard()[before:]
        if got != text * 3 or view.refused():
            failures.append(f"{name}: a paste while no marks are wanted for a moment: {len(got)} of {3 * len(text)} bytes, {view.refused()} refusals")
            return
        # A question opens, and the terminal is too small for it at once. What is left of it on the screen is no question for a reader.
        view.size(20)
        time.sleep(1.5)
        before = len(view.heard())
        with view.lock:
            (view.place / "ask").touch()
            time.sleep(0.05)
            view.size(18)
            time.sleep(0.25)          # long enough for the size, and too short for the age of a receipt
            view.wire += b"\r"
        time.sleep(1.2)
        got = view.heard()[before:]
        if got or not view.refused():
            failures.append(f"{name}: a key from before a question that is cut off: {got!r} arrived, {view.refused()} refusals")
    finally:
        view.end()


# An unoptimised build looks more slowly, some 10 ms from the look to the sending. There the program has a little more air.
# The program itself says which it is, wherever it lies: only a build that checks its sums carries this sentence.
CHECKED = b"attempt to add with overflow" in pathlib.Path(KOVAN).read_bytes()
PAUSE = 0.02 if CHECKED else 0.004
# The look and the sending have to fit into one such moment of tmux, or a picture lies between them each time. An optimised build needs less
# than 4 ms for both, an unoptimised one more: with 4 it lost the race in each of six runs, with 8 in none of three.
LET = 0.02 if CHECKED else 0.004
cases = [("parts", PAUSE, "parts"), ("whole pictures", PAUSE, "whole")]
for one in cases:
    case(*one)
shells = [(name, path, *words) for name, *words in (("bash", "--norc", "--noprofile", "-i"), ("zsh", "-f", "-i")) if (path := shutil.which(name))]
for one in shells:
    shell(*one)
waiting()
slow("slow tmux")
halting("halting tmux", 0.1, 0.5)
halting("halting tmux beside a quick writer", 0.15, 0.15)
halting("halting tmux and a question", 0.1, 0.18, question=True)
flood()
stop_behind(1)
stop_behind(5)
stop_behind(1, question=True)
another_size()
pause(fresh=True)
pause(fresh=False)
together(fresh=True)
together(fresh=False)
asked_meanwhile(fresh=False)
asked_meanwhile(fresh=False, how="first")
asked_meanwhile(fresh=False, how="half")
asked_meanwhile(fresh=True)
for apart in (0, 4, 12):
    unread(fresh=False, apart=apart)
    unread(fresh=True, apart=apart)
if failures:
    print("\n".join(failures), file=sys.stderr)
    sys.exit(1)
print(f"PASS  fresh input: a line, a paste and the keys behind it reach a program that writes without a pause, {len(cases)} ways; "
      f"and a line right behind a command reaches {' and '.join(one[0] for one in shells) or 'no shell, there is none'}")
