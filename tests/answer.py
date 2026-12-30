#!/usr/bin/env python3
"""A digit goes only while the question still stands there: `machine-join ... --answer`. Run from the project root.

A made-up agent shows screens of Claude Code (tests/questions) and writes down each key that it gets, with the question that it had on its
screen then, how long ago it had drawn it, and the last question that tmux had read when it sent the key. A real view of KOVAN stands in a terminal of this test, which says the word
`ESC ] 5682 ; answer ; HASH ; N ESC \\` as a window does. KOVAN_BIN names the program. KOVAN_ANSWER_ROUNDS: how many answers the last part
gives while the question changes by lot.
"""
import fcntl
import json
import os
import pathlib
import pty
import random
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
ROUNDS = int(os.environ.get("KOVAN_ANSWER_ROUNDS", "300"))
HERE = pathlib.Path(__file__).resolve().parent
root = pathlib.Path(tempfile.mkdtemp(prefix="kv-an-", dir=os.environ.get("TMPDIR") or "/tmp")).resolve()
SOCKET = str(root / "s")
env = {k: v for k, v in os.environ.items() if not k.startswith(("TMUX", "KOVAN"))}
env.update(KOVAN_LANGUAGE="en", HOME=str(root), XDG_STATE_HOME=str(root / "state"), XDG_RUNTIME_DIR=str(root), SHELL="/bin/sh", TERM="xterm-256color", LC_ALL="C.UTF-8")

AGENT = r'''
import os, random, select, sys, time, tty
root, kovan = sys.argv[1], sys.argv[2]
tty.setraw(0)
os.system(kovan + " report claude blocked >/dev/null 2>&1")
reported = time.monotonic()
log = open(root + "/keys", "w", buffering=1)
name, drawn, longest, spin, turned, due = "", 0.0, 0.0, 0.0, 0, float("inf")
coming, mute = [], False
STATUS = b"\x1b[0n"
asked, known, came = [], "", b""
# Before each screen stands the question for the status of the terminal. tmux answers it when it begins to read that screen, and in the same line in
# which its keys come. So the order of the two says what tmux had read when it sent a key, however long either of them has lain there.
def draw(new):
    global name, drawn
    text = open(root + "/screens/" + new).read().rstrip("\n").replace("\n", "\r\n")
    name, drawn = new, time.monotonic()
    asked.append(new)
    os.write(1, ("\x1b[5n\x1b[H\x1b[2J" + text).encode())
def lot():
    return time.monotonic() + random.uniform(0.001, longest)
heard, behind = "", []
while True:
    if time.monotonic() - reported > 15:
        os.system(kovan + " report claude blocked >/dev/null 2>&1")
        reported = time.monotonic()
    try:
        for word in open(root + "/say").read().split("\n"):
            if word and word > heard:
                heard = word
                _, what, *more = word.split(" ")
                if what == "draw":
                    longest, due = 0.0, float("inf")
                    draw(more[0])
                elif what == "then":    # behind the next digit: these screens, each so many seconds later. "-" alone: nothing
                    behind = [(float(m.split(":")[0]), m.split(":")[1]) for m in more if m != "-"]
                    mute = more == ["-"]
                elif what == "lot":
                    longest = float(more[0]); due = lot()
                elif what == "spin":
                    spin = float(more[0])
                open(root + "/heard", "w").write(heard)
    except FileNotFoundError:
        pass
    wait = min(0.02, max(0.0, due - time.monotonic()))
    if select.select([0], [], [], spin or wait)[0]:
        came += os.read(0, 1024)
        while came and not (len(came) < len(STATUS) and STATUS.startswith(came)):
            if came.startswith(STATUS):
                known, came = asked.pop(0), came[len(STATUS):]
                continue
            key, came = came[0], came[1:]
            log.write("%d %s %.3f %s\n" % (key, name, (time.monotonic() - drawn) * 1000, known))
            if behind:
                coming, behind = [(time.monotonic() + s, new) for s, new in behind], []
            elif not mute and not coming and not longest and name:
                os.write(1, b"\x1b[s\x1b[u")
    while coming and time.monotonic() >= coming[0][0]:
        draw(coming.pop(0)[1])
    if spin:
        turned += 1
        os.write(1, ("\x1b[s\x1b[1;1H" + "|/-\\"[turned % 4] + "\x1b[u").encode())
    if time.monotonic() >= due:
        draw(random.choice([n for n in ("a", "b", "c") if n != name]))
        due = lot()
'''


def fail(*words):
    print("answer:", *words, file=sys.stderr)
    sys.exit(1)


def tmux(*words):
    return subprocess.run([TMUX, "-S", SOCKET, *words], env=env, capture_output=True, text=True, timeout=20).stdout.rstrip("\n")


def until(what, seconds=5.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if what():
            return True
        for v in ALL:   # a terminal takes what the program writes, also while somebody waits for something else
            if v.fd >= 0:
                try: v.read(0)
                except (OSError, ValueError): pass
        time.sleep(0.01)
    return False


ALL = []


said = 0


def say(*words):
    """Tells the agent something, and waits until it has heard it."""
    global said
    said += 1
    word = f"{said:06d} " + " ".join(words)
    (root / "say.new").write_text(word + "\n")
    (root / "say.new").rename(root / "say")
    if not until(lambda: (root / "heard").exists() and (root / "heard").read_text() == word):
        fail("the agent does not hear", word)


def keys():
    rows = [r.split(" ") for r in (root / "keys").read_text().splitlines()]
    return [(chr(int(k)), name, float(age)) for k, name, age, _ in rows]


def known():
    """For each of them the question that tmux had read last when it sent the key."""
    return [r.split(" ")[3] for r in (root / "keys").read_text().splitlines()]


def came(had, wanted):
    """The keys behind the first `had`: waits until as many as wanted are there, and then a moment for one too many."""
    until(lambda: len(keys()) >= had + wanted)
    time.sleep(0.05)
    return keys()[had:]


def classify(text):
    done = subprocess.run([KOVAN, "classify", "--agent", "claude", "--question"], input=text, env=env, capture_output=True, text=True)
    return json.loads(done.stdout)


class View:
    """A terminal with a view of KOVAN in it, as a window opens one."""

    def __init__(self, pin, *more):
        self.fd, there = pty.openpty()
        fcntl.ioctl(there, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 100, 0, 0))
        words = [KOVAN, "-S", SOCKET, "machine-join", pin, "--interactive", "--own-window", "--last", *more]
        self.program = subprocess.Popen(words, stdin=there, stdout=there, stderr=there, env=env, start_new_session=True)
        os.close(there)
        self.seen = b""
        ALL.append(self)

    def read(self, wait):
        if select.select([self.fd], [], [], wait)[0]:
            try:
                self.seen += os.read(self.fd, 65536)
            except OSError:
                return False
            # Terminals say that they are there, and what they do with a paste.
            for ask, answer in ((b"\x1b[5n", b"\x1b[0n"),):
                while ask in self.seen:
                    self.seen = self.seen.replace(ask, b"", 1)
                    os.write(self.fd, answer)
        return True

    def shows(self, mark, seconds=5.0):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if mark in self.seen:
                return True
            self.read(0.02)
        return False

    def write(self, data):
        os.write(self.fd, data)

    def answer(self, hash_, n, seconds=4.0):
        """What the view says to this word, or None."""
        self.seen = re.sub(rb"\x1b\]5682;answered;[^\x1b]*\x1b\\", b"", self.seen)
        self.write(f"\x1b]5682;answer;{hash_};{n}\x1b\\".encode())
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            found = re.search(rb"\x1b\]5682;answered;([0-9a-f]{64});([a-z]+)\x1b\\", self.seen)
            if found:
                if found[1].decode() != hash_:
                    fail("an answer to another question", found[0])
                return found[2].decode()
            self.read(0.005)
        return None

    def end(self):
        self.program.terminate()
        until(lambda: self.program.poll() is not None)
        self.program.wait(1)
        os.close(self.fd)
        self.fd = -1


try:
    # Four screens. b differs from a in one sign of the command, and the command of c stands in the talk above it as well.
    (root / "screens").mkdir()
    first = (HERE / "questions" / "claude-command.txt").read_text()
    old = "npm run clean -- --all"
    screens = {"a": first, "b": first.replace(f" {old}\n╌", " npm run clean -- --alL\n╌"),
               "c": first.replace(f"$ {old}", "$ npm run clean ---all").replace(f" {old}\n╌", " npm run clean ---all\n╌"),
               "none": first[:first.index("────")]}
    for name, text in screens.items():
        (root / "screens" / name).write_text(text)
    hashes = {name: classify(screens[name])["hash"] for name in "abc"}
    if len(set(hashes.values())) != 3:
        fail("the screens are no three questions", hashes)
    (root / "agent.py").write_text(AGENT)
    tmux("-f", "/dev/null", "new-session", "-d", "-s", "w", "-x", "100", "-y", "40", sys.executable, "-I", str(root / "agent.py"), str(root), KOVAN)
    if not until(lambda: tmux("show-options", "-pqv", "-t", "=w:", "@kovan-report").count("/") == 2):
        fail("the agent has not begun:", tmux("capture-pane", "-p", "-t", "=w:"))
    say("draw", "a")
    pin = tmux("display-message", "-p", "-t", "=w:", "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}")
    flags = json.loads(subprocess.run([KOVAN, "-S", SOCKET, "snapshot", "--views"], env=env, capture_output=True, text=True).stdout)
    if "--answer" not in flags["own_view"]:
        fail("nobody can know that there is --answer", flags["own_view"])
    needs = subprocess.run([KOVAN, "-S", SOCKET, "machine-join", pin, "--interactive", "--own-window", "--answer"], env=env, capture_output=True, text=True)
    if needs.returncode == 0 or "--answer needs --sight" not in needs.stderr:
        fail("--answer alone:", needs.stderr)

    view = View(pin, "--sight", "--answer")
    if not view.shows(b"proceed"):
        fail("the view shows nothing:", view.seen[-400:])

    def wants(name, n, word, met):
        had = len(keys())
        got = view.answer(hashes[name], n)
        now = [(key, at) for key, at, _ in came(had, len(met))]
        if got != word or now != met:
            fail(f"question {name}, digit {n}: {got} and not {word}; the agent got {now} and not {met}")

    def fresh(name):
        """This question, and nobody has given it a digit yet."""
        say("draw", name)
        tmux("set-option", "-pu", "-t", "=w:", "@kovan-answered")

    wants("a", 1, "sent", [("1", "a")])
    fresh("a")
    wants("a", 4, "sent", [("4", "a")])
    wants("a", 5, "refused", [])
    for other in ("b", "c", "none"):
        say("draw", other)
        wants("a", 1, "changed", [])
    say("draw", "c")
    wants("c", 2, "sent", [("2", "c")])
    print("PASS  a digit goes to the question that was named, and to no other: one sign, the same command twice, none at all")

    # Two words for one question, in one write, as when a line hangs and somebody presses again. The agent needs a moment for its next
    # question, and may draw the old one once more before that. The second digit goes to nobody.
    for then in (("0.15:b",), ("0.02:a", "0.15:b"), ("0.02:a", "0.3:a", "0.6:none"), ("-",)):
        fresh("a")
        say("then", *then)
        had = len(keys())
        view.seen = b""
        view.write(f"\x1b]5682;answer;{hashes['a']};1\x1b\\".encode() * 2)
        end = time.monotonic() + 4
        while time.monotonic() < end and view.seen.count(b";answered;") < 2:
            view.read(0.01)
        words = [w.decode() for w in re.findall(rb"\x1b\]5682;answered;[0-9a-f]{64};([a-z]+)\x1b\\", view.seen)]
        time.sleep(0.2)
        met = [(key, at) for key, at, _ in came(had, 1)]
        if words != ["sent", "refused" if then == ("-",) else "changed"] or met != [("1", "a")]:
            fail("two words for one question:", then, words, met)
    # A word for another question, or a digit that is no choice, changes nothing in that.
    fresh("a")
    say("then", "0.6:b")
    words = [view.answer(*w) for w in ((hashes["a"], 1), (hashes["b"], 1), (hashes["a"], 9), (hashes["a"], 1))]
    if words != ["sent", "changed", "refused", "changed"]:
        fail("something else between the two:", words)
    # The agent has taken the digit for nothing and asks on: a second one goes, when that has stood there for three seconds.
    fresh("a")
    say("then", "0.02:a")
    words = [view.answer(hashes["a"], 1), view.answer(hashes["a"], 2)]
    time.sleep(2.5)
    words.append(view.answer(hashes["a"], 2))
    until(lambda: keys()[-1][0] == "2")
    if words != ["sent", "refused", "sent"] or [k for k, _, _ in keys()[-2:]] != ["1", "2"]:
        fail("a question that stays:", words, keys()[-2:])
    # What somebody else has written there is no word of ours: no digit, and nothing of it is a command for tmux.
    for foreign in ("x", hashes["a"], hashes["b"] + ".1", "0" * 63 + "g.1.1.1.1", hashes["b"] + ".1.1.1.1.1", "#{pid}", "},1} } ; set-option -g @hit 1 ; {", ""):
        fresh("a")
        tmux("set-option", "-p", "-t", "=w:", "@kovan-answered", foreign)
        wants("a", 1, "refused" if foreign else "sent", [] if foreign else [("1", "a")])
    if tmux("show-options", "-gqv", "@hit"):
        fail("a value of the pane has become a command")

    # Somebody makes the terminal narrower: tmux folds the rows, and the same question has another name. The agent has not taken the first
    # digit yet; or it has, and shows its old question for a while.
    def asked():
        done = subprocess.run([KOVAN, "-S", SOCKET, "question", pin, "--json"], env=env, capture_output=True, text=True)
        found = json.loads(done.stdout)["question"] if done.returncode == 0 else None
        return found and found["hash"]

    fresh("a")
    for narrow in range(99, 40, -1):
        tmux("resize-window", "-t", "=w:", "-x", str(narrow), "-y", "40")
        name = asked()
        if name not in (None, hashes["a"]) and view.answer(name, 1) == "sent":
            break
    else:
        fail("no width gives the question another name")
    for then in ("-", "0.3:a"):
        tmux("resize-window", "-t", "=w:", "-x", "100", "-y", "40")
        fresh("a")
        say("then", then)
        had = len(keys())
        words = [view.answer(hashes["a"], 1)]
        tmux("resize-window", "-t", "=w:", "-x", str(narrow), "-y", "40")
        time.sleep(0.6)
        name = asked()
        words.append(view.answer(name, 2))
        time.sleep(2.5)
        words.append(view.answer(asked(), 3))
        wanted = (["sent", "refused", "refused"], ["1"]) if then == "-" else (["sent", "refused", "sent"], ["1", "3"])
        met = [key for key, _, _ in came(had, len(wanted[1]))]
        if name in (None, hashes["a"]) or (words, met) != wanted:
            fail("a narrower terminal:", then, narrow, name, words, met)
    tmux("resize-window", "-t", "=w:", "-x", "100", "-y", "40")
    print(f"PASS  the same question under another name, at {narrow} columns in place of 100, gets no second digit either")

    # Somebody types the answer in the terminal, sees nothing move, and gives the word behind it. The agent does nothing for a while; it asks
    # something else; or it was no answer, and it draws its question again.
    for then, wait, words, wanted in (("-", 1.5, "aa", (["refused", "refused"], ["1"])), ("0.5:b", 0, "ab", (["changed", "sent"], ["1", "2"])),
                                      ("0.5:a", 1.5, "a", (["sent"], ["1", "2"]))):
        fresh("a")
        say("then", then)
        had = len(keys())
        view.write(b"1")
        if not until(lambda: len(keys()) == had + 1):
            fail("a key by hand", then)
        time.sleep(wait)
        said_ = [view.answer(hashes[name], 2) for name in words]
        met = [key for key, _, _ in came(had, len(wanted[1]))]
        if (said_, met) != wanted:
            fail("a word behind a key by hand:", then, said_, met)
    print("PASS  a word behind a key that somebody has typed there waits for the agent")

    # Two views of one agent, as on two computers, and one word from each. At the same moment, and while the agent thinks.
    other = View(pin, "--sight", "--answer")
    if not other.shows(b"proceed"):
        fail("a view beside it shows nothing")
    for thinks, apart in [(0.15, 0.0)] * 12 + [(0.5, 0.2), (1.5, 0.8), (4.0, 3.3)]:
        fresh("a")
        say("then", f"{thinks}:b")
        had = len(keys())
        for v in (view, other):
            v.seen = b""
        view.write(f"\x1b]5682;answer;{hashes['a']};1\x1b\\".encode())
        time.sleep(apart)
        other.write(f"\x1b]5682;answer;{hashes['a']};2\x1b\\".encode())
        end = time.monotonic() + 4
        while time.monotonic() < end and not all(b";answered;" in v.seen for v in (view, other)):
            for v in (view, other):
                v.read(0.005)
        words = [re.search(rb";answered;[0-9a-f]{64};([a-z]+)\x1b", v.seen) for v in (view, other)]
        words = [w and w[1].decode() for w in words]
        until(lambda: (root / "heard").exists() and tmux("capture-pane", "-p", "-t", "=w:").count("--alL"), 5)
        time.sleep(0.1)
        met = [(key, at) for key, at, _ in came(had, 1)]
        if words.count("sent") != 1 or met != [("12"[words.index("sent")], "a")] or not set(words) <= {"sent", "changed", "refused"}:
            fail("one word from each of two views:", thinks, apart, words, met)
    other.end()
    fresh("c")
    print("PASS  the second digit for one question waits for the agent, and meets no other question, from the same view or another one")

    # Nobody sees the view: it takes none. Behind the next word it does.
    view.write(b"\x1b[2t")
    wants("c", 1, "refused", [])
    view.write(b"\x1b[1t")
    wants("c", 1, "sent", [("1", "c")])
    fresh("c")
    # In copy mode the view ends by itself. When it is quicker than that, it says no.
    had = len(keys())
    tmux("copy-mode", "-t", "=w:")
    word = view.answer(hashes["c"], 1, 2)
    if word not in (None, "refused") or len(keys()) != had:
        fail("in copy mode:", word, keys()[had:])
    tmux("send-keys", "-t", "=w:", "-X", "cancel")
    if until(lambda: view.program.poll() is not None, 1):
        view = View(pin, "--sight", "--answer")
        if not view.shows(b"proceed"):
            fail("a new view shows nothing")
    wants("c", 1, "sent", [("1", "c")])
    print("PASS  a view that nobody sees and a pane in copy mode take none")

    # Something turns on the screen under the same question: as quickly as programs do it, and far more quickly than any does.
    for pause in ("0.05", "0.002"):
        say("spin", pause)
        had, words = len(keys()), []
        for turn in range(20):
            name = "ac"[turn % 2]
            fresh(name)
            words.append(view.answer(hashes[name], 1))
        say("spin", "0")
        sent = words.count("sent")
        got = len(came(had, sent))
        if not set(words) <= {"sent", "moving"} or got != sent or (pause == "0.05" and sent < 20):
            fail("under a screen that moves:", pause, words, got)
        print(f"PASS  something turns every {float(pause) * 1000:.0f} ms: {sent} of 20 sent, {words.count('moving')} moving, each key once")

    # Keys go as ever.
    view.write(b"x")
    if not until(lambda: keys()[-1][:2] == ("x", "c")):
        fail("a key behind it", keys()[-3:])
    view.end()

    # The question changes by lot, every 1 to 50 ms.
    view = View(pin, "--sight", "--answer")
    if not view.shows(b"proceed"):
        fail("the second view shows nothing")
    # A digit can meet another one: what the agent has written lies there for a moment before tmux reads it, and the digit for a moment before the agent
    # does. How long is a matter of the computer and of what else it has to do. What tmux has read already is a matter of the lock.
    had, sent, words = len(keys()), [], {}
    say("lot", "0.05")
    for _ in range(ROUNDS):
        name = random.choice("abc")
        word = view.answer(hashes[name], 1)
        words[word] = words.get(word, 0) + 1
        if word == "sent":
            sent.append(name)
        time.sleep(random.uniform(0, 0.01))
    say("draw", "a")
    met = came(had, len(sent))
    if len(met) != len(sent):
        fail(f"sent {len(sent)}, met {len(met)}", words)
    if not sent or None in words:
        fail("nothing was tried:", words)
    wrong = sorted(age for name, (_, at, age) in zip(sent, met) if at != name)
    late = sum(read != name for name, read in zip(sent, known()[had:]))
    print(f"      {ROUNDS} answers while the question changes: {words}; met another one: {len(wrong)}, the oldest {wrong[-1] if wrong else 0} ms old; "
          f"sent although tmux had read another one: {late}")
    if late:
        fail("the lock has a hole")
    print("PASS  a digit goes only while its question is the last one that tmux has read")
    view.end()
finally:
    tmux("kill-session", "-t", "=w")
