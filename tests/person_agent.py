#!/usr/bin/env python3
"""What a person does at an agent, played through KOVAN's own view. Run from the project root. usage: person_agent.py [STEP...]

The way of tests/person.py, with an agent in the pane: a stand-in that draws as Claude Code does and is called so. It has a box that takes words, it
works and draws without a pause, and it asks questions that are answered by a digit, by arrows and Enter, or in words that stand in the place of a choice.
It writes down what it has taken: that has to be what the person meant. A program that knows --fresh-input plays each step twice.

Each question here is answered behind a look at it. A key from before a question, which has to be refused, is tried in tests/fresh_busy.py.
"""
import importlib.util
import json
import pathlib
import shutil
import subprocess
import sys
import time

spec = importlib.util.spec_from_file_location("person", pathlib.Path(__file__).with_name("person.py"))
person = importlib.util.module_from_spec(spec)
spec.loader.exec_module(person)
person.STEPS.clear()
step, ENTER, ESCAPE, UP = person.step, person.ENTER, person.ESCAPE, person.UP
DOWN = b"\x1b[B"

AGENT = r'''
import json, os, pathlib, select, sys, time, tty, termios
here = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ".")
if os.path.exists("/proc/self/comm"):
    # tmux reads the first word of the command line, and KOVAN the name of the process: both are "claude" with a true one.
    pathlib.Path("/proc/self/comm").write_text("claude")
old = termios.tcgetattr(0)
tty.setraw(0)
os.write(1, b"\x1b[?2004h\x1b[2J")
LINE = "\u2500" * 60
said, text, asks, marked, words, amend, working, at, turn = ["\u276f Please do this", "", "\u25cf It is done."], "", [], 0, "", False, False, 0, 0
raw, size, ticked = b"", None, []

def note(line):
    with open(here / "took", "a", encoding="utf-8") as f:
        f.write(line + "\n")

def box(words):
    rows = words.count("\n")
    return f"[Pasted text #1 +{rows} lines]" if rows > 3 else words

def draw():
    global size
    size = os.get_terminal_size()
    rows = [r[:size.columns - 1] for line in said for r in line.split("\n")]
    if asks:
        title, choices, kind = asks[0]
        labels = list(choices)
        if kind == "command":
            # Tab takes words behind the first choice. The placeholder goes at the first of them.
            below = [LINE, " Bash command", " " + title, "\u254c" * 60, " npm run clean -- --all", "\u254c" * 60, "", " Do you want to proceed?"]
            labels[0] += ", " + (words or "and tell Claude what to do next") if amend else ""
            foot = " esc to cancel" if amend else " tab to amend \u00b7 esc to cancel"
        elif kind == "plan":
            below = ["\u2594" * 60, " Ready to code?", " " + "\u254c" * 58, "  Tidy the parser", "", "  1. Move the table into its own file", "  2. Remove the old switch",
                     " " + "\u254c" * 58, "", " " + "\u2500" * 58, "  " + title]
            labels.append(words or "Tell Claude what to change")
            foot = "  ctrl+g to edit in VS Code \u00b7 esc to cancel"
        elif kind == "several":
            # A box before each choice. The first word at the last one brings its tick by itself.
            below = [LINE, "  Ask \u00b7 " + title.split()[0], "", "  " + title]
            labels = [f"[{chr(0x2714) if c in ticked else ' '}] {c}" for c in choices] + [f"[{chr(0x2714) if words else ' '}] {words or 'Type something else'}"]
            foot = "  space to toggle \u00b7 esc to cancel"
        else:
            below = [LINE, "  Ask \u00b7 " + title.split()[0], "", "  " + title]
            labels.append(words or "Type something else")
            foot = "  enter to select \u00b7 esc to cancel"
        for n, label in enumerate(labels):
            below.append(f"  {'\u276f' if n == marked else ' '} {n + 1}. {label}")
        if kind == "plan":
            below.append("       shift+tab to approve with this feedback")     # a row of the program, below the words
        elif kind == "several":
            below.append(f"  {chr(0x276f) if marked == len(labels) else ' '}    Submit")
        below += ["", foot]
        where = None
    else:
        typed = ("\u276f " + box(text)).split("\n")
        below = (["\u2733 Baking\u2026 (%ds \u00b7 esc to interrupt)" % (turn // 40), ""] if working else []) + [LINE, *typed, LINE, "  ? for shortcuts"]
        where = len(below) - 2, len(typed[-1])
    rows = rows[-max(0, size.lines - len(below) - 1):] + [""] + below
    out = "\x1b[?2026h\x1b[?25l\x1b[H" + "\r\n".join(r + "\x1b[K" for r in rows[-size.lines:]) + "\x1b[J"
    if where:
        out += f"\x1b[{len(rows) - len(below) + where[0]};{where[1] + 1}H\x1b[?25h"
    os.write(1, (out + "\x1b[?2026l").encode())

def answered(choice):
    global marked, words, amend
    note(f"ANSWER {asks.pop(0)[0]}: {choice}")
    marked, words, amend = 0, "", False
    ticked.clear()

def writes():
    """Whether the marked choice is one that takes words."""
    return amend and marked == 0 or asks[0][2] != "command" and marked == len(asks[0][1])

def key(k):
    global text, marked, words, working, amend
    if asks:
        choices, kind = asks[0][1:]
        if k == "\x1b":
            answered("esc")
        elif k in ("\x1b[A", "\x1b[B"):
            marked = max(0, min(len(choices) - (kind == "command") + (kind == "several"), marked + (1 if k[-1] == "B" else -1)))
        elif kind == "several" and not writes():
            at = int(k) - 1 if k.isdigit() else marked
            if k == "\r" and marked > len(choices):
                answered(", ".join(ticked + [words] * bool(words)))
            elif (k == " " or k.isdigit()) and 0 <= at < len(choices):
                ticked.remove(choices[at]) if choices[at] in ticked else ticked.append(choices[at])
        elif k == "\r":
            answered((choices[0] + ", " if amend else "") + words if writes() else choices[marked])
        elif k == "\t" and kind == "command" and marked == 0:
            amend = True
        elif writes() and k == "\x7f":
            words = words[:-1]
        elif writes() and k.isprintable():
            words += k
        elif k.isdigit() and 0 < int(k) <= len(choices):
            answered(choices[int(k) - 1])
        elif k.isdigit() and int(k) == len(choices) + 1 and kind != "command":
            marked = len(choices)
    elif k in ("\x1b", "\x03"):
        if working:
            working = False
            note("STOPPED")
        text = ""
    elif k == "\x04":
        note("LEFT")
        os.write(1, b"\x1b[?2004l\x1b[?25h\x1b[H\x1b[2J")
        termios.tcsetattr(0, termios.TCSADRAIN, old)
        sys.exit(0)
    elif k == "\r":
        if text:
            note("SENT " + json.dumps(text, ensure_ascii=False))
            said.append("\u276f " + box(text))
        text = ""
    elif k == "\x1b\r":
        text += "\n"
    elif k == "\x7f":
        text = text[:-1]
    elif k.isprintable():
        text += k

def keys():
    """What has come, key by key. A paste goes into the box as it is."""
    global raw, text, words
    while raw:
        if raw.startswith(b"\x1b[200~"):
            end = raw.find(b"\x1b[201~")
            if end < 0:
                return
            pasted = raw[6:end].decode().replace("\r", "\n")
            raw = raw[end + 6:]
            if asks:
                words += pasted if writes() else ""
            else:
                text += pasted
        elif raw.startswith(b"\x1b"):
            if len(raw) == 1 and not select.select([0], [], [], 0.03)[0]:
                key("\x1b")
                raw = raw[1:]
            elif len(raw) == 1:
                raw += os.read(0, 65536)
            elif raw[1:2] == b"\r":
                key("\x1b\r")
                raw = raw[2:]
            elif raw[1:2] == b"[":
                end = next((i for i in range(2, len(raw)) if 64 <= raw[i] < 127), None)
                if end is None:
                    return
                key(raw[:end + 1].decode())
                raw = raw[end + 1:]
            else:
                key("\x1b")
                raw = raw[1:]
        else:
            long = 1 if raw[0] < 128 else 2 if raw[0] < 224 else 3 if raw[0] < 240 else 4
            if len(raw) < long:
                return
            key(raw[:long].decode())
            raw = raw[long:]

draw()
told = here / "told"
while True:
    if select.select([0], [], [], 0.025)[0]:
        got = os.read(0, 65536)
        if not got:
            break
        raw += got
        keys()
        draw()
    orders = told.read_text(encoding="utf-8").splitlines() if told.exists() else []
    for order in orders[at:]:
        what, value = json.loads(order)
        if what == "ask":
            asks.append([*value, "choice"][:3])
        elif what == "say":
            said.append(value)
        else:
            working = True
        draw()
    at = len(orders)
    if working:
        turn += 1
        if turn % 4 == 0:
            said.append(f"  a line of the answer, the {turn}th, that goes on and on")
        draw()
    elif os.get_terminal_size() != size:
        draw()
'''
(person.root / "agent.py").write_text(AGENT, encoding="utf-8")
(person.root / "bin").mkdir()
# The name in front of the pane is that of the agent, as it is with a true one.
if sys.platform == "darwin":
    # Python begins itself anew there, as `Python`, and a name that was given to it is lost. A bash by the name stays in front and has it as a child.
    front = person.root / "front" / "claude"
    front.parent.mkdir()
    shutil.copy("/bin/bash", front)
    subprocess.run(["codesign", "-s", "-", "-f", str(front)], capture_output=True, check=True)   # a copy that is not signed anew is ended
    begin = f"""exec '{front}' -c "'{sys.executable}' -I '{person.root}/agent.py' \\"\\$@\\"; exit \\$?" claude "$@"\n"""
else:
    begin = f"""exec -a claude '{sys.executable}' -I '{person.root}/agent.py' "$@"\n"""
(person.root / "bin" / "claude").write_text(f"#!{person.BASH}\n{begin}")
(person.root / "bin" / "claude").chmod(0o700)


def tell(v, what, value=None):
    """Something happens at the agent."""
    with open(v.place / "told", "a", encoding="utf-8") as f:
        f.write(json.dumps([what, value]) + "\n")


def sees(v, words):
    """Until a person can have seen it. The view of a pane at rest looks every 400 ms at the longest, and then the picture is on its way."""
    v.until(words)
    time.sleep(0.6 + v.lag)


def sent(*texts):
    return "".join(f"SENT {json.dumps(t, ensure_ascii=False)}\n" for t in texts)


def writes(v, text, pause=0.05):
    v.hand(text, pause)
    v.type(ENTER)
    return v.left("took", sent(text)), sent(text)


@step
def a_sentence(v):
    return writes(v, "please keep the old folder")


@step
def a_sentence_fast(v):
    return writes(v, "please keep the old folder and tell me what is in it", 0.012)


@step
def a_sentence_that_reads_like_a_question(v):
    return writes(v, "Go on? [y/n] is what it asks me")


@step
def a_sentence_that_reads_like_choices(v):
    return writes(v, "Do you want to proceed? do 1. Yes and then 2. No for all")


@step
def a_sentence_by_a_far_computer(v):
    v.lag = 0.1
    return writes(v, "please keep the old folder")


@step
def a_sentence_like_a_question_by_a_far_computer(v):
    v.lag = 0.1
    return writes(v, "Go on? [y/n] is what it asks me", 0.1)


@step
def a_sentence_while_it_works(v):
    tell(v, "work")
    time.sleep(0.5)
    return writes(v, "and look at the tests too, please", 0.06)


@step
def a_sentence_like_a_question_while_it_works(v):
    tell(v, "work")
    time.sleep(0.5)
    return writes(v, "it says [y/n], what now", 0.06)


@step
def a_sentence_while_it_works_far_away(v):
    v.lag = 0.05
    tell(v, "work")
    time.sleep(0.5)
    return writes(v, "and look at the tests too, please", 0.06)


@step
def two_lines_and_a_mended_word(v):
    v.hand("the first linx", 0.03)
    v.type(b"\x7f")
    v.hand("e", 0.03)
    v.type(b"\x1b\r")
    v.hand("the second", 0.03)
    v.type(ENTER)
    want = sent("the first line\nthe second")
    return v.left("took", want), want


@step
def backspace_held(v):
    v.hand("this is all wrong, away with it", 0.02)
    for _ in range(31):
        v.type(b"\x7f")
        time.sleep(0.03)
    return writes(v, "right")


@step
def a_large_paste(v):
    text = "".join(f"pasted row {n:03d}\n" for n in range(300))
    v.paste(text)
    sees(v, "❯ [Pasted text")
    v.type(ENTER)
    return v.left("took", sent(text)), sent(text)


@step
def a_large_paste_below_an_old_question(v):
    """A question of a program stands in the agent's own answer."""
    tell(v, "say", "\u25cf apt said:\n  Do you want to continue? [Y/n] y\n  1. Yes\n  2. No")
    sees(v, "Do you want to continue?")
    return a_large_paste(v)


@step
def a_paste_while_it_works(v):
    tell(v, "work")
    time.sleep(0.5)
    text = "".join(f"row {n} of a text\n" for n in range(60))
    v.paste(text)
    time.sleep(0.8)
    v.type(ENTER)
    return v.left("took", sent(text)), sent(text)


@step
def words_and_a_paste_in_one_message(v):
    v.hand("look at this: ", 0.03)
    v.paste("one\ntwo")
    time.sleep(0.2)
    v.hand(" and say why", 0.03)
    v.type(ENTER)
    want = sent("look at this: one\ntwo and say why")
    return v.left("took", want), want


STORE = ("Which store should the cache use?", ["SQLite", "Redis"])


@step
def a_question_by_its_digit(v):
    tell(v, "ask", STORE)
    sees(v, "Which store")
    v.type(b"2")
    want = f"ANSWER {STORE[0]}: Redis\n"
    return v.left("took", want), want


@step
def a_question_by_arrow_and_enter(v):
    tell(v, "ask", STORE)
    sees(v, "Which store")
    v.type(DOWN)
    time.sleep(0.15)
    v.type(ENTER)
    want = f"ANSWER {STORE[0]}: Redis\n"
    return v.left("took", want), want


@step
def an_arrow_and_enter_at_once(v):
    tell(v, "ask", STORE)
    sees(v, "Which store")
    v.type(DOWN)
    v.type(ENTER)
    want = f"ANSWER {STORE[0]}: Redis\n"
    return v.left("took", want), want


@step
def a_question_with_no(v):
    tell(v, "ask", STORE)
    sees(v, "Which store")
    v.type(ESCAPE)
    want = f"ANSWER {STORE[0]}: esc\n"
    return v.left("took", want), want


def in_words(v, pause):
    tell(v, "ask", STORE)
    sees(v, "Which store")
    time.sleep(2 * v.lag)
    v.type(b"3")
    time.sleep(0.2 + 2 * v.lag)
    v.hand("a file for each user, please", pause)
    time.sleep(0.2 + 2 * v.lag)
    v.type(ENTER)
    want = f"ANSWER {STORE[0]}: a file for each user, please\n"
    return v.left("took", want), want


@step
def a_question_in_words(v):
    return in_words(v, 0.06)


@step
def a_question_in_words_fast(v):
    return in_words(v, 0.015)


@step
def a_question_in_words_by_a_far_computer(v):
    v.lag = 0.05
    return in_words(v, 0.1)


@step
def a_question_in_words_by_a_farther_computer(v):
    """Each letter is on its way while the one before still changes the choice that it is typed into."""
    v.lag = 0.1
    return in_words(v, 0.1)


def taken_back(v, ask):
    """A letter, taken back again, and other words at once. The place holder of the program stands there for a moment."""
    v.lag = 0.2
    tell(v, "ask", ask)
    sees(v, ask[0])
    time.sleep(2 * v.lag)
    v.type(b"3")
    time.sleep(0.2 + 2 * v.lag)
    v.type(b"a")
    time.sleep(0.4 + 2 * v.lag)
    v.type(b"\x7f")
    time.sleep(0.15)
    v.hand("the old one", 0.1)
    time.sleep(0.2 + 2 * v.lag)
    v.type(ENTER)
    want = f"ANSWER {ask[0]}: the old one\n"
    return v.left("took", want), want


@step
def words_taken_back_by_a_far_computer(v):
    return taken_back(v, STORE)


@step
def words_taken_back_at_a_plan_by_a_far_computer(v):
    return taken_back(v, ("Would you like to proceed?", ["Yes, and use auto mode", "Yes, manually approve edits"], "plan"))


CHECKS = ("Which checks should run before a merge?", ["Format", "Tests", "Links"], "several")


def ticks(v, pause):
    """Two ticks, one of them by its digit, one taken back, words of one's own, and Submit."""
    tell(v, "ask", CHECKS)
    sees(v, CHECKS[0])
    for key in (b" ", DOWN, b" ", UP, b" ", b"3", DOWN, DOWN, DOWN):
        v.type(key)
        time.sleep(pause)
    v.hand("spelling too", pause)
    v.type(DOWN)
    time.sleep(pause + 2 * v.lag)
    v.type(ENTER)
    want = f"ANSWER {CHECKS[0]}: Tests, Links, spelling too\n"
    return v.left("took", want), want


@step
def several_answers(v):
    return ticks(v, 0.15)


@step
def several_answers_by_a_far_computer(v):
    v.lag = 0.2
    return ticks(v, 0.15)


def a_plan(v):
    title = "Would you like to proceed?"
    tell(v, "ask", (title, ["Yes, and use auto mode", "Yes, manually approve edits"], "plan"))
    sees(v, title)
    v.type(DOWN)
    time.sleep(0.2 + 2 * v.lag)
    v.type(DOWN)
    time.sleep(0.2 + 2 * v.lag)
    v.hand("split it in 2, please", 0.08)
    time.sleep(0.2 + 2 * v.lag)
    v.type(ENTER)
    want = f"ANSWER {title}: split it in 2, please\n"
    return v.left("took", want), want


@step
def a_plan_sent_back_with_words(v):
    """Below the words stands a row of the program that belongs to the same choice."""
    return a_plan(v)


@step
def a_plan_sent_back_by_a_far_computer(v):
    v.lag = 0.1
    return a_plan(v)


def a_yes_with_words(v):
    title = "Remove the build output"
    tell(v, "ask", (title, ["Yes", "Yes, and don\u2019t ask again for: npm run *", "No"], "command"))
    sees(v, "Do you want to proceed?")
    v.type(b"\t")
    time.sleep(0.2 + 2 * v.lag)
    v.hand("use port 1 for it", 0.08)
    time.sleep(0.2 + 2 * v.lag)
    v.type(ENTER)
    want = f"ANSWER {title}: Yes, use port 1 for it\n"
    return v.left("took", want), want


@step
def a_command_allowed_with_words(v):
    return a_yes_with_words(v)


@step
def a_command_allowed_with_words_by_a_far_computer(v):
    v.lag = 0.1
    return a_yes_with_words(v)


@step
def three_questions_one_behind_another(v):
    want = ""
    for n, title in enumerate(("Which store should it be?", "Where should it lie?", "Shall it begin now?")):
        tell(v, "ask", (title, ["the first way", "the second way"]))
        sees(v, title)
        v.type(b"%d" % (n % 2 + 1))
        want += f"ANSWER {title}: the {('first', 'second')[n % 2]} way\n"
        v.left("took", want)
        time.sleep(0.2)
    return v.left("took", want), want


@step
def a_question_that_comes_while_it_works(v):
    tell(v, "work")
    time.sleep(0.6)
    tell(v, "ask", STORE)
    sees(v, "Which store")
    v.type(b"1")
    want = f"ANSWER {STORE[0]}: SQLite\n"
    return v.left("took", want), want


@step
def it_is_stopped_and_told_something_else(v):
    tell(v, "work")
    time.sleep(0.8)
    v.type(ESCAPE)
    v.left("took", "STOPPED\n")
    time.sleep(0.2)
    v.hand("do the other one first", 0.04)
    v.type(ENTER)
    want = "STOPPED\n" + sent("do the other one first")
    return v.left("took", want), want


@step
def another_size_while_one_writes(v):
    v.hand("this ", 0.03)
    for n, rows in enumerate((26, 30, 22, 18, 24, 20, 24)):
        v.size(rows)
        v.hand(f"part{n} ", 0.03)
    v.type(ENTER)
    want = sent("this " + "".join(f"part{n} " for n in range(7)))
    return v.left("took", want), want


@step
def a_smaller_window_while_one_writes_from_afar(v):
    # The keys that are on their way when the window gets smaller were typed at the larger picture.
    v.lag = 0.1
    v.hand("this ", 0.03)
    sizes = (30, 90), (22, 90), (18, 90), (18, 74), (24, 80), (20, 66)
    for n, (rows, columns) in enumerate(sizes):
        v.size(rows, columns)
        v.hand(f"part{n} ", 0.03)
    v.type(ENTER)
    want = sent("this " + "".join(f"part{n} " for n in range(len(sizes))))
    return v.left("took", want), want


@step
def another_size_at_a_question(v):
    tell(v, "ask", STORE)
    sees(v, "Which store")
    v.size(20)
    time.sleep(0.3)
    v.type(DOWN)
    v.size(26)
    time.sleep(0.3)
    v.type(ENTER)
    want = f"ANSWER {STORE[0]}: Redis\n"
    return v.left("took", want), want


@step
def letters_of_the_world(v):
    words = "çğıöşü İĞ € 東京 😀 tamam"
    for letter in words:
        v.type(letter.encode())
        time.sleep(0.03)
    v.type(ENTER)
    return v.left("took", sent(words)), sent(words)


@step
def a_pause_and_on(v):
    """Half a sentence, some seconds of thought, and the rest."""
    v.hand("please keep", 0.04)
    time.sleep(3.5)
    v.hand(" the old folder", 0.04)
    v.type(ENTER)
    return v.left("took", sent("please keep the old folder")), sent("please keep the old folder")


def shell(function):
    function.shell = True
    return step(function)


@shell
def begun_in_a_shell_and_left_again(v):
    v.line("claude .")
    v.until("? for shortcuts")
    v.hand("hello, [y/n] is no question", 0.04)
    v.type(ENTER)
    v.left("took", sent("hello, [y/n] is no question"))
    v.type(b"\x04")
    time.sleep(0.4)
    v.line("stty size")
    v.line("echo behind it >> took", 0.01)
    want = sent("hello, [y/n] is no question") + "LEFT\nbehind it\n"
    return v.left("took", want), want


@shell
def written_the_moment_it_begins(v):
    v.line("claude .")
    v.until("? for shortcuts", 3)
    v.hand("the first words", 0.02)
    v.type(ENTER)
    return v.left("took", sent("the first words")), sent("the first words")


def at_an_agent(function):
    """The stand-in is in the pane from the beginning, but for the steps that begin it in a shell."""
    return None if getattr(function, "shell", False) else [str(person.root / "bin" / "claude"), "."]


if __name__ == "__main__":
    person.main("at an agent", at_an_agent)
