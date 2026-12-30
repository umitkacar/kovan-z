#!/usr/bin/env python3
"""A server dies with Codexes in it. Recovery names for each pane the conversation that was written in last there, and none that is
open twice. What stands in for Codex holds records of the same form open, as Codex does; nobody's own is touched."""
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

if not os.path.exists("/proc/self/comm"):
    print("SKIP  resume_codex.py: a program cannot take the name of a Codex on this system")
    sys.exit(0)
KOVAN = os.path.realpath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
CORE = shutil.which("tmux")
base = os.path.realpath(os.environ.get("TMPDIR") or "/tmp")
ROOT = Path(tempfile.mkdtemp(prefix="kv-cdx.", dir=base if len(base) <= 64 else os.path.realpath("/tmp")))
ENV = {"PATH": os.environ["PATH"], "HOME": str(ROOT), "XDG_STATE_HOME": str(ROOT / "state"), "XDG_RUNTIME_DIR": str(ROOT),
       "SHELL": "/bin/bash", "TERM": "xterm-256color", "LANG": "en_US.UTF-8", "KOVAN_LANGUAGE": "en"}
SOCK = ROOT / "s"
DAY = ROOT / ".codex/sessions/2026/12/30"
API = ROOT / "api"
# Of its own for each run: whoever holds a record open on this computer is counted, so also the stand-ins of a second run beside this one.
IDS = {name: str(uuid.uuid4()) for name in ("one", "two", "left", "shared", "helper")}
# It opens the records that its file names, in that order, and keeps them open; a word more in one of them is said by the test.
STANDIN = """import sys, time
open('/proc/self/comm', 'w').write('codex')
held = [open(path, 'a') for path in sys.argv[1:]]
print('ready', flush=True)
time.sleep(600)
"""


def fail(why):
    print(f"FAIL resume_codex.py: {why}", file=sys.stderr)
    sys.exit(1)


def core(*args):
    return subprocess.run([CORE, "-S", str(SOCK), *map(str, args)], env=ENV, capture_output=True, text=True, timeout=20).stdout.strip()


def kovan(*args):
    done = subprocess.run([KOVAN, "-S", str(SOCK), *map(str, args)], env=ENV, capture_output=True, text=True, timeout=60)
    if done.returncode:
        fail(f"kovan {args}: {done.stdout}{done.stderr}")
    return done.stdout


def record(name, second, source="cli", whose="user"):
    path = DAY / f"rollout-2026-12-30T21-37-05-{IDS[name]}.jsonl"
    about = {"id": IDS[name], "source": source, "thread_source": whose, "cwd": str(API)}
    path.write_text(json.dumps({"timestamp": "", "type": "session_meta", "payload": about}) + "\n")
    os.utime(path, (second, second))
    return path


def work(*names):
    return [sys.executable, "-I", str(ROOT / "standin.py"), *(str(DAY / f"rollout-2026-12-30T21-37-05-{IDS[n]}.jsonl") for n in names)]


def ready(pane):
    for _ in range(200):
        if "ready" in core("capture-pane", "-p", "-t", pane):
            return
        time.sleep(0.05)
    fail(f"the stand-in in {pane} does not begin")


def noted(name):
    kovan("-t", "team", "save-workspace", name)
    seats = json.loads((ROOT / f"state/kovan/workspace-v1-{name}.agents").read_text())["agents"]
    if [seat["agent"] for seat in seats] != ["codex"] * 4:
        fail(f"not four Codexes: {seats}")
    names = {number: name for name, number in IDS.items()}
    return [names.get(seat.get("conversation"), "-") for seat in seats]


try:
    DAY.mkdir(parents=True)
    API.mkdir()
    (ROOT / "standin.py").write_text(STANDIN)
    record("left", 100)
    record("one", 200)
    record("two", 100)
    record("shared", 100)
    record("helper", 900, {"subagent": "review"}, "subagent")
    # One that has left a conversation and has a helper; one with its own; one whose conversation another session has open, too; one
    # in which nobody has said a word.
    core("-f", "/dev/null", "new-session", "-d", "-s", "team", "-x", 160, "-y", 40, "-c", API, *work("left", "helper", "one"))
    for names in (("two",), ("shared",), ()):
        core("new-window", "-d", "-t", "=team:", "-c", API, *work(*names))
    core("new-session", "-d", "-s", "guest", "-x", 160, "-y", 40, "-c", API, *work("shared"))
    for pane in core("list-panes", "-a", "-F", "#{pane_id}").split():
        ready(pane)
    seen = noted("first")
    if seen != ["one", "two", "-", "-"]:
        fail(f"noted: {seen}")
    print("PASS  the conversation written in last is noted, no helper and none that two panes have open")

    os.utime(DAY / f"rollout-2026-12-30T21-37-05-{IDS['left']}.jsonl", (300, 300))
    seen = noted("back")
    if seen != ["left", "two", "-", "-"]:
        fail(f"behind a word in the one of before: {seen}")
    print("PASS  a word in the conversation of before makes that one the last")

    # The last one is put away while it is open. The older one is not the last.
    left = DAY / f"rollout-2026-12-30T21-37-05-{IDS['left']}.jsonl"
    left.rename(ROOT / left.name)
    seen = noted("away")
    if seen != ["-", "two", "-", "-"]:
        fail(f"with the last one put away: {seen}")
    (ROOT / left.name).rename(left)
    print("PASS  behind the last one put away the older one is not named in its place")

    said = kovan("snapshot") + kovan("-t", "team", "list") + kovan("checkpoints")
    if any(number in said for number in IDS.values()):
        fail("the number of a conversation stands in an output")
    os.kill(int(core("display-message", "-p", "#{pid}")), signal.SIGKILL)
    time.sleep(0.5)
    kovan("start", "--detach", "fresh")
    said = kovan("recover-workspace", "back", "again")
    lines = [" ".join(line.split()) for line in said.splitlines() if line.strip().startswith("codex resume")]
    why = "the last conversation that was written in here"
    many = "codex resume more than one sat in this folder, choose from its list"
    if lines != [f"codex resume {IDS['left']} {why}", f"codex resume {IDS['two']} {why}", many, many]:
        fail(f"another offer: {said}")
    print("PASS  each pane gets the line of its own conversation, and the list where that is not certain")

    record_of_two = DAY / f"rollout-2026-12-30T21-37-05-{IDS['two']}.jsonl"
    record_of_two.rename(ROOT / "put-away.jsonl")
    said = kovan("recover-workspace", "back", "later")
    if IDS["two"] in said or IDS["left"] not in said or "its conversation is not there any more, choose from the list" not in said:
        fail(f"a conversation that is gone is offered: {said}")
    (ROOT / "put-away.jsonl").rename(record_of_two)
    print("PASS  a conversation whose record is gone is not offered")

    pane = core("new-window", "-d", "-P", "-F", "#{pane_id}", "-t", "=fresh:", "-c", API, *work("two"))
    ready(pane)
    said = kovan("recover-workspace", "back", "twice")
    if IDS["two"] in said or IDS["left"] not in said:
        fail(f"an open conversation is offered a second time: {said}")
    print("PASS  a conversation that is open again is not offered a second time")
finally:
    for name in core("list-sessions", "-F", "#{session_name}").split():
        core("kill-session", "-t", f"={name}")
