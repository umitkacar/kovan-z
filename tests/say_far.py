#!/usr/bin/env python3
"""`kovan say` over ssh: one text into one agent on another computer, or not one byte. Run from the project root. usage: say_far.py [WORD...]

The other computer is this one, behind the real ssh, an sshd of this test and a line that can be slow, stand still, or break. The line is a
program between the two and no child of ssh: what ssh has handed over arrives, also when ssh is gone. KOVAN over there is installed as a person
installs it, with a grant (machine-operator.toml) that lets this computer type into one session, or does not.

What has to hold in every row, whatever is heard: `not_sent`, or a caller who has never said `go`, means that nothing was typed. `sent` means once and
whole. When nobody can tell, the agent has taken the whole text once or nothing. Afterwards no sender is left, and the pane is free again.
KOVAN_BIN names the program. Without an sshd it is SKIP. OLDER_KOVAN can name one that does not know the word yet; without it the row about such a
computer asks this program for a word that nobody knows.
"""
import importlib.util
import json
import os
import pathlib
import shutil
import socket
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor

SSHD = "/usr/sbin/sshd"
if not os.path.exists(SSHD):
    print("SKIP  no sshd on this computer")
    sys.exit(0)
spec = importlib.util.spec_from_file_location("say", pathlib.Path(__file__).with_name("say.py"))
near = importlib.util.module_from_spec(spec)
spec.loader.exec_module(near)
person, frame, SENTENCE = near.person, near.frame, near.SENTENCE
root = person.root
FAR = root / "far"
GRANT = FAR / "lib/kovan/machine-operator.toml"
ROWS = []


def row(function):
    ROWS.append(function)
    return function


def fail(why):
    raise AssertionError(why)


# The other computer.
for folder in ("bin", "lib/kovan"):
    (FAR / folder).mkdir(parents=True)
shutil.copy2(person.KOVAN, FAR / "bin/kovan")
shutil.copy2(person.TMUX, FAR / "lib/kovan/tmux")
for name in ("host", "user"):
    subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(root / name)], check=True)
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
(root / "authorized").write_text((root / "user.pub").read_text())
(root / "known").write_text("test " + (root / "host.pub").read_text())
(root / "sshd_config").write_text(f"""ListenAddress 127.0.0.1
Port {port}
HostKey {root}/host
AuthorizedKeysFile {root}/authorized
PidFile none
UsePAM no
StrictModes no
PasswordAuthentication no
KbdInteractiveAuthentication no
MaxStartups 100
""")
user = subprocess.run(["id", "-un"], capture_output=True, text=True, check=True).stdout.strip()


class Line:
    """The way between the two computers: `delay` seconds one way. While it is held nothing passes, and all of it comes behind it."""

    def __init__(self, delay=0.0):
        self.delay, self.open, self.dead, self.pairs = delay, threading.Event(), False, []
        self.open.set()
        self.door = socket.socket()
        self.door.bind(("127.0.0.1", 0))
        self.door.listen(8)
        self.port = self.door.getsockname()[1]
        threading.Thread(target=self.take, daemon=True).start()

    def take(self):
        while True:
            try:
                here, _ = self.door.accept()
            except OSError:
                return
            there = socket.create_connection(("127.0.0.1", port))
            self.pairs.append((here, there))
            for a, b in ((here, there), (there, here)):
                threading.Thread(target=self.carry, args=(a, b), daemon=True).start()

    def carry(self, a, b):
        try:
            while part := a.recv(65536):
                due = time.monotonic() + self.delay
                time.sleep(max(0, due - time.monotonic()))
                self.open.wait()
                if self.dead:
                    return
                b.sendall(part)
            b.shutdown(socket.SHUT_WR)
        except OSError:
            pass

    def hold(self):
        self.open.clear()

    def release(self):
        self.open.set()

    def cut(self):
        """It breaks: whatever lies on it is lost, and both ends hear so."""
        self.dead = True
        self.open.set()
        for pair in self.pairs:
            for one in pair:
                try:
                    one.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass
                one.close()

    def close(self):
        self.cut()
        self.door.close()


class Sender:
    """A window on this computer."""

    def __init__(self, pane, text=SENTENCE, delay=0.0, grant=True, announced=None, kovan=FAR / "bin/kovan"):
        self.pane, self.text, self.line, self.gone = pane, text, Line(delay), False
        pin, agent = pane.who()
        words = [str(kovan), "-S", str(pane.place / "s"), "say", pin, "--agent", agent, "--input", str(announced or len(text.encode()))]
        words += ["--operator"] if grant else []
        there = " ".join(["env", f"HOME={pane.place}", f"XDG_RUNTIME_DIR={pane.place}", f"XDG_STATE_HOME={pane.place}/state", "LANG=C.UTF-8", "KOVAN_LANGUAGE=en", *words])
        options = {"Port": self.line.port, "User": user, "HostKeyAlias": "test", "IdentitiesOnly": "yes", "IdentityAgent": "none", "IdentityFile": root / "user",
                   "UserKnownHostsFile": root / "known", "GlobalKnownHostsFile": "none", "ControlMaster": "no", "ControlPath": "none", "BatchMode": "yes"}
        call = ["ssh", "-F", "none", "-T", *(w for k, v in options.items() for w in ("-o", f"{k}={v}")), "--", "127.0.0.1", there]
        self.run = subprocess.Popen(call, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.went = False

    def write(self, data):
        try:
            self.run.stdin.write(data)
            self.run.stdin.flush()
        except (BrokenPipeError, OSError):
            pass

    def give(self):
        self.write(self.text.encode())
        return self

    def hear(self, limit=25):
        """The next word, or None when the line ends without one."""
        got = []
        reader = threading.Thread(target=lambda: got.append(self.run.stdout.readline()), daemon=True)
        reader.start()
        reader.join(limit)
        if not got:
            fail(f"nothing was heard for {limit} seconds")
        return json.loads(got[0]) if got[0].endswith(b"\n") else None

    def ready(self):
        said = self.hear()
        if not said or said.get("said") != "ready":
            fail(f"before anything: {said!r} {self.run.stderr.read()[-300:] if said is None else ''}\n{self.pane.screen()}")
        self.word = said.get("go")
        return self

    def go(self, ms=None):
        ms = int(self.line.delay * 2000) if ms is None else ms
        self.went = True
        self.write(f"go {self.word} {ms}\n".encode() if self.word else f"go {ms}\n".encode())
        return self

    def end(self):
        self.line.close()
        if self.run.poll() is None:
            self.run.kill()
        self.run.communicate()


class Pane(near.Pane):
    def __init__(self, name, habit=""):
        super().__init__(root / f"f-{name}"[:28], near.CLAUDE, (90, 24))
        if habit:
            (self.place / "habit").write_text(habit)
            self.tmux("respawn-pane", "-k", "-t", "one", *near.CLAUDE)
        self.until("? for shortcuts")
        time.sleep(0.3)

    def screen(self):
        return self.tmux("capture-pane", "-p", "-t", "one")

    def took(self):
        file = self.place / "took"
        lines = file.read_text(encoding="utf-8").splitlines(True) if file.exists() else []
        return "".join(line for line in lines if line != "LEFT\n")

    def senders(self):
        rows = subprocess.run(["ps", "-axo", "pid=,args="], capture_output=True, text=True).stdout.splitlines()
        return [r for r in rows if f"{FAR}/bin/kovan -S {self.place}/s say" in r and "env HOME" not in r]

    def settle(self, seconds=9):
        """No sender is left over there, and the pane is free for the next one."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if not self.senders() and not self.tmux("show-options", "-pqv", "-t", "one", "@kovan-saying"):
                time.sleep(0.2)
                return
            time.sleep(0.05)
        fail(f"left behind: {self.senders()}, held: {self.tmux('show-options', '-pqv', '-t', 'one', '@kovan-saying')!r}")

    def judge(self, said, went, text=SENTENCE):
        """What was heard against what the agent has taken and what stands in its box."""
        took, whole = self.took(), frame.sent(text)
        stands = text[:12] in self.screen() and not took
        word = (said or {}).get("said")
        if (word == "not_sent" or not went) and (took or stands):
            fail(f"heard {said!r}, go {went}, and something was typed: took {took!r}\n{self.screen()}")
        if word == "sent" and took != whole:
            fail(f"it says sent, and the agent took {took!r}")
        if word == "unknown" and said.get("typed") == "text" and took:
            fail(f"it says that no Enter went, and the agent took {took!r}")
        if took not in ("", whole):
            fail(f"heard {said!r}, and the agent took {took!r}")
        return "taken" if took else "stands in the box" if stands else "nothing"


def grant(keyboard="true", sessions='"one"', at=None):
    """The grant of the other computer for this pane. One file for all: a row that changes it has the computer for itself."""
    new = GRANT.with_suffix(".new")
    new.write_text(f'socket = "{at}"\nkeyboard = {keyboard}\nsessions = [{sessions}]\n')
    new.chmod(0o600)
    new.rename(GRANT)


def simple(name, want, habit="", **how):
    """One sender, all the way. `want`: the last word, or several of them."""
    act = how.pop("act", lambda p, s: s.go())
    p, s = Pane(name, habit), None
    try:
        grant(at=p.place / "s")
        s = Sender(p, **how).give().ready()
        act(p, s)
        said = s.hear()
        p.settle()
        left = p.judge(said, s.went, s.text)
        if said not in want:
            fail(f"heard {said!r}, not one of {want!r}; {left}")
        return left
    finally:
        if s:
            s.end()
        p.end()


SENT, LATE = {"said": "sent"}, {"said": "not_sent", "why": "late"}


@row
def a_sentence_arrives():
    simple("plain", [SENT])


@row
def a_sentence_arrives_over_a_slow_line():
    simple("slow", [SENT], delay=0.3)


@row
def eight_hundred_letters_arrive():
    simple("long", [SENT], text=" ".join(["dükkânın bütün testlerini bitirin 🐝"] * 8), delay=0.05)


@row
def a_go_that_stands_still_on_the_line_is_too_late():
    def act(p, s):
        s.line.hold()
        s.go(100)
        time.sleep(1.6)
        s.line.release()
    simple("held-go", [LATE], act=act)


@row
def a_go_that_claims_a_long_journey_is_too_late_all_the_same():
    def act(p, s):
        s.line.hold()
        s.go(600_000)
        time.sleep(3.6)
        s.line.release()
    simple("liar", [LATE], act=act)


@row
def text_and_go_in_one_breath_are_no_go():
    """Whoever says go has to have heard ready. On a line that stood still both can be as old as they like."""
    p, s = Pane("breath"), None
    try:
        grant(at=p.place / "s")
        s = Sender(p)
        s.line.hold()
        s.write(s.text.encode() + b"go 0\n")
        time.sleep(3)
        s.line.release()
        s.ready()
        said = s.hear()
        p.settle()
        p.judge(said, False)
        if said != LATE:
            fail(f"heard {said!r}")
    finally:
        if s:
            s.end()
        p.end()


@row
def a_text_that_comes_in_two_parts_is_whole():
    p, s = Pane("parts"), None
    try:
        grant(at=p.place / "s")
        s = Sender(p)
        data = s.text.encode()
        s.write(data[:9])
        time.sleep(2)
        s.write(data[9:])
        said = s.ready().go().hear()
        p.settle()
        p.judge(said, True)
        if said != SENT:
            fail(f"heard {said!r}")
    finally:
        if s:
            s.end()
        p.end()


@row
def half_a_text_is_none():
    for how in ("cut", "closed"):
        p, s = Pane("half-" + how), None
        try:
            grant(at=p.place / "s")
            s = Sender(p)
            time.sleep(0.8)
            s.write(s.text.encode()[:-4])
            time.sleep(0.4)
            if how == "cut":
                s.line.cut()
            else:
                s.run.stdin.close()
                s.run.stdin = None
            said = s.hear()
            p.settle()
            p.judge(said, False)
            if said:
                fail(f"{how}: heard {said!r}")
        finally:
            if s:
                s.end()
            p.end()


@row
def the_line_breaks_behind_ready():
    p, s = Pane("dies-ready"), None
    try:
        grant(at=p.place / "s")
        s = Sender(p).give().ready()
        s.line.cut()
        p.settle()
        time.sleep(1)
        p.judge(None, False)
    finally:
        if s:
            s.end()
        p.end()


def breaks(n, what):
    """The line breaks, or stands still for good and then breaks, N ms behind go. Nobody hears anything then, and what the agent has is all or nothing."""
    p, s = Pane(f"{what}-{n}"), None
    try:
        at = p.place / "s"
        s = Sender(p, grant=False).give().ready()
        s.go(0)
        time.sleep(n / 1000)
        if what == "hold":
            s.line.hold()
            time.sleep(4)
        s.line.cut()
        p.settle(12)
        return p.judge(None, True)
    finally:
        if s:
            s.end()
        p.end()


@row
def the_line_breaks_at_any_moment_behind_go():
    counts = {}
    with ThreadPoolExecutor(6) as pool:
        for left in pool.map(lambda job: breaks(*job), [(n, "cut") for n in range(0, 1500, 30)] + [(n, "hold") for n in range(0, 600, 60)]):
            counts[left] = counts.get(left, 0) + 1
    print("      " + ", ".join(f"{k}: {v}" for k, v in sorted(counts.items())))
    if not counts.get("taken") or not counts.get("nothing"):
        fail(f"the breaks were not spread over the whole way: {counts}")


@row
def two_windows_on_two_computers():
    """Both begin in the same moment, again and again. One text at the most goes in, whole."""
    p, counts = Pane("two"), {}
    try:
        for n in range(8):
            texts = [f"the first window says {n}", f"and the second one says {n}"]
            before = p.took()
            senders = [Sender(p, text, delay=0.02 * (n % 3), grant=False) for text in texts]
            try:
                with ThreadPoolExecutor(2) as pool:
                    list(pool.map(lambda s: s.give(), senders))

                    def through(s):
                        said = s.hear()
                        if said and said["said"] == "ready":
                            s.word = said.get("go")
                            said = s.go().hear()
                        return said
                    heard = list(pool.map(through, senders))
                p.settle()
                new = p.took()[len(before):]
                went = [text for text, said in zip(texts, heard) if said == SENT]
                if new != "".join(frame.sent(text) for text in went) or len(went) > 1:
                    fail(f"round {n}: heard {heard!r}, and the agent took {new!r}")
                key = " and ".join(sorted((said or {}).get("why") or (said or {}).get("said") or "nothing" for said in heard))
                counts[key] = counts.get(key, 0) + 1
            finally:
                for s in senders:
                    s.end()
        print("      " + ", ".join(f"{k}: {v}" for k, v in sorted(counts.items())))
        if not counts.get("other_send and sent"):
            fail(f"the two never met: {counts}")
    finally:
        p.end()


@row
def without_a_grant_nothing_goes():
    """Each way in which the other computer can say no. It says so by its word, and nothing is typed."""
    for name, change in (
            ("no keyboard", lambda at: grant("false", at=at)),
            ("another session", lambda at: grant(sessions='"two"', at=at)),
            ("another server", lambda at: grant(at=str(at) + "x")),
            ("no session at all", lambda at: grant(sessions="", at=at)),
            ("open to others", lambda at: (grant(at=at), GRANT.chmod(0o644))),
            ("no file", lambda at: GRANT.rename(GRANT.with_suffix(f".{time.monotonic_ns()}")) if GRANT.exists() else None)):
        p, s = Pane("grant-" + name.replace(" ", "")), None
        try:
            change(p.place / "s")
            s = Sender(p).give()
            said = s.hear()
            p.settle()
            p.judge(said, False)
            print(f"      {name}: {said or s.run.stderr.read().decode().strip().splitlines()[-1:]}")
            if said != {"said": "not_sent", "why": "not_allowed"}:
                fail(f"{name}: heard {said!r}")
        finally:
            if s:
                s.end()
            p.end()


@row
def an_older_kovan_over_there_types_nothing():
    """The window is new and the other computer is not. It hears an end without a word, and reads why."""
    old = FAR / "bin/older"
    if real := os.environ.get("OLDER_KOVAN"):
        shutil.copy2(real, old)
    else:
        old.write_text(f"""#!/bin/sh
for word; do
    shift
    [ "$word" != say ] || word=a-word-of-tomorrow
    set -- "$@" "$word"
done
exec '{FAR}/bin/kovan' "$@"
""")
        old.chmod(0o755)
    p, s = Pane("older"), None
    try:
        grant(at=p.place / "s")
        s = Sender(p, kovan=old).give()
        said = s.hear()
        rc = s.run.wait(10)
        why = s.run.stderr.read().decode().strip()
        s.run.stderr.close()
        time.sleep(1)
        p.judge(said, False)
        print(f"      rc {rc}, heard {said}, {why.splitlines()[:1]}")
        if said or not rc or not why:
            fail(f"heard {said!r}, rc {rc}, {why!r}")
    finally:
        if s:
            s.end()
        p.end()


@row
def a_grant_that_is_taken_back_behind_ready():
    p, s = Pane("back-ready"), None
    try:
        grant(at=p.place / "s")
        s = Sender(p).give().ready()
        grant("false", at=p.place / "s")
        said = s.go().hear()
        p.settle()
        p.judge(said, False)
        print(f"      heard: {said or s.run.stderr.read().decode().strip().splitlines()[-1:]}")
        if said != {"said": "not_sent", "why": "not_allowed"}:
            fail(f"heard {said!r}")
    finally:
        if s:
            s.end()
        p.end()


@row
def a_grant_that_is_taken_back_behind_the_paste():
    counts = {}
    for n in range(8):
        p, s = Pane(f"back-paste-{n}"), None
        try:
            grant(at=p.place / "s")
            s = Sender(p).give().ready().go()
            end = time.monotonic() + 5
            while SENTENCE not in p.screen() and time.monotonic() < end:
                pass
            grant("false", at=p.place / "s")
            said = s.hear()
            p.settle()
            left = p.judge(said, True)
            key = f"{said and said['said']}, {left}"
            counts[key] = counts.get(key, 0) + 1
        finally:
            if s:
                s.end()
            p.end()
    print("      " + ", ".join(f"{k}: {v}" for k, v in sorted(counts.items())))


def main():
    server = subprocess.Popen([SSHD, "-D", "-e", "-f", str(root / "sshd_config")], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=open(root / "sshd.log", "w"))
    red = 0
    try:
        for _ in range(100):
            with socket.socket() as s:
                if s.connect_ex(("127.0.0.1", port)) == 0:
                    break
            time.sleep(0.05)
        else:
            sys.exit("say_far: the sshd of this test did not start")
        rows = [r for r in ROWS if not sys.argv[1:] or any(word in r.__name__ for word in sys.argv[1:])]
        for function in rows:
            name, begun = function.__name__.replace("_", " "), time.monotonic()
            try:
                function()
                print(f"ok    {name} ({time.monotonic() - begun:.0f} s)", flush=True)
            except (AssertionError, RuntimeError, subprocess.SubprocessError) as why:
                red += 1
                print(f"RED   {name}: {why}", flush=True)
    finally:
        server.terminate()
        server.wait()
    if red or not rows:
        sys.exit(f"say_far: {red} of {len(rows)} rows are red")
    print(f"PASS  say over ssh: {len(rows)} rows")


if __name__ == "__main__":
    main()
