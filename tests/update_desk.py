#!/usr/bin/env python3
"""A desk that was open when the program was changed: what it starts behind that is the other version. The rights are the ones of the
installation, asked by the helper itself: who may only look types nothing, and a grant that is taken away is taken away for both.

KOVAN_BIN is the one version, KOVAN_OTHER_BIN the other. Without the second a copy with another number is made. Played both ways: as
behind an update, and as behind the way back.
"""
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BIN = Path(os.environ.get("KOVAN_BIN", "target/debug/kovan")).absolute()
TMUX = BIN.parent.parent / "core/tmux"
base = os.environ.get("TMPDIR", "/tmp")
ROOT = Path(tempfile.mkdtemp(prefix="kv-old.", dir=base if len(base) <= 40 else "/tmp")).resolve()
ENV = {"HOME": str(ROOT), "PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "SHELL": "/bin/sh", "TERM": "xterm-256color", "TMPDIR": str(ROOT),
       "TMUX_TMPDIR": str(ROOT), "XDG_RUNTIME_DIR": str(ROOT), "XDG_STATE_HOME": str(ROOT), "KOVAN_LANGUAGE": "en"}
SOURCE, VIEW = ROOT / "s", ROOT / "v"


def run(*command, **more):
    return subprocess.run([str(part) for part in command], env=ENV, capture_output=True, text=True, timeout=30, stdin=subprocess.DEVNULL, **more)


def screen(desk):
    return run(TMUX, "-S", VIEW, "capture-pane", "-p", "-t", f"={desk}:").stdout


def fail(words):
    print(f"FAIL  {words}", file=sys.stderr)
    for desk in ("looks", "types", "window", "free"):
        print(f"--- {desk}\n{screen(desk)}", file=sys.stderr)
    sys.exit(1)


def need(condition, words):
    if not condition:
        fail(words)


def until(find, words, seconds=15):
    end = time.monotonic() + seconds
    while not find():
        need(time.monotonic() < end, f"never: {words}")
        time.sleep(.05)


# A build of before knows nothing of that moment.
OLDER = Path(os.environ["KOVAN_OTHER_BIN"]).absolute() if "KOVAN_OTHER_BIN" in os.environ else None


def version(program):
    return run(program, "--version").stdout.split()[1]


def other():
    if OLDER:
        return OLDER
    now = version(BIN)
    file = ROOT / "other"
    file.write_bytes(BIN.read_bytes().replace(now.encode(), (now[:-2] + "97").encode()))
    file.chmod(0o755)
    if sys.platform == "darwin":
        subprocess.run(["codesign", "-s", "-", "-f", str(file)], check=True, capture_output=True)
    return file


def put(source, to):
    fresh = to.with_name(to.name + ".next")
    fresh.write_bytes(source.read_bytes())
    fresh.chmod(0o755)
    os.replace(fresh, to)


def through(first, second, name):
    prefix = ROOT / name
    program, lib = prefix / "bin/kovan", prefix / "lib/kovan"
    program.parent.mkdir(parents=True)
    lib.mkdir(parents=True)
    put(first, program)
    put(TMUX, lib / "tmux")
    heard = ROOT / f"{name}.txt"
    heard.write_text("")
    pane = run(TMUX, "-S", SOURCE, "-f", "/dev/null", "new-session", "-d", "-P", "-F", "#{pane_id}", "-s", "studio", "-x", "100", "-y", "30",
               "/bin/sh", "-c", f'echo READY; while IFS= read -r line; do printf "%s\\n" "$line" >> "{heard}"; echo "GOT $line"; done').stdout.strip()
    run(TMUX, "-S", SOURCE, "set-option", "-p", "-t", pane, "@kovan-name", "CITRUS")
    grant = lib / "machine-operator.toml"
    grant.write_text(f'socket = "{SOURCE}"\nkeyboard = true\nsessions = ["studio"]\n')
    form = "#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}"
    word = run(TMUX, "-S", SOURCE, "display-message", "-p", "-t", pane, form).stdout.strip().translate(str.maketrans("", "", "@$%"))

    def view(session, *how):
        run(TMUX, "-S", VIEW, "-f", "/dev/null", "new-session", "-d", "-s", session, "-x", "100", "-y", "30", "/usr/bin/env", "-u", "TMUX", "-u", "TMUX_PANE",
            program, "-S", SOURCE, "machine-join", word, *how, "--own-window")
        until(lambda: "READY" in screen(session), f"the view {session}")

    # Opened while nothing limits this server.
    view("free", "--interactive")
    # From here on it is a managed one: without the grant a desk is only for looking.
    (lib / "activity.toml").write_text(f'socket = "{SOURCE}"\nfile = "{ROOT}/activity.json"\n')
    for file in (grant, lib / "activity.toml"):
        file.chmod(0o600)
    for desk, operator in (("looks", "false"), ("types", "true")):
        machines = ROOT / f"{name}-{desk}.toml"
        machines.write_text(f'[[machine]]\nname = "here"\nsocket = "{SOURCE}"\ninput = true\noperator = {operator}\n')
        run(TMUX, "-S", VIEW, "-f", "/dev/null", "new-session", "-d", "-s", desk, "-x", "150", "-y", "36",
            "/usr/bin/env", "-u", "TMUX", "-u", "TMUX_PANE", program, "desk", "--machines", machines)
        until(lambda: "CITRUS" in screen(desk), f"the list of the desk that {desk}")

    # The view of a window, by its own command: it stays a KOVAN as long as it is open, and asks the grant again and again.
    view("window", "--operator")

    def keys(desk, *what):
        run(TMUX, "-S", VIEW, "send-keys", "-t", f"={desk}:", *what)

    def choose(desk):
        keys(desk, "F9")
        time.sleep(.2)
        keys(desk, "/", "CITRUS")
        until(lambda: "/ CITRUS" in screen(desk), f"the search of the desk that {desk}")
        # The search goes when the desk has taken the choice. On a busy computer it can miss one, and a person presses Enter again.
        for _ in range(8):
            keys(desk, "Enter")
            end = time.monotonic() + 2
            while time.monotonic() < end:
                if "/ CITRUS" not in screen(desk):
                    return
                time.sleep(.05)
        fail(f"the desk that {desk} takes no choice")

    # The program is changed. Both desks are of the first version and stay open.
    aside = lib / version(first) / "kovan"
    aside.parent.mkdir()
    os.rename(program, aside)
    if first != OLDER:
        # By hand, with two moves, there is none at the place for a moment. What limits is not taken for missing then.
        keys("free", "-l", "typed-in-the-moment")
        keys("free", "Enter")
        until(lambda: " to leave" in screen("free"), "the end of a view that is limited by now")
        need(heard.read_text() == "", f"typed in the moment without a program: {heard.read_text()!r}")
    put(second, program)
    need(version(program) == version(second) != version(first), "the versions do not differ")

    done = run(program, "-S", SOURCE, "machine-join", word, "--interactive", "--own-window")
    need(done.returncode == 1 and "managed machine is monitor only" in done.stderr, f"the helper of a desk that looks: {done.stderr}")
    choose("looks")
    until(lambda: "Pane is dead (status 1" in screen("looks"), "the refusal for the desk that looks")
    keys("looks", "F10")
    keys("looks", "-l", "typed-by-one-who-looks")
    keys("looks", "Enter")
    time.sleep(1)
    need(heard.read_text() == "", f"a desk that only looks has typed: {heard.read_text()!r}")

    choose("types")
    until(lambda: "READY" in screen("types"), "the terminal at the desk that types")
    inside = next(ROOT.glob("tmux-*/kovan-machines-*")).parent.glob("kovan-machines-*")
    helpers = "".join(run(TMUX, "-S", server, "list-panes", "-F", "#{pane_start_command}").stdout for server in inside)
    need("machine-join" in helpers and str(aside) not in helpers, f"the helper is not the program at the place: {helpers}")
    keys("types", "F10")
    time.sleep(.3)
    keys("types", "-l", "typed-with-a-grant")
    keys("types", "Enter")
    until(lambda: heard.read_text() == "typed-with-a-grant\n", "the keys with a grant")
    keys("window", "-l", "typed-in-the-old-view")
    keys("window", "Enter")
    told = "typed-with-a-grant\ntyped-in-the-old-view\n"
    until(lambda: heard.read_text() == told, "the keys of the view of before")

    grant.rename(lib / "taken-away")
    # It asks before a key goes on its way: the key stays here, and the view lets go. It keeps the terminal until four figures are
    # typed, so that nothing behind it falls into a shell.
    keys("window", "-l", "typed-behind-the-grant")
    keys("window", "Enter")
    until(lambda: " to leave" in screen("window"), "the end of the open view")
    need(heard.read_text() == told, f"typed behind the grant: {heard.read_text()!r}")
    done = run(program, "-S", SOURCE, "machine-join", word, "--operator", "--own-window")
    need(done.returncode == 1 and "No such file" in done.stderr, f"a new view without a grant: {done.stderr}")
    # A desk that types asks for the list with the same grant: it has none to choose from any more.
    until(lambda: "endpoint error" in screen("types"), "the word of the desk without a grant")
    need(heard.read_text() == told, f"typed without a grant: {heard.read_text()!r}")
    (lib / "taken-away").rename(grant)

    # A word of a version that this one does not know is an error, and is not passed over.
    done = run(program, "-S", SOURCE, "machine-join", word, "--operator", "--a-word-of-tomorrow")
    need(done.returncode != 0 and heard.read_text() == told, f"an unknown word: {done.stdout}{done.stderr}")
    machine = {"name": "here", "ssh": ["nowhere"], "input": True, "operator": False, "a_word_of_tomorrow": True}
    done = run(program, "internal-machines", "join-routes", json.dumps(machine), word, "0")
    need(done.returncode != 0 and "a_word_of_tomorrow" in done.stderr, f"an unknown field: {done.stdout}{done.stderr}")
    for desk in ("looks", "types", "window", "free"):
        run(TMUX, "-S", VIEW, "kill-session", "-t", f"={desk}")
    run(TMUX, "-S", SOURCE, "kill-session", "-t", "=studio")


second = other()
try:
    through(BIN, second, "on")
    print(f"PASS  an open desk of {version(BIN)} with a helper of {version(second)}: no key without a grant, and the view of a window lets go when it is taken away")
    through(second, BIN, "back")
    print(f"PASS  the same the other way round, a desk of {version(second)} with a helper of {version(BIN)}")
finally:
    for desk in ("looks", "types", "window", "free"):
        run(TMUX, "-S", VIEW, "kill-session", "-t", f"={desk}")
    run(TMUX, "-S", SOURCE, "kill-session", "-t", "=studio")
