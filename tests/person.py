#!/usr/bin/env python3
"""What a person does in a terminal, played in a true bash through KOVAN's own view. Run from the project root.

Each step leaves something behind in a file, and it is red when that is not what the step is for.

A program that knows --fresh-input plays each step twice, with the flag and without it. The flag refuses a key that was typed before a question
came. Whatever else it changes is a fault until somebody has said why it is wanted: the two have to leave the same behind, and no key is refused.

A step is a function that types into a View and leaves its traces in files. This script stands for the window: it answers each picture with its
receipt and puts marks around a paste when the pane wants them. KOVAN_BIN names the program. usage: person.py [STEP...]
"""
import fcntl
import json
import os
import pathlib
import pty
import re
import select
import shutil
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
import tty
from concurrent.futures import ThreadPoolExecutor

KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
CORE = os.path.join(os.path.dirname(KOVAN), "core", "tmux")
NEAR = os.path.join(os.path.dirname(os.path.dirname(KOVAN)), "core", "tmux")
BESIDE = os.path.join(os.path.dirname(os.path.dirname(KOVAN)), "lib", "kovan", "tmux")
TMUX = next((t for t in (CORE, NEAR, BESIDE) if os.path.exists(t)), None) or shutil.which("tmux")
BASH = shutil.which("bash")
# The bash of macOS is 3.2. Without KOVAN, in a plain terminal, it says 1 behind a loop that was interrupted, and what is typed behind `fg` is lost.
OLD = subprocess.run([BASH, "-c", "echo $BASH_VERSINFO"], capture_output=True, text=True, check=True).stdout.strip() == "3"
ENTER, ESCAPE, UP, LEFT = b"\r", b"\x1b", b"\x1b[A", b"\x1b[D"
root = pathlib.Path(tempfile.mkdtemp(prefix="kv-pe-", dir=os.environ.get("TMPDIR") or "/tmp")).resolve()
os.chmod(root, 0o700)
STEPS = []


def step(function):
    STEPS.append(function)
    return function


def needs(program):
    """A step with a program that not every computer has."""
    def named(function):
        function.needs = program
        return function
    return named


class View:
    """A bash of its own on a server of its own, and KOVAN's view of it in a terminal of this script."""

    def __init__(self, place, fresh, of=None, program=None):
        """`program`: what stands in the pane from the beginning, in place of the bash."""
        self.place, self.fresh, self.of = place, fresh, of
        self.env = {"PATH": f"{root}/bin:/usr/bin:/bin", "TERM": "xterm-256color", "LANG": "C.UTF-8", "HOME": str(place), "TMPDIR": str(place), "SHELL": BASH,
                    "XDG_RUNTIME_DIR": str(place), "XDG_STATE_HOME": str(place / "state"), "PS1": "$ ", "HISTFILE": "", "LESSHISTFILE": "-"}
        self.tmux = [TMUX, "-S", str(place / "s"), "-f", "/dev/null"]
        if of is None:
            subprocess.run([*self.tmux, "new-session", "-d", "-s", "one", "-x", "90", "-y", "24", "-c", str(place),
                            *(program or [BASH, "--norc", "--noprofile", "-i"])], env=self.env, check=True)
            time.sleep(0.5)
            # What is typed before the one in the pane reads its terminal is thrown away there. A busy computer takes its time to begin one.
            self.until("? for shortcuts" if program else "$", 15)
        said = subprocess.run([KOVAN, "-S", str(place / "s"), "snapshot", "--json"], env=self.env, capture_output=True, text=True, check=True).stdout
        pin = json.loads(said)["panes"][0]["pin"]
        pin = ".".join(str(pin[k]) for k in ("server", "started", "session", "window", "pane", "pid"))
        words = [KOVAN, "-S", str(place / "s"), "machine-join", pin, "--interactive", "--own-window", "--sight", "--smooth", "--frame-ack",
                 "--last", "--fit"] + (["--fresh-input"] if fresh else []) + ([] if program else ["--follow-pane"])     # as a window asks for a shell
        self.pid, self.me = pty.fork()
        if self.pid == 0:
            os.execve(KOVAN, words, self.env)
        tty.setraw(self.me)
        self.size(24)
        os.set_blocking(self.me, False)
        # `lag`: how long the keys and the receipts are on their way, as to a far computer.
        self.lag, self.way = 0, []
        self.tail, self.wire, self.lock, self.over = b"", b"", threading.Lock(), False
        # `mute`: a window that has no time to say that a picture has arrived.
        self.marks, self.refused, self.ended, self.mute = False, 0, False, False
        self.reader = threading.Thread(target=self.run, daemon=True)
        self.reader.start()
        time.sleep(1.2)

    def run(self):
        while not self.over:
            if select.select([self.me], [], [], 0.002)[0]:
                try:
                    self.tail += os.read(self.me, 65536)
                except OSError:
                    self.ended = True
                    return
                while found := re.search(rb"\x1b\]5682;frame;(\d+)\x1b\\|\x1b\]5682;(refused);[^\x1b]*\x1b\\|\x1b\[(5)n|\x1b\[\?2004([hl])", self.tail):
                    if found[1]:
                        if not self.mute:
                            self.type(b"\x1b]5682;ack;" + found[1] + b"\x1b\\")
                    elif found[2]:
                        self.refused += 1
                    elif found[3]:
                        self.type(b"\x1b[0n")
                    else:
                        self.marks = found[4] == b"h"
                    self.tail = self.tail[found.end():]
                self.tail = self.tail[-4096:]
            with self.lock:
                while self.way and self.way[0][0] <= time.monotonic():
                    self.wire += self.way.pop(0)[1]
                while self.wire:
                    try:
                        self.wire = self.wire[os.write(self.me, self.wire[:4096]):]
                    except BlockingIOError:
                        break
                    except OSError:
                        self.ended = True
                        return

    def type(self, data):
        """All of it in one breath, as a hand that typed ahead or a key that sends several signs."""
        with self.lock:
            self.way.append((time.monotonic() + self.lag, data))

    def hand(self, text, pause=0.02):
        """Letter by letter."""
        for letter in text.encode():
            self.type(bytes([letter]))
            time.sleep(pause)

    def line(self, text, pause=0.004):
        self.hand(text, pause)
        self.type(ENTER)

    def paste(self, text):
        data = text.encode().replace(b"\n", b"\r")
        self.type(b"\x1b[200~" + data + b"\x1b[201~" if self.marks else data)

    def size(self, rows, columns=90):
        fcntl.ioctl(self.me, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))

    def screen(self):
        return subprocess.run([*self.tmux, "capture-pane", "-p", "-t", "=one:"], env=self.env, capture_output=True, text=True).stdout

    def until(self, words, limit=5):
        """Waits as a person does who looks before they type on: until a row begins with these words. The command that one has just typed can
        hold them as well, and is no answer yet."""
        end = time.monotonic() + limit
        while time.monotonic() < end:
            if any(row.lstrip().startswith(words.strip()) for row in self.screen().split("\n")):
                time.sleep(0.15)
                return True
            time.sleep(0.05)
        return False

    def left(self, name, words=None, limit=4):
        """What the step has left in a file: when it holds `words`, or what is there at the end of the time."""
        path, end = self.place / name, time.monotonic() + limit
        while True:
            got = path.read_text(errors="replace") if path.exists() else ""
            if (got == words if words is not None else got) or time.monotonic() > end:
                return got
            time.sleep(0.03)

    def end(self):
        try:
            os.kill(self.pid, 15)
        except ProcessLookupError:
            pass
        limit = time.monotonic() + 5
        while os.waitpid(self.pid, os.WNOHANG) == (0, 0):
            if time.monotonic() > limit:
                os.kill(self.pid, 9)
                os.waitpid(self.pid, 0)
                break
            time.sleep(0.02)
        self.over = True
        self.reader.join(3)
        if self.of is None:
            subprocess.run([*self.tmux, "kill-server"], env=self.env, capture_output=True)


# Each step gives back what it has left, and what has to be left.

@step
def typed_ahead(v):
    """Three lines while the first command still runs."""
    v.line("sleep 0.6")
    for n in range(3):
        v.line(f"echo {n} >> out")
    return v.left("out", "0\n1\n2\n"), "0\n1\n2\n"


@step
def one_command_behind_another(v):
    """Twelve times: a command, and the next one at once, a little later each time."""
    for n in range(12):
        v.line("stty size", 0.001)
        time.sleep(0.004 * n)
        v.line(f"echo {n} >> out", 0.002)
        time.sleep(0.25)
    want = "".join(f"{n}\n" for n in range(12))
    return v.left("out", want), want


@step
def a_program_ends_as_one_types(v):
    v.line("sleep 0.35")
    v.hand("echo it stands here > out", 0.03)
    v.type(ENTER)
    return v.left("out", "it stands here\n"), "it stands here\n"


@step
def tab(v):
    (v.place / "a-file-with-a-long-name").write_text("whole\n")
    v.hand("cat a-fi")
    v.type(b"\t")
    v.line("> out")
    return v.left("out", "whole\n"), "whole\n"


@step
def two_tabs_and_on(v):
    """The list of two tabs draws below the prompt while one types on."""
    for n in range(30):
        (v.place / f"many-{n:02d}").write_text(f"{n}\n")
    v.hand("cat many-", 0.01)
    v.type(b"\t\t")
    v.line("07 > out", 0.01)
    return v.left("out", "7\n"), "7\n"


@step
def history_and_arrows(v):
    v.line("echo no > /dev/null")
    v.line("echo ab >> out")
    time.sleep(0.2)
    v.type(UP + UP + b"\x1b[B" + ENTER)     # up twice and down once: the last one again
    time.sleep(0.2)
    v.hand("echo ac >> out")
    v.type(LEFT * 8)
    v.type(b"b" + ENTER)
    return v.left("out", "ab\nab\nabc\n"), "ab\nab\nabc\n"


@step
def search_in_the_history(v):
    v.line("echo alpha >> out")
    v.line("echo beta > /dev/null")
    time.sleep(0.2)
    v.type(b"\x12")
    v.hand("alp", 0.05)
    v.type(ENTER)
    return v.left("out", "alpha\nalpha\n"), "alpha\nalpha\n"


@step
def interrupt_a_quiet_program(v):
    v.line("sleep 30")
    time.sleep(0.5)
    v.type(b"\x03")
    time.sleep(0.2)
    v.line("echo $? > out")
    return v.left("out", "130\n"), "130\n"


def flood(v, command, code=130):
    v.line(command)
    time.sleep(0.8)
    v.type(b"\x03")
    time.sleep(0.7)
    v.line("echo $? > out")
    return v.left("out", f"{code}\n"), f"{code}\n"


@step
def interrupt_yes(v):
    return flood(v, "yes a line that goes on")


@step
def interrupt_a_count(v):
    return flood(v, "seq 1 999999999")


@step
def interrupt_a_loop_of_the_shell(v):
    return flood(v, "while :; do echo a line of a build; done", 1 if OLD else 130)


@step
def interrupt_200_lines_a_second(v):
    # One program and no loop of the shell: there the key can meet the shell between two of its programs, and it goes on.
    (v.place / "build.py").write_text("import time\ntry:\n    while True:\n        print('a line of a build', flush=True)\n        time.sleep(0.005)\n"
                                      "except KeyboardInterrupt:\n    raise SystemExit(130)\n")
    return flood(v, f"{sys.executable} -I build.py")


@step
def typed_into_a_flood(v):
    """The next command while a long listing still runs."""
    v.line("seq 1 400000")
    time.sleep(0.15)
    v.hand("echo next > out", 0.03)
    v.type(ENTER)
    return v.left("out", "next\n", 15), "next\n"


@step
def quit_a_program_with_a_dump_key(v):
    v.line("ulimit -c 0; sleep 30")
    time.sleep(0.4)
    v.type(b"\x1c")
    time.sleep(0.4)
    v.line("echo $? > out")
    return v.left("out", "131\n"), "131\n"


@step
def end_of_input(v):
    v.line("cat > told; echo $? > out")
    time.sleep(0.2)
    v.line("one line")
    v.type(b"\x04")
    return v.left("out", "0\n") + v.left("told"), "0\none line\n"


@step
def stop_and_go_on(v):
    v.line("sleep 30")
    time.sleep(0.4)
    v.type(b"\x1a")
    time.sleep(0.3)
    v.line("jobs | grep -c Stopped > out")
    time.sleep(0.2)
    v.line("fg")
    time.sleep(0.4)
    v.type(b"\x03")
    time.sleep(0.2)
    v.line("echo $? >> out")
    return v.left("out", "1\n130\n"), "1\n130\n"


@step
@needs("less")
def less(v):
    (v.place / "long").write_text("".join(f"line {n}\n" for n in range(1, 2001)))
    v.line("less long")
    seen = v.until("line 23")
    v.type(b" ")
    time.sleep(0.15)
    v.type(b" ")
    time.sleep(0.3)
    second = "line 47" in v.screen()
    v.type(b"/line 1500" + ENTER)
    found = v.until("line 1500")
    v.type(b"G")
    last = v.until("line 2000")
    v.type(b"q")
    v.line("echo out of it > out")
    return f"{seen} {second} {found} {last} {v.left('out')}", "True True True True out of it\n"


@step
@needs("vi")
def an_editor(v):
    v.line("vi -u NONE -n text")
    v.until("\"text\"")
    v.type(b"i")
    v.hand("first line")
    v.type(ENTER)
    v.hand("secnd line")
    v.type(ESCAPE)
    time.sleep(0.3)
    v.hand("0lllio")
    v.type(ESCAPE)
    time.sleep(0.3)
    v.type(b"yyp")
    v.type(b":wq" + ENTER)
    time.sleep(0.6)     # an editor throws away what comes while it ends
    v.line("echo out of it > out")
    return v.left("text") + v.left("out"), "first line\nsecond line\nsecond line\nout of it\n"


@step
def the_mouse_in_a_program(v):
    """A program that asked for the mouse hears a click and the key behind it."""
    (v.place / "mouse.py").write_text(
        "import os,sys,tty\ntty.setraw(0)\nos.write(1,b'\\x1b[?1000h\\x1b[?1006h\\x1b[2J\\x1b[Hready')\ngot=b''\n"
        "while not got.endswith(b'x'):\n got+=os.read(0,99)\n os.write(1,b'.')\nos.write(1,b'\\x1b[?1006l\\x1b[?1000l')\n"
        "open('out','w').write(got.decode().replace('\\x1b','E')+'\\n')\nos.system('stty sane')\n")
    v.line(f"{sys.executable} -I mouse.py")
    v.until("ready")
    v.type(b"\x1b[<0;5;3M\x1b[<0;5;3m")
    time.sleep(0.3)
    v.type(b"x")
    want = "E[<0;5;3ME[<0;5;3mx\n"
    return v.left("out", want), want


@step
@needs("top")
def top(v):
    v.line("top -s 1" if sys.platform == "darwin" else "top -d 0.5")
    seen = v.until("Load Avg" if sys.platform == "darwin" else "top - ", 20)
    time.sleep(1.2)
    v.type(b"q")
    time.sleep(0.8)     # as an editor does
    v.line("echo out of it > out")
    return f"{seen} {v.left('out')}", "True out of it\n"


@step
def a_password(v):
    """Nothing is shown while one types, so no picture comes."""
    v.line("read -rsp 'Password: ' p; echo; echo \"$p\" > out")
    v.until("Password: ")
    v.line("not shown 7", 0.05)
    return v.left("out", "not shown 7\n"), "not shown 7\n"


@step
def a_password_typed_ahead(v):
    v.line("sleep 0.5; read -rsp 'Password: ' p; echo; echo \"$p\" > out", 0.002)
    v.until("Password: ")
    v.type(b"all at once" + ENTER)
    return v.left("out", "all at once\n"), "all at once\n"


@step
def one_key(v):
    """The question of a script, as many installers have one."""
    (v.place / "ask.sh").write_text("read -rn1 -p 'Go on? [y/n] ' k; echo; echo \"$k\" > out\n")
    v.line("bash ask.sh")
    v.until("Go on?")
    v.type(b"y")
    return v.left("out", "y\n"), "y\n"


@step
def an_answer_and_enter(v):
    (v.place / "ask.sh").write_text("read -rp 'Do you want to continue? [Y/n] ' k; echo \"$k\" > out\n")
    v.line("bash ask.sh")
    v.until("Do you want to continue?")
    v.line("yes", 0.08)
    return v.left("out", "yes\n"), "yes\n"


@step
def a_command_with_a_question_in_it(v):
    """The line that one types oneself reads like a question. Nobody asks anything."""
    v.line("echo 'Go on? [y/n] ' > out", 0.03)
    return v.left("out", "Go on? [y/n] \n"), "Go on? [y/n] \n"


@step
def a_pasted_document(v):
    want = "".join(f"line {n} of a text that somebody pastes\n" for n in range(40))
    v.paste("cat > out <<'END'\n" + want + "END\n")
    time.sleep(0.3)
    v.type(ENTER)
    return v.left("out", want), want


@step
def a_paste_behind_a_command(v):
    v.line("sleep 0.3; stty size")
    time.sleep(0.6)
    v.paste("echo pasted > out")
    time.sleep(0.2)
    v.type(ENTER)
    return v.left("out", "pasted\n"), "pasted\n"


@step
def another_size_while_one_types(v):
    v.hand("echo ")
    for n, rows in enumerate((26, 30, 22, 18, 24, 28, 20, 24)):
        v.size(rows)
        v.hand(f"part{n}", 0.03)
    v.line(" > out")
    want = "".join(f"part{n}" for n in range(8)) + "\n"
    return v.left("out", want), want


@step
def clear_and_on(v):
    v.line("seq 1 60")
    v.line("clear")
    v.line("echo clean > out", 0.002)
    time.sleep(0.2)
    v.type(b"\x0c")
    v.line("echo again >> out", 0.002)
    return v.left("out", "clean\nagain\n"), "clean\nagain\n"


@step
def a_shell_in_the_shell(v):
    v.line("bash --norc --noprofile")
    v.line("echo inside > out")
    v.type(b"\x04")
    v.line("echo outside >> out")
    return v.left("out", "inside\noutside\n"), "inside\noutside\n"


@step
def two_views_of_one_pane(v):
    """Another window looks at the same pane, and both type, one line each."""
    other = View(v.place, v.fresh, of=v)
    try:
        for n in range(6):
            (v, other)[n % 2].line(f"echo {n} >> out", 0.01)
            # One line each, and not one into the other: the next hand waits until this one has run.
            want = "".join(f"{k}\n" for k in range(n + 1))
            got = v.left("out", want)
            if got != want:
                break
        v.refused += other.refused
        return got, want
    finally:
        other.end()


@step
def a_command_with_a_question_by_a_far_computer(v):
    """Each letter makes another question of it, and the receipt for the one before is still on its way."""
    v.lag = 0.05
    v.line("echo 'Go on? [y/n] ' > out", 0.04)
    return v.left("out", "Go on? [y/n] \n"), "Go on? [y/n] \n"


@step
def a_line_by_a_far_computer(v):
    v.lag = 0.1
    v.line("stty size")
    v.line("echo far away > out", 0.03)
    return v.left("out", "far away\n"), "far away\n"


@step
def an_old_question_above_a_paste(v):
    """Answered long ago, and it still stands on the screen."""
    text = "".join(f"pasted row {n:03d}\n" for n in range(300))
    v.line("read -rp 'Go on? [y/N] ' k")
    v.until("Go on? [y/N]")
    v.line("y")
    v.line("cat > out")
    time.sleep(0.3)
    v.paste(text)
    time.sleep(0.6)
    v.type(b"\x04")
    return v.left("out", text), text


@step
def many_things_on_one_screen(v):
    """Without a clear in between: what stands above is part of the picture that each key is judged by."""
    text = "".join(f"row {n} of a text\n" for n in range(40))
    v.line("read -rsp 'Password: ' p; echo")
    v.until("Password: ")
    v.line("secret")
    v.line("read -rn1 -p 'Do you want to proceed? [y/n] ' k; echo", 0.012)
    v.until("Do you want to proceed?")
    v.type(b"y")
    v.line("printf ' 1. Yes\\n 2. No\\n Esc to cancel\\n'", 0.012)
    v.line("echo \"$p$k\" > out")
    v.line("cat >> out")
    time.sleep(0.3)
    v.paste(text)
    time.sleep(0.3)
    v.type(b"\x04")
    v.line("stty size")
    v.line("echo last >> out")
    return v.left("out", "secrety\n" + text + "last\n"), "secrety\n" + text + "last\n"


@step
def an_agent_that_has_ended_in_its_question(v):
    """Its last picture stays on the screen, and the shell stands below it."""
    (v.place / "left").write_text(f"{'─' * 60}\n Bash command\n Remove the build output\n\n npm run clean -- --all\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n"
                                  " esc to cancel\n", encoding="utf-8")
    v.line("cat left")
    v.until("esc to cancel")
    v.line("echo the shell is here > out", 0.04)
    return v.left("out", "the shell is here\n"), "the shell is here\n"


@step
def the_same_in_another_order(v):
    text = "".join(f"row {n} of a text\n" for n in range(40))
    v.line("cat > out")
    time.sleep(0.3)
    v.paste(text)
    time.sleep(0.3)
    v.type(b"\x04")
    v.line("printf ' Do you want to proceed?\\n 1. Yes\\n 2. No\\n'", 0.012)
    v.type(UP + UP)
    time.sleep(0.2)
    v.type(b"\x03")
    time.sleep(0.2)     # the terminal itself throws away what is not read yet
    v.line("read -rn1 -p 'Go on? [y/n] ' k; echo \"$k\" >> out", 0.012)
    v.until("Go on?")
    v.type(b"n")
    v.line("echo last >> out")
    return v.left("out", text + "n\nlast\n"), text + "n\nlast\n"


@step
def a_large_paste_while_the_terminal_grows(v):
    text = "".join(f"{n:04d} of a long text\n" for n in range(260))
    v.line("cat > out")
    time.sleep(0.3)
    v.paste(text[:260])
    time.sleep(0.02)
    v.size(26)
    time.sleep(0.02)
    v.paste(text[260:])
    time.sleep(0.8)
    v.type(b"\x04")
    return v.left("out", text), text


@step
def three_lines_pasted_at_a_prompt(v):
    v.paste("echo one >> out\necho two >> out\necho three >> out\n")
    time.sleep(0.3)
    v.type(ENTER)
    return v.left("out", "one\ntwo\nthree\n"), "one\ntwo\nthree\n"


@step
@needs("vi")
def fast_into_an_editor(v):
    text = "".join(f"line {n:02d} of a letter that somebody writes in one go\n" for n in range(12))
    v.line("vi -u NONE -n text")
    v.until("\"text\"")
    v.type(b"i")
    v.hand(text.replace("\n", "\r")[:-1], 0.015)
    v.type(ESCAPE)
    time.sleep(0.5)
    v.type(b":wq" + ENTER)
    return v.left("text", text), text


@step
@needs("vi")
def a_click_in_an_editor(v):
    v.line("vi -u NONE -n -c 'set mouse=a ttymouse=sgr' text")
    v.until("\"text\"")
    v.type(b"i")
    v.hand("first\rsecond")
    v.type(ESCAPE)
    time.sleep(0.4)
    v.type(b"\x1b[<0;3;1M\x1b[<0;3;1m")
    time.sleep(0.3)
    v.type(b"iX")
    v.type(ESCAPE)
    time.sleep(0.4)
    v.type(b":wq" + ENTER)
    return v.left("text", "fiXrst\nsecond\n"), "fiXrst\nsecond\n"


@step
@needs("less")
def an_arrow_held_down(v):
    (v.place / "long").write_text("".join(f"{n}\n" for n in range(1, 5001)))
    v.line("less long")
    v.until("23")
    for _ in range(60):
        v.type(b"\x1bOB")     # as less asks for it
        time.sleep(0.025)
    time.sleep(0.6)
    top = v.screen().split("\n")[0].strip()
    v.type(b"q")
    return top, "61"


@step
def backspace_held_and_the_ends_of_the_line(v):
    v.hand("echo wrong words here")
    for _ in range(16):
        v.type(b"\x7f")
        time.sleep(0.03)
    v.hand("right")
    v.type(b"\x01")
    v.type(b"\x1b[C" * 4 + b" ")
    v.type(b"\x05")
    v.line(" > out")
    return v.left("out", "right\n"), "right\n"


@step
def a_line_thrown_away(v):
    v.hand("echo not this > out")
    v.type(b"\x03")
    time.sleep(0.2)
    v.line("echo this > out")
    return v.left("out", "this\n"), "this\n"


@step
def forth_and_back(v):
    v.line("cat > out")
    time.sleep(0.2)
    v.line("one")
    # The key that stops a program throws away what it has not read yet, in every terminal. So the line has to have arrived first.
    v.left("out", "one\n")
    v.type(b"\x1a")
    # From here on nobody looks first: a person types `fg` at once, and with --fresh-input that has to arrive as well.
    time.sleep(0.2)
    v.line("fg")
    time.sleep(0.2)
    v.line("two")
    v.type(b"\x04")
    want = "one\n" if OLD else "one\ntwo\n"
    return v.left("out", want), want


# A shell that takes its time to come back to the terminal, as every shell does on a busy computer. Until then the program in front is one that has
# stopped or ended, and nobody can say who stands there. The window is as busy, and its receipts do not come: a shell needs none.
SLOW_SHELL = """
import os, signal, sys, time
signal.signal(signal.SIGTTOU, signal.SIG_IGN)
for n in range(8):
    child = os.fork()
    if child == 0:
        os.setpgid(0, 0)
        os.tcsetpgrp(0, os.getpid())
        time.sleep(0.7)
        if n % 2 == 0:
            os.kill(os.getpid(), signal.SIGSTOP)
        os._exit(0)
    os.waitid(os.P_PID, child, os.WEXITED | os.WSTOPPED | os.WNOWAIT)
    open(f"back{n}", "w").write("x")
    time.sleep(0.25)
    os.tcsetpgrp(0, os.getpgrp())
    if n % 2 == 0:
        os.kill(child, signal.SIGCONT)
    os.waitpid(child, 0)
    open("out", "a").write(sys.stdin.readline())
"""


@step
def typed_before_the_shell_is_back(v):
    (v.place / "slow.py").write_text(SLOW_SHELL)
    v.line(f"{sys.executable} -I slow.py")
    v.left("back0", "x", 15)
    v.mute = True
    for n in range(8):
        if not v.left(f"back{n}", "x", 5):
            break     # the line before this one has not arrived
        v.line(f"line {n}", 0.02)
    want = "".join(f"line {n}\n" for n in range(8))
    return v.left("out", want), want


@step
def behind_a_pipe_whose_first_program_has_ended(v):
    # The leader of the job has gone, and the program that reads the keys goes on, as in `ls | less`. No receipt is needed there either.
    v.line("true | cat /dev/tty > out")
    time.sleep(0.8)
    v.mute = True
    time.sleep(1.2)
    v.line("one", 0.05)
    v.line("two", 0.05)
    v.type(b"\x04")
    return v.left("out", "one\ntwo\n"), "one\ntwo\n"


@step
def a_program_that_python_or_xargs_has_begun(v):
    # An agent could stand there under another name, but no question of one is on the screen: every key goes, also while no receipt comes.
    (v.place / "read.py").write_text("import sys\nopen(sys.argv[1], 'w').write(open('/dev/tty').readline())\nopen(sys.argv[1] + '-end', 'w').write('x')\n")
    (v.place / "run.py").write_text("import subprocess, sys\nsubprocess.call([sys.executable, '-I', 'read.py', sys.argv[1]])\n")
    v.mute = True
    for name, begin in ("one", f"{sys.executable} -I run.py one"), ("two", f"echo two | xargs {sys.executable} -I read.py"):
        v.line(begin)
        time.sleep(1.5)
        v.line(f"for {name}", 0.03)
        v.left(f"{name}-end", "x")
        time.sleep(0.3)
    want = "for one\nfor two\n"
    return v.left("one") + v.left("two"), want


@step
def python(v):
    v.line(f"{sys.executable} -I -q")
    v.until(">>>")
    v.line("a = 6 * 7", 0.02)
    v.line("open('out', 'w').write(f'{a}\\n')", 0.02)
    v.type(b"\x04")
    return v.left("out", "42\n"), "42\n"


@step
def a_line_longer_than_the_window(v):
    words = " ".join(f"word{n}" for n in range(40))
    v.line(f"echo {words} > out", 0.012)
    return v.left("out", words + "\n"), words + "\n"


@step
def letters_of_the_world(v):
    words = "çğıöşü İĞ € 東京 😀"
    v.hand("echo ")
    for letter in words:
        v.type(letter.encode())
        time.sleep(0.02)
    v.line(" > out")
    return v.left("out", words + "\n"), words + "\n"


@step
def behind_a_build_that_writes(v):
    v.line("for i in $(seq 1 500); do echo compiling part $i; sleep 0.002; done")
    time.sleep(0.3)
    v.line("echo behind > out", 0.03)
    return v.left("out", "behind\n", 12), "behind\n"


@step
def a_shell_in_a_terminal_inside(v):
    """As behind ssh: KOVAN sees the program in front and not the shell."""
    v.line(f"{sys.executable} -I -c \"import pty; pty.spawn(['bash', '--norc', '--noprofile'])\"")
    time.sleep(1)
    v.line("stty size")
    v.line("echo inside > out")
    v.line("exit")
    time.sleep(0.4)
    v.line("echo outside >> out")
    return v.left("out", "inside\noutside\n"), "inside\noutside\n"


def play(step, fresh, program=None):
    place = root / f"{step.__name__[:20]}-{'f' if fresh else 'p'}{STEPS.index(step)}"
    place.mkdir(mode=0o700)
    view = None
    try:
        view = View(place, fresh, program=program(step) if program else None)
        got, want = step(view)
        return got, want, view.refused, view.ended, "" if got == want else view.screen()
    finally:
        if view:
            view.end()
        # Also where the view did not come so far: its server is not left behind.
        subprocess.run([TMUX, "-S", str(place / "s"), "kill-server"], capture_output=True)


def known():
    """Whether this program has the flag at all. Without it the steps are played once, and hold the plain view.
    The view is asked and not own_view: the flag can be there while no window is told of it yet, and is to be tried then above all."""
    place = root / "asked"
    place.mkdir(mode=0o700)
    env = {"PATH": "/usr/bin:/bin", "HOME": str(place), "XDG_RUNTIME_DIR": str(place), "LANG": "C.UTF-8", "SHELL": "/bin/sh"}

    def refuses(word):
        # A pane that is nowhere, so no view begins. A word that it does not know is refused before that.
        said = subprocess.run([KOVAN, "-S", str(place / "s"), "machine-join", "1.1.0.0.0.1", "--interactive", "--own-window", "--sight", "--smooth",
                               "--frame-ack", "--last", word], env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=20)
        return "invalid machine-join flags" in said.stderr

    if refuses("--fit") or not refuses("--no-such-word"):
        sys.exit("person: the program answers in another way when it does not know a word of its view")
    return not refuses("--fresh-input")


def compared(step, both, program):
    said = []
    plain, want, _, over, screen = play(step, False, program)
    if plain != want or over:
        said.append(f"{'without the flag it is no trial: ' if both else ''}{plain!r}, not {want!r}{', and the view ended' if over else ''}\n{screen}")
    if both:
        fresh, _, refused, ended, late = play(step, True, program)
        if fresh != plain:
            said.append(f"with --fresh-input {fresh!r}, without it {plain!r}\n{late}")
        if refused or ended:
            said.append(f"with --fresh-input {refused} times refused{', and the view ended' if ended else ''}")
    return step.__name__.replace("_", " "), said


def main(where, program=None):
    both = known()
    wanted = [s for s in STEPS if not sys.argv[1:] or any(word in s.__name__ for word in sys.argv[1:])]
    for name in sorted({s.needs for s in wanted if not shutil.which(getattr(s, "needs", "sh"))}):
        print(f"does not apply here: the steps with {name}, there is none")
    wanted = [s for s in wanted if shutil.which(getattr(s, "needs", "sh"))]
    # A few beside each other: a crowd of them would try the computer and not the view.
    with ThreadPoolExecutor(5) as pool:
        results = list(pool.map(lambda step: compared(step, both, program), wanted))
    red = [(name, said) for name, said in results if said]
    for name, said in red:
        print(f"RED  {name}: " + "\n     ".join(said), file=sys.stderr)
    if red or not results:
        print(f"a person {where}: {len(red)} of {len(results)} steps are red: {', '.join(name for name, _ in red)}", file=sys.stderr)
        sys.exit(1)
    print(f"PASS  a person {where}: {len(results)} steps leave behind what they are for"
          + (", the same with --fresh-input and without it, and no key is refused" if both else ". This program has no --fresh-input"))


if __name__ == "__main__":
    main("at a shell")
