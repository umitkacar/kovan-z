#!/usr/bin/env python3
"""What a program in a pane copies reaches the terminal around a view: `machine-join ... --copies`. Run from the project root.

It is a switch of a person, `kovan settings clipboard`, and off as it comes. Servers that KOVAN has begun with it and without, panes whose program says the words of a copy (OSC 52), and real views in terminals of this test.
Nothing here knows a real clipboard. KOVAN_BIN names the program.
"""
import base64
import fcntl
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
import time

KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
CORE = os.path.join(os.path.dirname(os.path.dirname(KOVAN)), "core", "tmux")
TMUX = CORE if os.path.exists(CORE) else shutil.which("tmux")
root = pathlib.Path(tempfile.mkdtemp(prefix="kv-co-", dir=os.environ.get("TMPDIR") or "/tmp")).resolve()
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN", "SSH_"))}
env.update(HOME=str(root), XDG_STATE_HOME=str(root / "state"), XDG_RUNTIME_DIR=str(root), TMUX_TMPDIR=str(root), SHELL="/bin/sh", TERM="xterm-256color", LC_ALL="C.UTF-8")
OWN = str(root / f"tmux-{os.getuid()}" / "kovan")
OTHER = str(root / "other")
EVERYDAY = str(root / f"tmux-{os.getuid()}" / "default")
SETTINGS = root / "home" / ".config" / "kovan" / "settings.toml"
env.update(KOVAN_TEST_HOME=str(root / "home"), KOVAN_TEST_ETC=str(root / "etc"))
COPY = re.compile(rb"\x1b\]52;([^;]*);([^\x07\x1b]*)(?:\x07|\x1b\\)")
SAID = re.compile(rb"\x1b\]5682;copied;(\w+)\x1b\\")
asked = []
# Key s: say what the file holds. All that it reads stands in its log.
PROGRAM = r'''
import os, sys, tty
tty.setraw(0)
log = open(sys.argv[1] + ".keys", "ab", buffering=0)
os.write(1, b"ready\r\n")
while True:
    got = os.read(0, 65536)
    log.write(got)
    if got == b"s":
        data = open(sys.argv[1] + ".say", "rb").read()
        while data: data = data[os.write(1, data):]
        os.write(1, b"said\r\n")
'''


def fail(*words):
    print("copies:", *words, file=sys.stderr)
    sys.exit(1)


def tmux(*words, on=OWN):
    return subprocess.run([TMUX, "-S", on, *words], env=env, capture_output=True, text=True, timeout=20).stdout.rstrip("\n")


def copy(text, kind=b"c"):
    return b"\x1b]52;" + kind + b";" + base64.b64encode(text) + b"\x1b\\"


class Pane:
    def __init__(self, name, on=OWN, session="copies"):
        self.on, self.file = on, root / name
        words = [sys.executable, "-I", str(root / "program.py"), str(self.file)]
        if on == OWN:
            self.id = tmux("new-window", "-d", "-P", "-F", "#{pane_id}", "-t", f"{session}:", *words, on=on)
        else:
            self.id = tmux("-f", "/dev/null", "new-session", "-d", "-P", "-F", "#{pane_id}", "-s", session, "-x", "80", "-y", "24", *words, on=on)
        self.pin = tmux("display-message", "-p", "-t", self.id, "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}", on=on)
        self.wait(lambda: "ready" in tmux("capture-pane", "-p", "-t", self.id, on=on), "does not begin")
        self.saids = 0

    def wait(self, what, why, seconds=5):
        end = time.monotonic() + seconds
        while not what():
            if time.monotonic() > end:
                fail(self.file.name, why)
            time.sleep(0.01)

    def says(self, data, seconds=5):
        self.file.with_suffix(".say").write_bytes(data)
        self.saids += 1
        tmux("send-keys", "-t", self.id, "s", on=self.on)
        self.wait(lambda: tmux("capture-pane", "-p", "-S", "-", "-t", self.id, on=self.on).count("said") >= self.saids, "has not said it", seconds)

    def got(self):
        return self.file.with_suffix(".keys").read_bytes().replace(b"s", b"", self.saids)

    def count(self):
        return tmux("show-options", "-pqv", "-t", self.id, "@kovan-copied", on=self.on)


class Client:
    """A plain tmux client that somebody has attached by hand. What stands in `seen` has reached its terminal."""
    def __init__(self):
        self.fd, there = pty.openpty()
        fcntl.ioctl(there, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
        self.program = subprocess.Popen([TMUX, "-S", OWN, "attach-session", "-t", "=copies"], stdin=there, stdout=there, stderr=there, env=env, start_new_session=True)
        os.close(there)
        self.seen = b""
        end = time.monotonic() + 5
        while not tmux("list-clients", "-F", "#{client_name}"):
            if time.monotonic() > end:
                fail("no client")
            self.look(0.02)

    def look(self, seconds):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if select.select([self.fd], [], [], 0.02)[0]:
                self.seen += os.read(self.fd, 1 << 20)

    def gets(self, pane, text):
        self.look(0.2)
        self.seen = b""
        pane.says(copy(text))
        self.look(0.5)
        return base64.b64encode(text) in self.seen

    def end(self):
        tmux("detach-client", "-a", "-s", "=copies", ";", "detach-client", "-s", "=copies")
        self.program.wait(5)
        os.close(self.fd)


class View:
    def __init__(self, pane, *more, on=OWN):
        self.fd, there = pty.openpty()
        fcntl.ioctl(there, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
        words = [KOVAN, "-S", on, "machine-join", pane.pin, "--interactive", "--own-window", "--follow-pane", "--last", *more]
        self.program = subprocess.Popen(words, stdin=there, stdout=there, stderr=there, env=env, start_new_session=True)
        os.close(there)
        self.seen = b""
        if not self.until(lambda: b"ready" in self.seen or b"said" in self.seen):
            fail("no picture", self.seen[-2000:])

    def read(self, wait):
        # All that lies there, before anybody looks at it: a terminal gives one or four kilobytes at a time, and the longest copy has a thousand.
        parts, end = [], time.monotonic() + 0.2
        while select.select([self.fd], [], [], 0 if parts else wait)[0] and time.monotonic() < end + wait:
            try:
                parts.append(os.read(self.fd, 1 << 20))
            except OSError:   # Linux says the end so, macOS by an empty read
                break
            if not parts[-1]:
                break
        if parts:
            self.seen += b"".join(parts)
            while b"\x1b[5n" in self.seen:
                self.seen = self.seen.replace(b"\x1b[5n", b"", 1)
                os.write(self.fd, b"\x1b[0n")

    def until(self, what, seconds=5.0):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if what():
                return True
            self.read(0.02)
        return False

    def copies(self):
        asked.extend(text for _, text in COPY.findall(self.seen) if text == b"?")
        return [base64.b64decode(text) for _, text in COPY.findall(self.seen)]

    def gives(self, texts, words, why, rest=0.7, seconds=5.0):
        """These copies and these words in place of one, in their order, and no more of them for a moment."""
        self.until(lambda: len(self.copies()) >= len(texts) and len(SAID.findall(self.seen)) >= len(words), seconds)
        self.until(lambda: False, rest)
        if self.copies() != texts or SAID.findall(self.seen) != words:
            fail(why, "gives", [t[:60] for t in self.copies()], SAID.findall(self.seen), "in place of", [t[:60] for t in texts], words, "and ends with" if self.program.poll() is not None else "", self.seen[-300:])
        if any(kind != b"c" for kind, _ in COPY.findall(self.seen)):
            fail(why, "is no plain copy")
        self.seen = b""

    def type(self, data):
        os.write(self.fd, data)

    def end(self):
        self.program.terminate()
        self.until(lambda: self.program.poll() is not None)
        self.program.wait(1)
        os.close(self.fd)


def begin(word):
    """A server that KOVAN begins while the switch says this."""
    SETTINGS.write_text(f'clipboard = "{word}"\n' if word else "")
    SETTINGS.chmod(0o600)   # one that others can write to does not count
    subprocess.run([KOVAN, "start", "--detach", "copies"], env=env, check=True, stdout=subprocess.DEVNULL, timeout=20)


def options():
    return [tmux("show-options", "-sqv", name) for name in ("set-clipboard", "get-clipboard", "@kovan-copies")]


def ends():
    tmux("kill-session", "-t", "=copies")
    end = time.monotonic() + 5
    while tmux("list-sessions"):
        if time.monotonic() > end:
            fail("the server has not ended")
        time.sleep(0.02)


if b"KOVAN_TEST" not in pathlib.Path(KOVAN).read_bytes():
    print("SKIP  a release build has no settings of a test")
    sys.exit(0)
try:
    (root / "program.py").write_text(PROGRAM)
    (root / "etc").mkdir()
    SETTINGS.parent.mkdir(parents=True, mode=0o700)

    # As it comes, and with a word that forbids: tmux keeps its own way. No buffer, no word to a terminal that somebody has attached, no hook,
    # and the view says once that nothing will come.
    for word in (None, "forbidden"):
        begin(word)
        if options() != ["external", "buffer", ""] or "kovan" in tmux("show-hooks", "-g", "pane-set-clipboard"):
            fail("as it comes a server has", options())
        one = Pane("default" if word is None else word)
        tmux("select-window", "-t", one.id)
        client = Client()
        if client.gets(one, b"for nobody") or tmux("list-buffers"):
            fail("as it comes a copy goes out")
        client.end()
        view = View(one, "--sight", "--copies")
        view.gives([], [b"off"], "as it comes")
        one.says(copy(b"nor for the view"))
        view.gives([], [], "as it comes, once")
        # Whoever switches it on changes no server that runs.
        SETTINGS.write_text('clipboard = "use"\n')
        subprocess.run([KOVAN, "start", "--detach", "second"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
        if options() != ["external", "buffer", ""]:
            fail("a server that runs has changed", options())
        view.end()
        tmux("kill-session", "-t", "=second")
        ends()

    begin("use")
    if options() != ["on", "off", "0"]:
        fail("switched on a server has", options())
    one, two = Pane("one"), Pane("two")

    # tmux's own way with it: a terminal that somebody has attached gets the copies of the panes that it shows, and tmux's paste key the newest.
    tmux("select-window", "-t", one.id)
    client = Client()
    if not client.gets(one, b"in sight") or client.gets(two, b"in another window"):
        fail("an attached client gets the wrong copies")
    client.end()
    tmux("set-buffer", "of a person")
    one.says(copy(b"of the program, behind it"))
    if tmux("show-buffer") != "of the program, behind it":
        fail("the paste key gives", tmux("show-buffer"))

    # A program that asks what the clipboard holds gets nothing, its own copy as little as the one of another pane.
    two.says(copy(b"the secret of two"))
    tmux("set-buffer", "what a person has copied in tmux")
    for question in (b"\x1b]52;c;?\x1b\\", b"\x1b]52;;?\x07", b"\x1b]52;p;?\x07"):
        one.says(question)
        two.says(question)
    time.sleep(0.3)
    if one.got() or two.got():
        fail("a question is answered:", one.got()[:80], two.got()[:80])

    # What was copied before the view began is not brought up. Then each copy comes once, whole.
    one.says(copy(b"older than the view"))
    view = View(one, "--sight", "--copies")
    view.gives([], [], "an old copy")
    family = "👨‍👩‍👧‍👦"
    for text in ("hello", "ğüşıöç İĞÜŞÖÇ", family, "one\ntwo\n\tthree\n", "ends with a line end\n"):
        one.says(copy(text.encode()))
        view.gives([text.encode()], [], text, 0.3)
    one.says(copy(b"by BEL")[:-2] + b"\x07")
    view.gives([b"by BEL"], [], "a copy that ends with BEL", 0.3)
    long = b"".join(b"line %d \xc4\x9f\n" % i for i in range(8000))
    one.says(copy(long))
    view.gives([long], [], "100 kB")
    # The longest that tmux takes from a program, and one more: tmux drops that without a word, so nobody can say so.
    # A busy computer takes its time with a mebibyte.
    one.says(copy(b"x" * 786426), 30)
    view.gives([b"x" * 786426], [], "the longest", seconds=30)
    one.says(copy(b"x" * 786427), 30)
    view.gives([], [], "longer than tmux takes")
    one.says(copy(b"first") + copy(b"second"))
    view.gives([b"second"], [], "two at once, the last counts")
    # No question, no broken word and no empty one is a copy.
    one.says(b"\x1b]52;c;?\x1b\\" + b"\x1b]52;c;*** no ***\x1b\\")
    view.gives([], [], "a question and no base64")
    if one.got():
        fail("the program was told", one.got()[:80])

    # Of another pane: nothing. Of both between two looks: nobody can say whose the newest is, so no text at all.
    two.says(copy(b"the secret of two"))
    view.gives([], [], "a copy of the neighbour")
    for pane, text in ((one, b"mine"), (two, b"the secret of two")):
        pane.file.with_suffix(".say").write_bytes(copy(text))
        pane.saids += 1
    counts = (one.count(), two.count())
    os.kill(view.program.pid, 19)   # it looks at neither before both have copied
    tmux("send-keys", "-t", one.id, "s", ";", "send-keys", "-t", two.id, "s")
    one.wait(lambda: one.count() != counts[0] and two.count() != counts[1], "both have not copied")
    os.kill(view.program.pid, 18)
    view.gives([], [b"unsure"], "both at once")
    one.says(copy(b"mine again"))
    view.gives([b"mine again"], [], "the next one", 0.3)

    # A script puts something into tmux behind the copy and before the view looks. That is newer, and is not what the pane has copied.
    one.file.with_suffix(".say").write_bytes(copy(b"of the pane"))
    one.saids += 1
    count = one.count()
    os.kill(view.program.pid, 19)
    tmux("send-keys", "-t", one.id, "s")
    one.wait(lambda: one.count() != count, "has not copied")
    tmux("set-buffer", "of a script")
    os.kill(view.program.pid, 18)
    view.gives([b"of the pane"], [], "a script behind the copy")

    # Nobody sees it: no text, also not when somebody comes back.
    view.type(b"\x1b[2t")
    view.until(lambda: False, 0.3)
    one.says(copy(b"copied behind"))
    view.until(lambda: False, 0.3)
    view.type(b"\x1b[1t")
    view.gives([], [b"unseen"], "a copy behind")
    one.says(copy(b"in front"))
    view.gives([b"in front"], [], "in front again", 0.3)

    # Keys go to the program as ever, and nothing has asked the terminal around the view what its clipboard holds.
    view.type(b"k")
    one.wait(lambda: one.got() == b"k", "gets no key")
    if asked:
        fail("the terminal was asked for its clipboard")

    # A person marks and copies in tmux's own way: that is a copy of this pane, too.
    tmux("copy-mode", "-t", one.id, ";", "send-keys", "-t", one.id, "-X", "history-top", ";", "send-keys", "-t", one.id, "-X", "select-word", ";", "send-keys", "-t", one.id, "-X", "copy-selection-and-cancel")
    view.gives([b"ready"], [], "copy mode")
    view.end()

    # Without the flag there is no such word, and the options of a person's own server stay as they are.
    plain = View(one, "--sight")
    one.says(copy(b"nobody asked"))
    plain.gives([], [], "without the flag")
    plain.end()
    alone = Pane("alone", OTHER, "person")
    view = View(alone, "--sight", "--copies", on=OTHER)
    alone.says(copy(b"on the server of a person"))
    view.gives([], [b"off"], "a server that KOVAN has not begun")
    view.end()
    for option, wanted in (("set-clipboard", "external"), ("get-clipboard", "buffer")):
        if tmux("show-options", "-sv", option, on=OTHER) != wanted:
            fail("KOVAN has changed", option, "of a person")
    if "kovan" in tmux("show-hooks", "-g", "pane-set-clipboard", on=OTHER):
        fail("KOVAN has a hook on the server of a person")
    without = subprocess.run([KOVAN, "-S", OWN, "machine-join", one.pin, "--interactive", "--own-window", "--copies"], env=env, capture_output=True, text=True)
    if without.returncode == 0 or "--copies needs --sight" not in without.stderr:
        fail("--copies alone", without)

    # The server that a person uses every day, set as many are: copies go out, and a question for the clipboard is answered with the newest one.
    # KOVAN does not touch it. The lines that `kovan settings clipboard use` says, typed there, take it in, and the answers end.
    env["PATH"] = os.path.dirname(TMUX) + ":" + env["PATH"]
    shell = tmux("-f", "/dev/null", "new-session", "-d", "-P", "-F", "#{pane_id}", "-s", "everyday", "-x", "200", "-y", "50", "/bin/sh", on=EVERYDAY)
    tmux("set-option", "-s", "set-clipboard", "on", on=EVERYDAY)
    alone = Pane("everyday", EVERYDAY, "programs")
    alone.says(copy(b"a secret") + b"\x1b]52;c;?\x07")
    alone.wait(lambda: b"52;" in alone.got(), "gets no answer, so this shows nothing")
    alone.file.with_suffix(".keys").write_bytes(b"s" * alone.saids)
    view = View(alone, "--sight", "--copies", on=EVERYDAY)
    alone.says(copy(b"before the lines"))
    view.gives([], [b"off"], "a server of every day")
    view.end()
    page = root / "page"

    def types(line):
        tmux("send-keys", "-t", shell, "-l", line, on=EVERYDAY)
        tmux("send-keys", "-t", shell, "Enter", on=EVERYDAY)

    types(f"'{KOVAN}' settings clipboard use > '{page}' 2>&1; echo ended >> '{page}'")
    alone.wait(lambda: page.exists() and page.read_text().endswith("ended\n"), "the command does not end")
    said = page.read_text()
    words, begin, rest = said.partition("\n  tmux set-option ")
    if not begin or "They also change this for that server:" not in words:
        fail("no lines for a server of one's own, or not what they change", said)
    lines = (begin + rest)[1:].removesuffix("ended\n")
    if tmux("show-options", "-sqv", "@kovan-copies", on=EVERYDAY) or tmux("show-options", "-sv", "get-clipboard", on=EVERYDAY) != "buffer":
        fail("the command has changed a server that KOVAN has not begun")
    for line in lines.splitlines():
        types(line)
    alone.wait(lambda: "kovan" in tmux("show-hooks", "-g", "pane-set-clipboard", on=EVERYDAY), "the lines have done nothing: " + lines)
    view = View(alone, "--sight", "--copies", on=EVERYDAY)
    alone.says(copy(b"hello"))
    view.gives([b"hello"], [], "a server of every day behind the lines")
    alone.says(copy(b"a secret") + b"\x1b]52;c;?\x07")
    view.gives([b"a secret"], [], "and the next")
    if alone.got():
        fail("a question is still answered:", alone.got()[:80])
    view.end()
    # The form for ~/.tmux.conf, as both pages have it, does the same.
    names = ("set-clipboard", "get-clipboard", "@kovan-copies")
    hook = tmux("show-hooks", "-g", "pane-set-clipboard", on=EVERYDAY)
    tmux("kill-session", "-t", "=programs", on=EVERYDAY)
    tmux("kill-session", "-t", "=everyday", on=EVERYDAY)
    for page in ("docs/cli.md", "docs/tr/cli.md"):
        block = [part for part in pathlib.Path(page).read_text().split("```text\n") if part.startswith("set-option -sq get-clipboard off")]
        conf, server = root / "tmux.conf", str(root / page.replace("/", "-"))
        conf.write_text(block[0].split("```")[0])
        tmux("-f", str(conf), "new-session", "-d", "-s", "conf", "sleep 60", on=server)
        got = [tmux("show-options", "-sqv", name, on=server) for name in names], tmux("show-hooks", "-g", "pane-set-clipboard", on=server)
        # And the line that takes it back.
        back = [part for part in pathlib.Path(page).read_text().split("```text\n") if part.startswith("tmux set-hook -gu")]
        subprocess.run(["sh", "-c", back[0].split("```")[0]], env={**env, "TMUX": server + ",1,0"}, check=True, timeout=20)
        after = [tmux("show-options", "-sqv", name, on=server) for name in names]
        if after != ["external", "buffer", ""] or "kovan" in tmux("show-hooks", "-g", "pane-set-clipboard", on=server):
            fail(page, "does not take it back:", after)
        tmux("kill-session", "-t", "=conf", on=server)
        if got != (["on", "off", "0"], hook):
            fail(page, "has another form:", got, "in place of", hook)
    ends()

    # Where tmux cannot be told to answer nobody, nothing is switched on. Its stand-in does not know that option, as tmux 3.4.
    stand_in = root / "old" / "core"
    stand_in.mkdir(parents=True)
    old = stand_in / "tmux"
    old.write_text("#!" + sys.executable + " -I\nimport os, sys\nos.execv(" + repr(TMUX) + ", [" + repr(TMUX) + "] + [a.replace('get-clipboard off', 'get-nothing off').replace('#{get-clipboard}', '#{get-nothing}') for a in sys.argv[1:]])\n")
    old.chmod(0o755)
    (root / "old" / "debug").mkdir()
    kovan = root / "old" / "debug" / "kovan"
    shutil.copy2(KOVAN, kovan)
    subprocess.run([str(kovan), "start", "--detach", "copies"], env=env, check=True, stdout=subprocess.DEVNULL, timeout=20)
    if options() != ["external", "buffer", ""]:
        fail("switched on where a question would be answered:", options())
    print("copies: what a pane copies reaches its own view, once and whole, and nobody else's text ever does")
finally:
    for server, session in ((OWN, "=copies"), (OTHER, "=person"), (EVERYDAY, "=programs"), (EVERYDAY, "=everyday")):
        if os.path.exists(server):
            tmux("kill-session", "-t", session, on=server)
