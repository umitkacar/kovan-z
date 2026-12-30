#!/usr/bin/env python3
"""One text into one agent, or not one byte: `kovan say`. Run from the project root. usage: say.py [WORD...]

The agent is the stand-in of tests/person_agent.py, which draws as Claude Code does. It writes down each word that it has taken. In the first rows
KOVAN only looks (`--look`), and that has to be nothing at all. In the others it sends: the text once and whole, or nothing, or, where it says itself
that it does not know, at the most what it says. KOVAN_BIN names the program.
"""
import importlib.util
import json
import pathlib
import shlex
import signal
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

spec = importlib.util.spec_from_file_location("person_agent", pathlib.Path(__file__).with_name("person_agent.py"))
frame = importlib.util.module_from_spec(spec)
spec.loader.exec_module(frame)
person = frame.person
CLAUDE = [str(person.root / "bin" / "claude"), "."]
SENTENCE = "please keep the old folder"
ROWS = []
SENDS = []

# The stand-in folds a long line in its box as the true one does. And it has bad habits for the rows that ask for them: a file `habit` beside it names one.
AGENT = frame.AGENT
for old, new in (
        ('typed = ("\\u276f " + box(text)).split("\\n")',
         'typed = [("  " if n else "\\u276f ") + r for n, r in enumerate(fold(box(text), size.columns - 4))]'),
        ("def draw():\n", """def fold(words, width):
    rows = []
    for line in words.split("\\n"):
        rows.append("")
        for word in line.split(" "):
            if rows[-1] and len(rows[-1]) + 1 + len(word) > width:
                rows.append("")
            rows[-1] += (" " if rows[-1] else "") + word
    return rows

habit = (here / "habit").read_text() if (here / "habit").exists() else ""

def draw():
"""),
        ("                text += pasted\n", """                text += "" if habit == "swallows" else pasted
                if habit == "asks":
                    asks.append(["Delete all of it", ["Yes", "No"], "choice"])
                elif habit == "works":
                    working = True
                elif habit.startswith("asks in "):
                    due = time.monotonic() + float(habit[8:]) / 1000
                elif habit == "adds":
                    text += " and more"
"""),
        ("    global raw, text, words\n", "    global raw, text, words, working, due\n"),
        ("told = here / \"told\"\nwhile True:\n    if select.select([0], [], [], 0.025)[0]:\n",
         """told, due = here / "told", float("inf")
while True:
    if time.monotonic() >= due:
        due = float("inf")
        asks.append(["Delete all of it", ["Yes", "No"], "choice"])
        draw()
    if select.select([0], [], [], max(0, min(0.025, due - time.monotonic())))[0]:
"""),
        ('    elif k == "\\r":\n        if text:\n', '    elif k == "\\r" and habit == "deaf":\n        note("ENTER")\n    elif k == "\\r":\n        if text:\n')):
    assert AGENT.count(old) == 1, (AGENT.count(old), old)
    AGENT = AGENT.replace(old, new)
(person.root / "agent.py").write_text(AGENT, encoding="utf-8")


def row(want, *program, size=(90, 24)):
    def named(function):
        ROWS.append((function, want, list(program) or CLAUDE, size))
        return function
    return named


def send(want, took, *program, size=(90, 24), habit=""):
    """`took`: what the agent has to have taken. None: the sentence itself, sent once."""
    def named(function):
        SENDS.append((function, want, took, list(program) or CLAUDE, size, habit))
        return function
    return named


class Pane:
    """An agent on a server of its own. Nobody looks at it."""

    def __init__(self, place, program, size):
        self.place = place
        place.mkdir(mode=0o700)
        self.env = {"PATH": f"{person.root}/bin:/usr/bin:/bin", "TERM": "xterm-256color", "LANG": "C.UTF-8", "HOME": str(place), "TMPDIR": str(place),
                    "SHELL": person.BASH, "XDG_RUNTIME_DIR": str(place), "XDG_STATE_HOME": str(place / "state"), "PS1": "$ ", "HISTFILE": ""}
        self.tmux("new-session", "-d", "-s", "one", "-x", str(size[0]), "-y", str(size[1]), "-c", str(place), *program)
        self.told = 0

    def tmux(self, *words):
        run = subprocess.run([person.TMUX, "-S", str(self.place / "s"), "-f", "/dev/null", *words], env=self.env, capture_output=True, text=True, timeout=20)
        if run.returncode:
            raise RuntimeError(f"tmux {words[0]}: {run.stderr.strip()}")
        return run.stdout.rstrip("\n")

    def until(self, words):
        for _ in range(200):
            if words in self.tmux("capture-pane", "-p", "-t", "one"):
                return
            time.sleep(0.03)
        raise RuntimeError(f"never seen: {words!r}\n" + self.tmux("capture-pane", "-p", "-t", "one"))

    def tell(self, what, value=None):
        with open(self.place / "told", "a", encoding="utf-8") as file:
            file.write(json.dumps([what, value]) + "\n")

    def who(self):
        """The pin of the pane and the process in it, as a window has them from the snapshot."""
        run = subprocess.run([person.KOVAN, "-S", str(self.place / "s"), "snapshot", "--json"], env=self.env, capture_output=True, text=True, timeout=20)
        if run.returncode:
            raise RuntimeError(f"snapshot: {run.stderr.strip()}")
        pane = json.loads(run.stdout)["panes"][0]
        pin = ".".join(str(pane["pin"][k]) for k in ("server", "started", "session", "window", "pane", "pid"))
        return pin, f"{pane['process']['pid']}.{pane['process']['started']}"

    def look(self, who, text=SENTENCE, announced=None):
        data = text.encode()
        run = subprocess.run([person.KOVAN, "-S", str(self.place / "s"), "say", who[0], "--agent", who[1], "--input", str(announced or len(data)), "--look"],
                             input=data, env=self.env, capture_output=True, timeout=20)
        if run.returncode:
            return "refused"
        said = json.loads(run.stdout)
        return said.get("why") or said["said"]

    def begin(self, who, text):
        """Begins to send. The line `go` is still owed."""
        data = text.encode()
        run = subprocess.Popen([person.KOVAN, "-S", str(self.place / "s"), "say", who[0], "--agent", who[1], "--input", str(len(data))],
                               env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        run.stdin.write(data)
        run.stdin.flush()
        return run

    @staticmethod
    def said(run):
        line = run.stdout.readline()
        if not line:
            return {"said": "nothing", "why": run.stderr.read().decode().strip()[:200]}
        said = json.loads(line)
        if "go" in said:
            run.word = said.pop("go").encode()
        return said

    def end(self):
        subprocess.run([person.TMUX, "-S", str(self.place / "s"), "kill-server"], env=self.env, capture_output=True, timeout=20)


@row("ready")
def at_rest(p):
    pass


@row("text")
def with_half_a_line_in_its_box(p):
    p.tmux("send-keys", "-t", "one", "-l", "half a line")
    p.until("half a line")


@row("ready")
def with_an_empty_box_again(p):
    p.tmux("send-keys", "-t", "one", "-l", "x")
    p.until("❯ x")
    p.tmux("send-keys", "-t", "one", "BSpace")
    time.sleep(0.3)


@row("asks")
def with_a_question(p):
    p.tell("ask", ["Colour of the door", ["Red", "Blue"]])
    p.until("enter to select")


@row("works")
def at_work(p):
    p.tell("work")
    p.until("esc to interrupt")


@row("works")
def that_begins_to_work_between_the_two_looks(p):
    p.later = lambda: (time.sleep(0.7), p.tell("work"))


@row("asks")
def that_asks_between_the_two_looks(p):
    p.later = lambda: (time.sleep(0.7), p.tell("ask", ["Colour of the door", ["Red", "Blue"]]))


@row("scrolled")
def while_somebody_looks_back(p):
    p.tmux("copy-mode", "-t", "one")


@row("closed")
def whose_terminal_takes_no_keys(p):
    p.tmux("select-pane", "-d", "-t", "one")


@row("closed")
def whose_keys_go_to_others_as_well(p):
    p.tmux("set-option", "-w", "-t", "one", "synchronize-panes", "on")


@row("no_room", size=(90, 7))
def in_a_low_pane_with_a_long_text(p):
    p.text = "word " * 60


@row("gone")
def that_is_another_one_by_now(p):
    p.change = lambda who: (who[0], who[1] + "1")


@row("gone", person.BASH, "--norc", "--noprofile", "-i")
def that_has_left_a_shell_behind(p):
    p.tmux("send-keys", "-t", "one", "claude .", "Enter")
    p.until("? for shortcuts")
    p.before = p.who()
    p.tmux("send-keys", "-t", "one", "C-d")
    time.sleep(0.6)


# `script` of Linux takes the program as one word behind -c and then the file, that of macOS the file and then the program.
BEHIND = [sys.executable, "-I", str(person.root / "agent.py"), "."]
DOOR = ["-qec", shlex.join(BEHIND), "/dev/null"] if sys.platform.startswith("linux") else ["-q", "/dev/null", *BEHIND]


@row("gone", "/usr/bin/script", *DOOR)
def behind_a_door_that_bears_its_label(p):
    """As behind ssh: the process in the pane is the door's, and nobody here can say whether the agent behind it is still the same one."""
    p.tmux("set-option", "-p", "-t", "one", "@kovan-agent", "claude")
    p.until("? for shortcuts")


@row("lines")
def with_two_lines(p):
    p.text = "one\ntwo"


@row("command")
def with_a_command(p):
    p.text = "/quit"


@row("backslash")
def with_a_backslash_at_the_end(p):
    p.text = "the folder is C:" + chr(92)


@row("refused")
def with_half_a_text(p):
    p.announced = len(SENTENCE) + 5


def go(run, late=0):
    run.stdin.write(b"go %s %d\n" % (run.word, late))
    run.stdin.flush()


@send({"said": "sent"}, None)
def gets_a_sentence(p, run):
    go(run)


@send({"said": "sent"}, None, sys.executable, "-I", str(person.root / "agent.py"), ".")
def gets_it_under_a_label_while_its_program_has_another_name(p, run):
    go(run)


# KOVAN labels an agent that it begins, and so does a person. Its program can be called `node` or `python3`.
gets_it_under_a_label_while_its_program_has_another_name.label = "claude"


@send({"said": "sent"}, None)
def gets_it_over_a_slow_line(p, run):
    time.sleep(1.4)
    go(run, 700)


@send({"said": "sent"}, None, size=(100, 40))
def gets_a_long_text_in_many_letters(p, run):
    go(run)


gets_a_long_text_in_many_letters.text = " ".join(["bugün akşama kadar dükkânın bütün testlerini bitirin 🐝"] * 14)


@send({"said": "not_sent", "why": "late"}, "")
def is_left_when_nobody_says_go(p, run):
    time.sleep(3.6)


@send({"said": "not_sent", "why": "late"}, "")
def is_left_when_go_comes_too_late(p, run):
    time.sleep(1.8)
    go(run)


@send({"said": "not_sent", "why": "late"}, "")
def is_left_when_go_is_of_another_ready(p, run):
    run.word = b"0" * 16
    go(run)


@send({"said": "not_sent", "why": "late"}, "")
def is_left_when_the_caller_has_gone(p, run):
    run.stdin.close()


@send({"said": "not_sent", "why": "asks"}, "")
def asks_behind_ready(p, run):
    p.tell("ask", ["Delete all of it", ["Yes", "No"]])
    p.until("enter to select")
    go(run)


@send({"said": "not_sent", "why": "text"}, "")
def is_written_to_by_a_hand_behind_ready(p, run):
    p.tmux("send-keys", "-t", "one", "-l", "half a line")
    p.until("half a line")
    go(run)


@send({"said": "not_sent", "why": "works"}, "")
def begins_to_work_behind_ready(p, run):
    p.tell("work")
    p.until("esc to interrupt")
    go(run)


@send({"said": "not_sent", "why": "gone"}, "", person.BASH, "--norc", "--noprofile", "-i")
def leaves_a_shell_behind_ready(p, run):
    p.tmux("send-keys", "-t", "one", "C-d")
    time.sleep(0.4)
    go(run)


@send({"said": "unknown", "typed": "text"}, "", habit="asks")
def asks_at_the_very_paste(p, run):
    go(run)


@send({"said": "unknown", "typed": "text"}, "", habit="asks in 4")
def asks_a_moment_behind_the_paste(p, run):
    go(run)


@send({"said": "unknown", "typed": "text"}, "", habit="asks in 60")
def asks_when_the_text_has_stood_there_for_a_while(p, run):
    go(run)


@send({"said": "unknown", "typed": "text"}, "", habit="works")
def begins_to_work_at_the_very_paste(p, run):
    go(run)


@send({"said": "unknown", "typed": "text"}, "", habit="swallows")
def swallows_the_paste(p, run):
    go(run)


@send({"said": "unknown", "typed": "text"}, "", habit="adds")
def has_more_in_its_box_than_was_sent(p, run):
    go(run)


@send({"said": "unknown", "typed": "all"}, "ENTER\n", habit="deaf")
def does_not_hear_the_enter(p, run):
    go(run)


@send(({"said": "not_sent", "why": "late"}, {"said": "unknown", "typed": "text"}), "")
def is_left_when_the_sender_was_stopped_behind_go(p, run):
    """As a computer that falls asleep there: the pane stands as it stood when it wakes."""
    go(run)
    time.sleep(0.03)
    run.send_signal(signal.SIGSTOP)
    time.sleep(6)
    run.send_signal(signal.SIGCONT)


@send({"said": "sent"}, None)
def gets_two_at_once_and_takes_one(p, run):
    other = p.begin(p.asked, "another sentence at the same time")
    said = p.said(other)
    assert said == {"said": "not_sent", "why": "other_send"}, said
    other.communicate(timeout=10)
    go(run)


@send({"said": "sent"}, None)
def is_free_again_behind_a_sending(p, run):
    first = SENTENCE
    go(run)
    said = p.said(run)
    assert said == {"said": "sent"}, said
    held = p.tmux("show-options", "-pqv", "-t", "one", "@kovan-saying")
    assert held == "", held
    p.second = p.begin(p.asked, "and a second one")
    said = p.said(p.second)
    assert said == {"said": "ready"}, said
    go(p.second)


is_free_again_behind_a_sending.took = [SENTENCE, "and a second one"]


def sending(entry):
    function, want, took, program, size, habit = entry
    p = Pane(person.root / ("s-" + function.__name__[:24]), program, size)
    run = None
    try:
        if habit:
            (p.place / "habit").write_text(habit)
            p.tmux("respawn-pane", "-k", "-t", "one", *program)
        if label := getattr(function, "label", ""):
            p.tmux("set-option", "-p", "-t", "one", "@kovan-agent", label)
        elif program != CLAUDE:
            p.tmux("send-keys", "-t", "one", "claude .", "Enter")
        p.until("? for shortcuts")
        time.sleep(0.3)
        text = getattr(function, "text", SENTENCE)
        p.asked, p.second = p.who(), None
        run = p.begin(p.asked, text)
        said, wrong = p.said(run), []
        if said != {"said": "ready"}:
            return function.__name__.replace("_", " "), [f"before anything: {said!r}\n" + p.tmux("capture-pane", "-p", "-t", "one")]
        function(p, run)
        last = p.said(p.second or run)
        want = last if isinstance(want, tuple) and last in want else want
        if last != want:
            wrong.append(f"{last!r}, not {want!r}")
        time.sleep(0.4)
        file = p.place / "took"
        got = "".join(line for line in file.read_text(encoding="utf-8").splitlines(True) if line != "LEFT\n") if file.exists() else ""
        whole = frame.sent(*getattr(function, "took", [text])) if took is None else took
        if got != whole:
            wrong.append(f"it took {got!r}, not {whole!r}")
        left = p.tmux("capture-pane", "-p", "-t", "one")
        if want["said"] == "not_sent" and text in left:
            wrong.append("it says that nothing was typed, and there it stands")
        held = p.tmux("show-options", "-pqv", "-t", "one", "@kovan-saying")
        if held:
            wrong.append(f"the pane is still held: {held!r}")
        return function.__name__.replace("_", " "), [w + "\n" + left for w in wrong[:1]] + wrong[1:]
    except AssertionError as why:
        return function.__name__.replace("_", " "), [f"in the middle: {why}"]
    finally:
        for one in (run, p.__dict__.get("second")):
            if one and one.poll() is None:
                one.kill()
                one.wait()
        p.end()


def play(entry):
    function, want, program, size = entry
    name = function.__name__.replace("_", " ")
    p = Pane(person.root / function.__name__[:20], program, size)
    try:
        if program == CLAUDE:
            p.until("? for shortcuts" if size[1] > 10 else "❯")
        time.sleep(0.3)
        p.text, p.announced, p.before, p.change, p.later = SENTENCE, None, None, lambda who: who, None
        function(p)
        who = p.change(p.before or p.who())
        with ThreadPoolExecutor(1) as beside:
            later = p.later and beside.submit(p.later)
            got = p.look(who, p.text, p.announced)
            if later:
                later.result()
        time.sleep(0.2)
        took = p.place / "took"
        took = "".join(line for line in took.read_text(encoding="utf-8").splitlines(True) if line != "LEFT\n") if took.exists() else ""
        left = p.tmux("capture-pane", "-p", "-t", "one")
        said = [] if got == want else [f"{got!r}, not {want!r}\n{left}"]
        if took or SENTENCE in left:
            said.append(f"something was typed: {took!r}\n{left}")
        return name, said
    finally:
        p.end()


def main():
    words = sys.argv[1:]
    looks = [r for r in ROWS if not words or any(word in r[0].__name__ for word in words)]
    sends = [r for r in SENDS if not words or any(word in r[0].__name__ for word in words)]
    with ThreadPoolExecutor(4) as pool:
        results = list(pool.map(play, looks)) + list(pool.map(sending, sends))
    red = [(name, said) for name, said in results if said]
    for name, said in red:
        print(f"RED  an agent {name}: " + "\n     ".join(said), file=sys.stderr)
    if red or not results:
        sys.exit(f"say: {len(red)} of {len(results)} rows are red")
    print(f"PASS  say: {len(looks)} agents are looked at and nothing is typed; {len(sends)} are written to, and each has taken what KOVAN says and no more")


if __name__ == "__main__":
    main()
