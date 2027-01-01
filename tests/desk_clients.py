#!/usr/bin/env python3
"""`desk --clients`: how many terminals are attached to one server now. A number only where tmux has answered to its end; it starts nothing, ends nothing
and names nobody. KOVAN_BIN is the program.

    python3 tests/desk_clients.py
"""
import os
import re
import signal
import stat
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BIN = Path(os.environ.get("KOVAN_BIN", "target/debug/kovan")).absolute()
TMUX = next(file for file in (BIN.parent / "core/tmux", BIN.parent.parent / "core/tmux", BIN.parent.parent / "lib/kovan/tmux") if file.exists())
base = os.environ.get("TMPDIR", "/tmp")
ROOT = Path(tempfile.mkdtemp(prefix="kv-dc.", dir=base if len(base) <= 40 else "/tmp")).resolve()
ENV = {"HOME": str(ROOT), "PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "SHELL": "/bin/sh", "TERM": "xterm-256color", "TMPDIR": str(ROOT),
       "TMUX_TMPDIR": str(ROOT), "XDG_RUNTIME_DIR": str(ROOT), "XDG_STATE_HOME": str(ROOT), "KOVAN_LANGUAGE": "en"}
SOURCE, VIEW = ROOT / "s", ROOT / "v"
NONE, UNSURE = "No terminal clients attached.", "Could not confirm the number of attached terminal clients."
NOBODY = "No server found at this address. Check the server name or socket path."


def run(*command, **more):
    env = {**ENV, **more.pop("env", {})}
    return subprocess.run([str(part) for part in command], env=env, capture_output=True, text=True, timeout=60, stdin=subprocess.DEVNULL, **more)


def tmux(*words):
    return run(TMUX, "-S", SOURCE, *words).stdout.strip()


def asks(*server, **env):
    return run(BIN, *(server or ("-S", SOURCE)), "desk", "--clients", env=env)


def need(condition, words, seen=None):
    if not condition:
        print(f"FAIL  {words}", file=sys.stderr)
        if seen is not None:
            print(f"rc {seen.returncode}\n{seen.stdout}{seen.stderr}", file=sys.stderr)
        sys.exit(1)


def says(sentence, code, words, *server, **env):
    """The first line names the server and the time, the second one is the answer, and there is nothing else. Only what is not known has its reason
    behind it, on stderr: see `why`."""
    seen = asks(*server, **env)
    lines = seen.stdout.splitlines()
    need(sentence == UNSURE or not seen.stderr, f"{words}: something on stderr", seen)
    name = str(server[1] if server else SOURCE)
    need(seen.returncode == code and len(lines) == 2 and lines[1] == sentence, f"{words}: not {sentence!r}", seen)
    need(re.fullmatch(re.escape(name) + r" · \d\d:\d\d:\d\d", lines[0]), f"{words}: the first line does not name the server and the time", seen)
    need(code == 0 or not re.search(r"\d", lines[1]), f"{words}: a number beside an answer that is none", seen)
    return seen


def why(seen, reason, words):
    need(len(seen.stderr.splitlines()) == 1 and seen.stderr.startswith("kovan: ") and reason in seen.stderr, f"{words}: not the reason {reason!r}", seen)


def attach(name, *command):
    run(TMUX, "-S", VIEW, "-f", "/dev/null", "new-session", "-d", "-s", name, "-x", "90", "-y", "24", "/usr/bin/env", "-u", "TMUX", "-u", "TMUX_PANE",
        *(command or (TMUX, "-S", SOURCE, "attach-session", "-t", "=studio")))


def until(find, words, seconds=15):
    end = time.monotonic() + seconds
    while not find():
        need(time.monotonic() < end, f"never: {words}")
        time.sleep(.05)


def count():
    return len(tmux("-N", "list-clients", "-F", "x").splitlines())


def gone():
    try:
        os.kill(server, 0)
    except ProcessLookupError:
        return True
    return False


def state():
    return tmux("list-panes", "-a", "-F", "#{pid} #{session_id} #{session_attached} #{pane_id} #{pane_pid} #{pane_dead}"), tmux("list-clients", "-F", "#{client_pid}")


try:
    for command in ("cat", "sleep 200"):
        tmux("-f", "/dev/null", "new-session", "-d", "-s", "studio" if command == "cat" else "garden", "-x", "90", "-y", "24", "/bin/sh", "-c", f"exec {command}")
    server = int(tmux("display-message", "-p", "#{pid}"))

    # 1, 2, 8, 9: none, one, two, one gone again. Nothing of anybody in it, and nothing is another one behind it.
    before = state()
    says(NONE, 0, "nobody is there")
    need(state() == before, "a question has changed the server")
    for n, sentence in ((1, "1 terminal client attached."), (2, "2 terminal clients attached.")):
        attach(f"p{n}")
        until(lambda: count() == n, f"{n} terminals")
        before = state()
        seen = says(sentence, 0, f"{n} are there")
        need(state() == before, "a question has changed the server")
        known = {word for text in before for word in text.split() if len(word) > 3} | {"studio", "garden", "pts"}
        need(not any(word in seen.stdout.splitlines()[1] for word in known), "somebody is named", seen)
    run(TMUX, "-S", VIEW, "kill-session", "-t", "=p1")
    until(lambda: count() == 1, "one terminal")
    says("1 terminal client attached.", 0, "one has gone")
    says("1 terminal client attached.", 0, "asked by its program, in the old way", KOVAN_ASK_BY_PROGRAM="1")
    turkish = asks(KOVAN_LANGUAGE="tr")
    need(turkish.returncode == 0 and "1" in turkish.stdout.splitlines()[1] and "terminal client" not in turkish.stdout, "in Turkish", turkish)

    # 10: KOVAN's own readers are none. A sidebar, a view of one window, a monitor, a reader that follows, a desk of machines.
    run(TMUX, "-S", VIEW, "kill-session", "-t", "=p2")
    until(lambda: count() == 0, "no terminal")
    run(BIN, "-S", SOURCE, "-t", "studio", "open")
    form = "#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}"
    pin = tmux("display-message", "-p", "-t", "garden:", form).translate(str.maketrans("", "", "@$%"))
    attach("window", BIN, "-S", SOURCE, "machine-join", pin, "--interactive", "--own-window", "--follow-pane")
    attach("monitor", BIN, "-S", SOURCE, "desk")
    machines = ROOT / "machines.toml"
    machines.write_text(f'[[machine]]\nname = "here"\nsocket = "{SOURCE}"\n')
    attach("machines", BIN, "desk", "--machines", machines)
    follow = subprocess.Popen([BIN, "-S", SOURCE, "snapshot", "--follow"], env=ENV, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL)
    time.sleep(3)
    need(len(tmux("list-panes", "-t", "studio:", "-F", "x").splitlines()) == 2, "no sidebar stands there, so this row shows nothing")
    alive = run(TMUX, "-S", VIEW, "list-sessions", "-F", "#{session_name}").stdout.split()
    need({"window", "monitor", "machines"} <= set(alive) and follow.poll() is None, f"a reader has ended, so this row shows nothing: {alive}")
    says(NONE, 0, "nothing but KOVAN's own readers is there")
    follow.stdin.close()
    follow.wait(timeout=10)

    # 6: a server has to be named, and one alone.
    for words in ((), ("-S", SOURCE, "-t", "studio")):
        seen = run(BIN, *words, "desk", "--clients")
        need(seen.returncode == 1 and "kovan -S" in seen.stderr and "kovan -L" in seen.stderr and "attached" not in seen.stdout, f"{words}: no server is named", seen)

    # 5: nobody is at that address, and nobody is started there. A socket that is left over is the same.
    says(NOBODY, 1, "a name that nobody has", "-L", "nobody")
    says(NOBODY, 1, "a path where nothing is", "-S", ROOT / "nowhere")
    need(not (ROOT / "nowhere").exists() and not list(ROOT.glob("tmux-*/nobody")), "a server was started")

    # 3: tmux stands still for longer than we wait. No number, no zero.
    attach("p3")
    until(lambda: count() == 1, "one terminal")
    os.kill(server, signal.SIGSTOP)
    try:
        why(says(UNSURE, 1, "tmux stands still"), "did not answer in time", "tmux stands still")
    finally:
        os.kill(server, signal.SIGCONT)
    says("1 terminal client attached.", 0, "tmux goes on")

    # 4: an answer without its end. Something stands between KOVAN and tmux and leaves the end away.
    cut = ROOT / "cut/bin/kovan"
    (ROOT / "cut/lib/kovan").mkdir(parents=True)
    cut.parent.mkdir()
    cut.write_bytes(BIN.read_bytes())
    cut.chmod(0o755)
    between = ROOT / "cut/lib/kovan/tmux"
    between.write_text(f'#!/bin/sh\nexec "{TMUX}" "$@"\n')
    between.chmod(0o755)
    seen = run(cut, "-S", SOURCE, "desk", "--clients", env={"KOVAN_ASK_BY_PROGRAM": "1"})
    need(seen.returncode == 0 and "1 terminal client attached." in seen.stdout, "the program between is not asked, so the next row shows nothing", seen)
    between.write_text(f'#!/bin/sh\ncase "$*" in *list-clients*) exit 0;; esac\nexec "{TMUX}" "$@"\n')
    seen = run(cut, "-S", SOURCE, "desk", "--clients", env={"KOVAN_ASK_BY_PROGRAM": "1"})
    need(seen.returncode == 1 and UNSURE in seen.stdout and NONE not in seen.stdout, "an empty answer without its end is taken for nobody", seen)
    why(seen, "did not answer to its end", "an empty answer")
    between.write_text(f'#!/bin/sh\ncase "$*" in *list-clients*) echo x; exit 0;; esac\nexec "{TMUX}" "$@"\n')
    seen = run(cut, "-S", SOURCE, "desk", "--clients", env={"KOVAN_ASK_BY_PROGRAM": "1"})
    need(seen.returncode == 1 and UNSURE in seen.stdout and "1 terminal" not in seen.stdout, "a part of the rows is taken for all", seen)
    why(seen, "did not answer to its end", "a part of the rows")
    between.rename(between.with_name("away"))
    seen = run(cut, "-S", SOURCE, "desk", "--clients", env={"KOVAN_ASK_BY_PROGRAM": "1"})
    need(seen.returncode == 1 and UNSURE in seen.stdout and NONE not in seen.stdout, "without a tmux of its own", seen)
    why(seen, "missing KOVAN tmux core", "without a tmux of its own")

    # A socket that may not be opened says nothing.
    run(TMUX, "-S", VIEW, "kill-session", "-t", "=p3")
    mode = SOURCE.stat().st_mode
    SOURCE.chmod(0)
    seen = asks()
    SOURCE.chmod(stat.S_IMODE(mode))
    need(os.geteuid() == 0 or seen.returncode == 1 and NONE not in seen.stdout, "a socket that may not be opened", seen)
    if os.geteuid():
        why(seen, "Permission denied", "a socket that may not be opened")
    tmux("kill-server")
    until(gone, "the end of the server")  # it answers before it ends, and in between nobody can know
    says(NOBODY, 1, "the server has ended")
    print("PASS  desk --clients: a number only where tmux has answered to its end, KOVAN's own readers are none, and nobody is named, started or ended")
finally:
    for socket in (VIEW, SOURCE):
        run(TMUX, "-S", socket, "-N", "kill-server")
