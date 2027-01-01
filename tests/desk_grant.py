#!/usr/bin/env python3
"""An open terminal of a desk, and the right to type that is taken away. Three doors: `machine-join --operator`, `machine-join --interactive`, and
`desk --operator`; the plain desk opens the second one for a whole window. Each asks for its right when it opens. Behind that it has to ask again
and again, and at a clear no it ends its own terminal and nothing else.

    python3 tests/desk_grant.py                all parts, some at once
    python3 tests/desk_grant.py only=saves     one part, here

KOVAN_BIN is the program. KOVAN_OTHER_BIN, one of before, is wanted by the part `older` alone; without it that part says SKIP.
"""
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BIN = Path(os.environ.get("KOVAN_BIN", "target/debug/kovan")).absolute()
OLDER = Path(os.environ["KOVAN_OTHER_BIN"]).absolute() if "KOVAN_OTHER_BIN" in os.environ else None
TMUX = next(file for file in (BIN.parent / "core/tmux", BIN.parent.parent / "core/tmux", BIN.parent.parent / "lib/kovan/tmux") if file.exists())
base = os.environ.get("TMPDIR", "/tmp")
# A clear no ends it at the next look, a file that is gone or not valid at the third. A look comes once a second; the rest is for a busy computer, and
# for the first one it is short, or three looks would do as well.
AT_ONCE, THIRD = 2.2, 6
TOLD = "right to type here"


class Place:
    """One installation, one server with two sessions, and the terminals of the people in front of it. Nothing outside of its own folder."""

    def __init__(self):
        self.root = Path(tempfile.mkdtemp(prefix="kv-dg.", dir=base if len(base) <= 40 else "/tmp")).resolve()
        self.env = {"HOME": str(self.root), "PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "SHELL": "/bin/sh", "TERM": "xterm-256color",
                    "TMPDIR": str(self.root), "TMUX_TMPDIR": str(self.root), "XDG_RUNTIME_DIR": str(self.root), "XDG_STATE_HOME": str(self.root),
                    "KOVAN_LANGUAGE": "en"}
        self.source, self.view = self.root / "s", self.root / "v"
        self.program, self.lib = self.root / "p/bin/kovan", self.root / "p/lib/kovan"
        self.program.parent.mkdir(parents=True)
        self.lib.mkdir(parents=True)
        self.put(BIN)
        self.lay(self.lib / "tmux", TMUX.read_bytes(), 0o755)
        self.panes = {}
        for name in ("studio", "garden"):
            (self.root / f"{name}.txt").write_text("")
            self.panes[name] = self.run(TMUX, "-S", self.source, "-f", "/dev/null", "new-session", "-d", "-P", "-F", "#{pane_id}", "-s", name, "-x", "100",
                                        "-y", "30", *self.program_of(name)).stdout.strip()
        self.groups = self.root / "groups.toml"
        self.groups.write_text('[[group]]\nname = "Local"\nsession = "studio"\n')

    def program_of(self, name):
        """What runs in a pane: it writes down each line that somebody has typed there."""
        heard = self.root / f"{name}.txt"
        return "/bin/sh", "-c", f'echo READY-{name}; while IFS= read -r line; do printf "%s\\n" "$line" >> "{heard}"; echo "GOT $line"; done'

    def put(self, program):
        self.lay(self.program, program.read_bytes(), 0o755)

    @staticmethod
    def lay(file, content, mode=0o600):
        """As a careful program does it: the new file whole beside the old one, and then in its place."""
        fresh = file.with_name(file.name + ".next")
        fresh.write_bytes(content if isinstance(content, bytes) else content.encode())
        fresh.chmod(mode)
        os.replace(fresh, file)

    # The three files of an owner.
    def machine(self, sessions=("studio",), keyboard=True, socket=None):
        return f'socket = "{socket or self.source}"\nkeyboard = {str(keyboard).lower()}\nsessions = [{", ".join(chr(34) + s + chr(34) for s in sessions)}]\n'

    def operator(self, keyboard=True, socket=None):
        return f'socket = "{socket or self.source}"\nkeyboard = {str(keyboard).lower()}\n'

    def limit(self, socket=None):
        return f'socket = "{socket or self.source}"\nfile = "{self.root}/activity.json"\n'

    def grant(self, name, content):
        self.lay(self.lib / f"{name}.toml", content)

    def take(self, name):
        (self.lib / f"{name}.toml").rename(self.lib / f"taken-{name}")

    def run(self, *command, **more):
        return subprocess.run([str(part) for part in command], env=self.env, capture_output=True, text=True, timeout=30, stdin=subprocess.DEVNULL, **more)

    def ask(self, *words):
        return self.run(TMUX, "-S", self.source, "-N", *words).stdout.strip()

    def heard(self, name="studio"):
        return (self.root / f"{name}.txt").read_text()

    # The terminals in front of it: each is a session of a server of its own, with a shell behind the program that notes what falls into it.
    def terminal(self, name, *command, size=("140", "34"), then=None):
        behind = self.root / f"{name}-shell.txt"
        self.run(TMUX, "-S", self.view, "-f", "/dev/null", "new-session", "-d", "-s", name, "-x", size[0], "-y", size[1], "/usr/bin/env", "-u", "TMUX", "-u",
                 "TMUX_PANE", "/bin/sh", "-c", f'before=$(stty -g); "$@"; echo "LEFT $? $([ "$before" = "$(stty -g)" ] && echo same settings)"; exec {then or f"cat > {behind}"}',
                 "sh", *command)
        # What has ended in front keeps its last picture, for whoever has to see why.
        self.run(TMUX, "-S", self.view, "set-option", "-g", "remain-on-exit", "on")

    def screen(self, name):
        return self.run(TMUX, "-S", self.view, "capture-pane", "-p", "-t", f"={name}:").stdout

    def keys(self, name, *what):
        self.run(TMUX, "-S", self.view, "send-keys", "-t", f"={name}:", *what)

    def behind(self, name):
        file = self.root / f"{name}-shell.txt"
        return file.read_text() if file.exists() else ""

    def pin(self, name="studio"):
        form = "#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}"
        return self.ask("display-message", "-p", "-t", self.panes[name], form).translate(str.maketrans("", "", "@$%"))

    def join(self, name, how, **more):
        self.terminal(name, self.program, "-S", self.source, "machine-join", self.pin(), how, **more)
        self.until(lambda: "READY-studio" in self.screen(name), f"the terminal {name}", name)

    def desk(self, name, *how):
        self.terminal(name, self.program, "-S", self.source, "-t", "studio", "desk", *how)
        self.until(lambda: "READY-studio" in self.screen(name), f"the desk {name}", name)

    def clients(self):
        return [line.split(" ") for line in self.ask("list-clients", "-F", "#{client_pid} #{session_name}").splitlines()]

    def until(self, find, words, name=None, seconds=15):
        end = time.monotonic() + seconds
        while not find():
            self.need(time.monotonic() < end, f"never: {words}", name)
            time.sleep(.05)

    def need(self, condition, words, name=None):
        if not condition:
            print(f"FAIL  {words}", file=sys.stderr)
            if name:
                print(self.screen(name), file=sys.stderr)
            raise SystemExit(1)

    def types(self, name, word, at="studio", seconds=5):
        """Whether what somebody types in this terminal arrives in that session."""
        self.keys(name, "-l", word)
        self.keys(name, "Enter")
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if word in self.heard(at):
                return True
            time.sleep(.05)
        return False

    def open(self, name, word="typed-with-a-right"):
        self.need(self.types(name, word), f"{name}: a key with the right does not arrive", name)

    def ends(self, name, within, why, door):
        """The right is gone since just now. Behind this time no key arrives any more, and the terminal says why."""
        time.sleep(within)
        self.types(name, "typed-without-a-right", seconds=1.2)
        self.need(not any("typed-without-a-right" in self.heard(at) for at in self.panes), f"{door}, {why}: what is typed {within} s behind it still arrives", name)
        self.need(TOLD in self.screen(name), f"{door}, {why}: nothing says why it has ended", name)
        # Where nobody types it leaves after a short silence. Then the shell stands there for all to see, and what is typed is for the shell. The part
        # `shell` asks for the one who types on.
        self.need("LEFT" in self.screen(name) or not self.behind(name), f"{door}, {why}: what was typed has fallen into the shell behind it", name)

    def stays(self, name, why, door, at="studio"):
        self.need(self.types(name, "typed-behind-it", at), f"{door}, {why}: the terminal has ended, or takes no key", name)

    def end(self):
        for server in (self.view, self.source):
            self.run(TMUX, "-S", server, "-N", "kill-server")


def operator(place, name="hand"):
    place.grant("machine-operator", place.machine())
    place.join(name, "--operator")
    place.open(name)


def interactive(place, name="hand"):
    place.join(name, "--interactive")
    place.open(name)


def desk(place, name="desk"):
    place.grant("activity", place.limit())
    place.grant("operator", place.operator())
    place.desk(name, "--operator", "--groups", place.groups)
    place.keys(name, "F10")
    place.until(lambda: "▶" in place.screen(name), "the terminal of the desk in its list", name)
    place.open(name)


def whole(place, name="desk"):
    """The plain desk, with the whole window of its pane open."""
    place.desk(name, "--interactive", "--groups", place.groups)
    place.keys(name, "F9")
    time.sleep(.3)
    place.keys(name, "w")
    place.until(place.clients, "the whole window of the plain desk", name)
    place.keys(name, "F10")
    place.until(lambda: "▶" in place.screen(name), "the whole window in the list of the desk", name)
    place.open(name)


def taken(place):
    """the right is taken away: a file is gone, or one that limits is there"""
    operator(place)
    place.take("machine-operator")
    place.ends("hand", THIRD, "the grant is gone", "machine-join --operator")


def limited(place):
    """a server that becomes a managed one while somebody types there"""
    interactive(place)
    place.grant("activity", place.limit())
    place.ends("hand", AT_ONCE, "the server is limited", "machine-join --interactive")


def closes(place, name, door):
    """The list stands there still, says that the terminal is over, and closes the desk by its own key."""
    place.until(lambda: "Terminal ended" in place.screen(name), f"{door}: the word of the list", name, 8)
    place.keys(name, "F9")
    time.sleep(.3)
    place.keys(name, "q")
    place.until(lambda: "LEFT 0 same settings" in place.screen(name), f"{door}: the end of the desk by its own key", name, 8)


def desk_taken(place):
    """the right of desk --operator is taken away"""
    desk(place)
    place.take("operator")
    place.ends("desk", THIRD, "the grant is gone", "desk --operator")
    closes(place, "desk", "desk --operator")


def desk_limited(place):
    """the whole window of a plain desk, on a server that becomes a managed one"""
    whole(place)
    place.grant("activity", place.limit())
    place.ends("desk", AT_ONCE, "the server is limited", "the whole window of a plain desk")
    closes(place, "desk", "the whole window of a plain desk")


def goes_on_typing(place, name, door):
    """Somebody types `q` after `q` while the right goes, and goes on for a while. In the list of a desk that key closes it: a side that is over has to
    keep the keyboard."""
    end = time.monotonic() + THIRD + 2
    while time.monotonic() < end:
        place.keys(name, "q")
        time.sleep(.04)
    time.sleep(2.5)
    place.need("LEFT" not in place.screen(name) and "KOVAN" in place.screen(name), f"{door}: what somebody went on typing has closed the desk", name)
    place.need(place.behind(name) == "", f"{door}: keys have fallen into the shell that the desk was opened from", name)


def desk_typing(place):
    """who types on while the terminal of desk --operator ends does not type into its list"""
    desk(place)
    place.take("operator")
    goes_on_typing(place, "desk", "desk --operator")
    place.need(TOLD in place.screen("desk"), "nothing says why it has ended", "desk")


def machines_typing(place):
    """the same for a desk of machines, whose keyboard goes to the list when its terminal is over"""
    place.grant("activity", place.limit())
    place.grant("machine-operator", place.machine())
    place.ask("set-option", "-p", "-t", place.panes["studio"], "@kovan-name", "CITRUS")
    machines = place.root / "machines.toml"
    machines.write_text(f'[[machine]]\nname = "here"\nsocket = "{place.source}"\ninput = true\noperator = true\n')
    place.terminal("desk", place.program, "desk", "--machines", machines, size=("150", "36"))
    place.until(lambda: "CITRUS" in place.screen("desk"), "the list of the machines", "desk")
    place.keys("desk", "F9")
    time.sleep(.3)
    for _ in range(8):
        place.keys("desk", "Enter")
        time.sleep(1)
        if place.clients() or "READY-studio" in place.screen("desk"):
            break
    place.until(lambda: "READY-studio" in place.screen("desk"), "the terminal of the desk", "desk")
    place.keys("desk", "F10")
    time.sleep(.3)
    place.open("desk")
    place.take("machine-operator")
    goes_on_typing(place, "desk", "desk --machines")


def words(place):
    """a valid file that does not give this right any more ends it at the next look"""
    for n, (why, content) in enumerate({"another session": place.machine(["garden"]), "no keyboard": place.machine(keyboard=False),
                                        "another server": place.machine(socket=place.root / "elsewhere")}.items()):
        operator(place, f"hand{n}")
        place.grant("machine-operator", content)
        place.ends(f"hand{n}", AT_ONCE, why, "machine-join --operator")


def desk_words(place):
    """the same for desk --operator"""
    for n, (why, content) in enumerate({"no keyboard": place.operator(keyboard=False), "another server": place.operator(socket=place.root / "elsewhere")}.items()):
        desk(place, f"desk{n}")
        place.grant("operator", content)
        place.ends(f"desk{n}", AT_ONCE, why, "desk --operator")
        place.run(TMUX, "-S", place.view, "kill-session", "-t", f"=desk{n}")
        place.until(lambda: not place.clients(), "the end of the desk")


def private(place):
    """a grant that others may read, or nobody, is none: size and time of the file stay as they were"""
    for n, mode in enumerate((0o644, 0o000)):
        operator(place, f"hand{n}")
        (place.lib / "machine-operator.toml").chmod(mode)
        place.ends(f"hand{n}", THIRD, f"mode {mode:03o}", "machine-join --operator")
        (place.lib / "machine-operator.toml").chmod(0o600)


def goes(place):
    """tmux's own keys take the terminal to another session: one that the file does not name ends it, one that it names does not"""
    operator(place)
    place.keys("hand", "C-b", ")")
    place.until(lambda: place.clients()[0][1] == "garden", "the other session", "hand")
    place.ends("hand", AT_ONCE, "a session that is not named", "machine-join --operator")
    place.grant("machine-operator", place.machine(["studio", "garden"]))
    place.join("both", "--operator")
    place.keys("both", "C-b", ")")
    place.until(lambda: place.clients()[-1][1] == "garden", "the other session", "both")
    time.sleep(THIRD)
    place.stays("both", "a session that is named", "machine-join --operator", at="garden")


def scrolls(place):
    """looking back, a pane beside it that ends and another window are no reason to end"""
    operator(place)
    beside = place.ask("split-window", "-d", "-P", "-F", "#{pane_id}", "-t", "studio:", "sleep 100")
    place.keys("hand", "C-b", "[")
    place.until(lambda: place.ask("display-message", "-p", "-t", place.panes["studio"], "#{pane_in_mode}") == "1", "the past", "hand")
    time.sleep(THIRD)
    place.keys("hand", "q")
    place.stays("hand", "somebody has looked back", "machine-join --operator")
    place.ask("kill-pane", "-t", beside)
    place.ask("new-window", "-t", "studio:", "-n", "second", *place.program_of("garden"))
    time.sleep(THIRD)
    place.stays("hand", "another window", "machine-join --operator", at="garden")


def saves(place):
    """an owner who saves the file again and again: whole ones, ones written over, and an editor that lets it be gone for a moment"""
    operator(place)
    file = place.lib / "machine-operator.toml"
    for n in range(60):
        place.grant("machine-operator", place.machine() + f"# {n}\n")
        # Written over in its place it is empty until the disk has let it go, some 100 ms where others write too. Ten of those in a second would be
        # a file that is not there.
        if n % 10 == 0:
            file.write_text(place.machine() + f"# over {n}\n")
        aside = file.rename(place.lib / "aside")
        time.sleep(.005)
        aside.rename(file)
        time.sleep(.09)
    # One look finds nothing, and the next one finds it again. A disk that is busy holds the way back up by a second and more (measured: 2.1 s away
    # in the place of 1.2), and three looks without a file are a no.
    for _ in range(6):
        aside = file.rename(place.lib / "aside")
        time.sleep(.6)
        aside.rename(file)
        time.sleep(1.2)
    place.stays("hand", "the file was saved again and again", "machine-join --operator")


def unknown(place):
    """nobody has said no: a folder that cannot be entered, and a tmux that does not answer"""
    operator(place)
    place.lib.chmod(0o000)
    time.sleep(THIRD)
    still = place.types("hand", "typed-at-a-closed-door")
    place.lib.chmod(0o700)
    place.need(still, "a folder that cannot be entered has ended the terminal", "hand")
    server = int(place.ask("display-message", "-p", "#{pid}"))
    os.kill(server, signal.SIGSTOP)
    try:
        time.sleep(THIRD)
    finally:
        os.kill(server, signal.SIGCONT)
    place.stays("hand", "tmux did not answer for a while", "machine-join --operator")


def hangs(place):
    """a look that hangs holds nobody up: whoever leaves the terminal meanwhile, or is told to end, is out at once"""
    operator(place)
    server = int(place.ask("display-message", "-p", "#{pid}"))
    client, _ = place.clients()[0]
    os.kill(server, signal.SIGSTOP)
    try:
        # By now a look has asked tmux and waits for its answer.
        time.sleep(1.5)
        begun = time.monotonic()
        os.kill(int(client), signal.SIGKILL)
        place.until(lambda: "LEFT 137" in place.screen("hand"), "the shell behind a client that has gone", "hand", 4)
        took = time.monotonic() - begun
        place.need(took < 1, f"it took {took:.1f} s until the shell was there", "hand")
        # What stands behind it can wait for keys, though nobody has put the terminal in order.
        place.keys("hand", "-l", "for-the-shell")
        place.keys("hand", "C-j")
        place.until(lambda: "for-the-shell" in place.behind("hand"), "a key for the shell", "hand", 4)
    finally:
        os.kill(server, signal.SIGCONT)


def unlimited(place):
    """nothing limits the server any more, or the program is turned by hand: no reason to end"""
    desk(place)
    place.take("activity")
    time.sleep(THIRD)
    place.stays("desk", "nothing limits the server any more", "desk --operator")
    interactive(place)
    aside = place.program.rename(place.program.with_name("kovan-aside"))
    time.sleep(THIRD)
    aside.rename(place.program)
    place.stays("desk", "the program was away for a moment", "desk --operator")
    place.stays("hand", "the program was away for a moment", "machine-join --interactive")


def person(place):
    """what ends is this terminal alone: the one of a person in the same session stays, and so do the server and its programs"""
    operator(place)
    place.terminal("person", TMUX, "-S", place.source, "attach-session", "-t", "=studio")
    place.until(lambda: len(place.clients()) == 2, "the person's own terminal", "person")
    before = place.ask("list-panes", "-a", "-F", "#{pid} #{session_id} #{pane_id} #{pane_pid} #{pane_dead}")
    place.take("machine-operator")
    place.ends("hand", THIRD, "the grant is gone", "machine-join --operator")
    place.need(len(place.clients()) == 1, "not one terminal is left", "person")
    place.need(place.types("person", "typed-by-the-owner"), "the person's own terminal does not type any more", "person")
    place.need(place.ask("list-panes", "-a", "-F", "#{pid} #{session_id} #{pane_id} #{pane_pid} #{pane_dead}") == before, "a program or the server is another one")


def orphan(place):
    """a KOVAN that is ended hard takes its terminal with it, for nobody would look any more"""
    if not sys.platform.startswith("linux"):
        return "macOS does not end a child with its parent"
    place.grant("machine-operator", place.machine())
    # What stands behind it does not read, or it would die of the state of the terminal, and the client with that.
    place.join("hand", "--operator", then="sleep 100")
    place.open("hand")
    client = int(place.clients()[0][0])
    os.kill(int(place.run("ps", "-o", "ppid=", "-p", client).stdout), signal.SIGKILL)
    place.until(lambda: not place.clients(), "the end of a terminal that nobody watches over", "hand", 5)
    place.until(lambda: "LEFT 137" in place.screen("hand"), "the shell behind it", "hand", 5)
    # The word for the child alone opens no door by itself.
    place.terminal("alone", "/usr/bin/env", "KOVAN_ATTACH_WATCHED=1", place.program, "-S", place.source, "machine-join", place.pin(), "--operator")
    place.until(lambda: "LEFT 1" in place.screen("alone"), "the end of one that says it is watched", "alone")
    place.need(not place.clients(), "a terminal without a watcher", "alone")


def shell(place):
    """what somebody goes on typing does not fall into the shell behind the terminal, and the shell finds its settings again"""
    operator(place)
    place.take("machine-operator")
    end = time.monotonic() + THIRD + 1
    while time.monotonic() < end:
        place.keys("hand", "-l", "x")
        time.sleep(.02)
    place.until(lambda: re.search(r"Type (\d{4})|(\d{4}) to leave", place.screen("hand")), "the four figures", "hand")
    place.need(place.behind("hand") == "" and "LEFT" not in place.screen("hand"), "keys have fallen into the shell", "hand")
    time.sleep(1)
    place.keys("hand", "-l", next(filter(None, re.search(r"Type (\d{4})|(\d{4}) to leave", place.screen("hand")).groups())))
    place.until(lambda: "LEFT 1 same settings" in place.screen("hand"), "the shell with its old settings", "hand")
    place.need(TOLD in place.screen("hand"), "nothing says why it has ended", "hand")
    place.keys("hand", "-l", "for-the-shell")
    place.keys("hand", "Enter")
    place.until(lambda: place.behind("hand") == "for-the-shell\n", f"what is typed in the shell: {place.behind('hand')!r}", "hand")
    # Where nobody types it leaves by itself.
    operator_again = place.lib / "taken-machine-operator"
    operator_again.rename(place.lib / "machine-operator.toml")
    place.join("quiet", "--operator")
    place.take("machine-operator")
    place.until(lambda: "LEFT 1 same settings" in place.screen("quiet"), "the shell behind a quiet terminal", "quiet", THIRD + 8)


def stopped(place):
    """a terminal that is halted from outside hears no soft word, and tmux goes on reading its keys: it ends all the same"""
    operator(place)
    client = int(place.clients()[0][0])
    os.kill(client, signal.SIGSTOP)
    place.need(place.types("hand", "typed-while-it-is-halted"), "tmux does not read the keys of a halted terminal any more: this part shows nothing", "hand")
    place.take("machine-operator")
    try:
        place.ends("hand", THIRD + 2, "the grant is gone", "machine-join --operator, halted")
        place.need(not place.clients(), "tmux still counts the terminal", "hand")
    finally:
        try:
            os.kill(client, signal.SIGCONT)
        except ProcessLookupError:
            pass


def still(place):
    """tmux itself stands still while the right goes: its client waits for an answer that does not come, and is ended all the same. What was typed
    meanwhile does not arrive when tmux goes on"""
    interactive(place)
    server = int(place.ask("display-message", "-p", "#{pid}"))
    os.kill(server, signal.SIGSTOP)
    try:
        place.grant("activity", place.limit())
        place.keys("hand", "-l", "typed-while-tmux-stands-still")
        place.keys("hand", "Enter")
        place.until(lambda: TOLD in place.screen("hand"), "the end of a terminal while tmux stands still", "hand", 6)
    finally:
        os.kill(server, signal.SIGCONT)
    time.sleep(1.5)
    place.need("typed-while-tmux-stands-still" not in place.heard(), "what was typed meanwhile has arrived behind the end", "hand")
    place.need(not place.clients(), "tmux still counts the terminal", "hand")


def reader(place):
    """while tmux stands still and its client has gone, a program that only reads goes on reading behind KOVAN, also where it ends behind tmux alone.
    And tmux answers when it goes on"""
    interactive(place)
    place.terminal("plain", TMUX, "-S", place.source, "attach-session", "-t", "=studio")
    place.until(lambda: len(place.clients()) == 2, "two terminals, one of them without KOVAN", "plain")
    server, clients = int(place.ask("display-message", "-p", "#{pid}")), [int(pid) for pid, _ in place.clients()]
    os.kill(server, signal.SIGSTOP)
    try:
        for client in clients:
            os.kill(client, signal.SIGKILL)
        for name in ("hand", "plain"):
            place.until(lambda: "LEFT 137" in place.screen(name), "what stands behind a client that has gone", name, 4)
        time.sleep(.5)
        ended = {name: "unavailable" in place.screen(name) for name in ("hand", "plain")}
        print(f"      a plain reader has ended: behind KOVAN {ended['hand']}, behind tmux alone {ended['plain']}")
        place.need(not ended["hand"], "a plain reader has ended behind KOVAN", "hand")
        place.keys("hand", "-l", "for-the-reader")
        place.keys("hand", "C-j")
        place.until(lambda: "for-the-reader" in place.behind("hand"), "a line for the reader", "hand", 4)
    finally:
        os.kill(server, signal.SIGCONT)
    place.need(place.ask("display-message", "-p", "#{pid}") == str(server), "tmux does not answer any more", "hand")


def letter(place):
    """somebody has typed a letter into a terminal that stands still, its client is ended, and the shell behind it takes a command: tmux answers when it
    goes on, and its other session is there. A shell takes from the terminal what a server needs that shares it"""
    shell = "zsh -f -i" if shutil.which("zsh", path=place.env["PATH"]) else "/bin/bash --norc --noprofile -i"
    place.join("hand", "--interactive", then=f"/usr/bin/env PS1='shell> ' {shell}")
    place.open("hand")
    server, client = int(place.ask("display-message", "-p", "#{pid}")), int(place.clients()[0][0])
    os.kill(server, signal.SIGSTOP)
    try:
        time.sleep(.3)
        place.keys("hand", "-l", "x")
        time.sleep(.3)
        os.kill(client, signal.SIGKILL)
        place.until(lambda: "LEFT 137" in place.screen("hand"), "the shell behind a client that has gone", "hand", 4)
        time.sleep(1)
        place.keys("hand", "C-u")
        place.keys("hand", "-l", "echo for-the-$((40 + 2))")
        place.keys("hand", "C-m")
        place.until(lambda: "for-the-42" in place.screen("hand"), "a command in the shell", "hand", 4)
    finally:
        os.kill(server, signal.SIGCONT)
    try:
        names = subprocess.run([TMUX, "-S", place.source, "-N", "list-sessions", "-F", "#{session_name}"], env=place.env, capture_output=True, text=True,
                               timeout=8, stdin=subprocess.DEVNULL).stdout.split()
    except subprocess.TimeoutExpired:
        os.kill(server, signal.SIGKILL)   # it hears no softer word
        names = None
    place.need(names is not None and sorted(names) == ["garden", "studio"], f"tmux after it goes on ({shell}): {names or 'silent for 8 s'}", "hand")


def locked(place):
    """a terminal that cannot be opened by its name, as behind su to another account: tmux stands still, the right goes, and somebody types on, whole
    lines with their Enter. No line runs in the shell behind it"""
    if os.geteuid() == 0:
        return "root opens every terminal"
    server = int(place.ask("display-message", "-p", "#{pid}"))
    # Once tmux goes on while somebody is still typing, and once it stands still to the end.
    for name, goes_on in (("midway", True), ("hand", False)):
        # The name of this one terminal is closed, and behind KOVAN it is open again.
        place.terminal(name, "/bin/sh", "-c", 'mine=$(tty); chmod 000 "$mine"; "$@"; how=$?; chmod 600 "$mine"; exit $how', "sh", place.program, "-S",
                       place.source, "machine-join", place.pin(), "--interactive", then="/usr/bin/env PS1='shell> ' /bin/bash --norc --noprofile -i")
        place.until(lambda: "READY-studio" in place.screen(name), f"the terminal {name}", name)
        place.open(name, f"typed-with-a-right-{name}")
        os.kill(server, signal.SIGSTOP)
        try:
            place.grant("activity", place.limit())
            # Somebody types lines all the time, until two seconds behind the end. Between two of them the terminal is empty for a moment. Who rests
            # for half a second has the shell back, and a line is for the shell then.
            told, last, rest, begun = None, time.monotonic(), 0, time.monotonic()
            while not told or time.monotonic() - told < 2:
                place.need(told or time.monotonic() - begun < 8, "never: the end of the right", name)
                if told and goes_on and time.monotonic() - told > 1:
                    os.kill(server, signal.SIGCONT)
                place.keys(name, "-l", "printf 'fal%s' len")
                place.keys(name, "C-m")
                last, rest = time.monotonic(), max(rest, time.monotonic() - last)
                place.need(rest < .4, f"the computer is too busy for this part, which shows nothing: {rest:.1f} s between two lines")
                screen = place.screen(name)
                place.need("fallen" not in screen, f"a line that somebody typed on has run in the shell behind, {name}", name)
                told = told or (time.monotonic() if TOLD in screen else None)
                time.sleep(.03)
            if goes_on:
                place.need(place.ask("display-message", "-p", "#{pid}") == str(server), "tmux does not answer any more", name)
                place.take("activity")
                continue
            figures = lambda: re.search(r"Type (\d{4})|(\d{4}) to leave", place.screen(name))
            place.until(lambda: figures() or "LEFT" in place.screen(name), "the four figures, or the end", name)
            if "LEFT" not in place.screen(name):
                time.sleep(1)
                place.keys(name, "-l", next(filter(None, figures().groups())))
            place.until(lambda: "LEFT 1" in place.screen(name), "the shell behind it", name)
            time.sleep(.5)
            place.need("fallen" not in place.screen(name), f"a line that somebody typed on has run in the shell behind, {name}", name)
            place.keys(name, "-l", "echo for-the-$((40 + 2))")
            place.keys(name, "C-m")
            place.until(lambda: "for-the-42" in place.screen(name), "a command in the shell", name, 4)
        finally:
            os.kill(server, signal.SIGCONT)
    # Here the shell shares the opening of the server, as with tmux alone. On a Mac such a server can fall silent for ever (see `letter`).
    try:
        subprocess.run([TMUX, "-S", place.source, "-N", "list-sessions"], env=place.env, capture_output=True, timeout=6, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        os.kill(server, signal.SIGKILL)
        place.need(sys.platform == "darwin", "tmux does not answer any more", "hand")
        print("      tmux answers nobody any more, as it does on a Mac without KOVAN")


def life(place):
    """the ordinary ends and the ordinary life are the ones of before"""
    operator(place)
    place.keys("hand", "C-b", "d")
    place.until(lambda: "LEFT 0 same settings" in place.screen("hand"), "a terminal that is left by its own key", "hand")
    interactive(place, "told")
    os.kill(int(place.clients()[0][0]), signal.SIGTERM)
    place.until(lambda: "LEFT 1 same settings" in place.screen("told"), "a terminal that is told to end", "told")
    # The one who has started it is told to end: its terminal goes with it.
    interactive(place, "outer")
    pid = int(place.run(TMUX, "-S", place.view, "display-message", "-p", "-t", "=outer:", "#{pane_pid}").stdout)
    child = int(place.run("ps", "-o", "pid=", "--ppid", pid).stdout) if sys.platform != "darwin" else int(place.run("pgrep", "-P", pid).stdout)
    os.kill(child, signal.SIGTERM)
    place.until(lambda: "LEFT 1 same settings" in place.screen("outer"), "a KOVAN that is told to end", "outer")
    place.need(not place.clients(), "its terminal is still there", "outer")
    # Ctrl+B Ctrl+Z gives the shell back, and fg the terminal.
    place.terminal("jobs", "bash", "--norc", "--noprofile", "-i")
    place.until(lambda: "$" in place.screen("jobs"), "a shell with jobs", "jobs")
    place.keys("jobs", "-l", f"{place.program} -S {place.source} machine-join {place.pin()} --interactive")
    place.keys("jobs", "Enter")
    place.until(lambda: "GOT typed-with-a-right" in place.screen("jobs"), "the terminal in a shell", "jobs")
    place.keys("jobs", "C-b", "C-z")
    place.until(lambda: "Stopped" in place.screen("jobs"), "the shell behind Ctrl+Z", "jobs")
    place.keys("jobs", "-l", "echo in-the-$((40 + 2))")
    place.keys("jobs", "Enter")
    place.until(lambda: "in-the-42" in place.screen("jobs"), "a command in the shell", "jobs")
    place.need("in-the" not in place.heard(), "a key for the shell went to the other side", "jobs")
    place.keys("jobs", "-l", "fg")
    place.keys("jobs", "Enter")
    place.until(lambda: "GOT typed-with-a-right" in place.screen("jobs") and "in-the-42" not in place.screen("jobs"), "the terminal behind fg", "jobs")
    place.stays("jobs", "fg", "machine-join --interactive")
    place.run(TMUX, "-S", place.view, "resize-window", "-t", "=jobs:", "-x", "111", "-y", "29")
    place.until(lambda: place.ask("list-clients", "-F", "#{client_width} #{client_height}") == "111 29", "another size", "jobs")
    # Another session on the server is over: a terminal in it ends as it did.
    place.ask("kill-session", "-t", "=studio")
    place.until(lambda: "$" in place.screen("jobs").strip().splitlines()[-1], "the shell behind a session that is over", "jobs")


def suspended(place):
    """a right that is taken while the terminal is put to sleep by Ctrl+Z: fg does not bring it back"""
    place.grant("machine-operator", place.machine())
    place.terminal("jobs", "bash", "--norc", "--noprofile", "-i")
    place.until(lambda: "$" in place.screen("jobs"), "a shell with jobs", "jobs")
    place.keys("jobs", "-l", f"{place.program} -S {place.source} machine-join {place.pin()} --operator")
    place.keys("jobs", "Enter")
    place.until(lambda: "READY-studio" in place.screen("jobs"), "the terminal in a shell", "jobs")
    place.keys("jobs", "C-b", "C-z")
    place.until(lambda: "Stopped" in place.screen("jobs"), "the shell behind Ctrl+Z", "jobs")
    place.grant("machine-operator", place.machine(keyboard=False))
    place.keys("jobs", "-l", "fg")
    place.keys("jobs", "Enter")
    time.sleep(1.5)
    place.need(not place.types("jobs", "typed-behind-fg", seconds=1.5), "a terminal that came back without a right takes keys", "jobs")
    place.need(TOLD in place.screen("jobs"), "nothing says why it has ended", "jobs")


def older(place):
    """a desk of before that was open through an update: its whole window by the helper of now. It says what to do and does not wait for ever; and a
    desk of now with a helper of before"""
    if not OLDER:
        return "no KOVAN_OTHER_BIN: a desk of before is not tried"
    place.put(OLDER)
    place.desk("desk", "--interactive", "--groups", place.groups)
    place.put(BIN)
    place.keys("desk", "F9")
    time.sleep(.3)
    place.keys("desk", "w")
    place.until(lambda: "older KOVAN" in place.screen("desk"), "the sentence for a desk of before", "desk", 5)
    place.need(not place.clients(), "a terminal without a watcher", "desk")
    place.keys("desk", "F9")
    time.sleep(.3)
    place.keys("desk", "q")
    place.until(lambda: "LEFT" in place.screen("desk"), "the end of the desk by its own key", "desk")
    place.desk("new", "--interactive", "--groups", place.groups)
    place.put(OLDER)
    place.keys("new", "F9")
    time.sleep(.3)
    place.keys("new", "w")
    place.until(place.clients, "the whole window by a helper of before", "new")
    place.keys("new", "F10")
    time.sleep(1)
    place.stays("new", "a helper of before", "a desk of now")
    place.need("Waiting for" not in place.screen("new"), "the desk does not know its terminal", "new")


PARTS = {part.__name__: part for part in (taken, limited, desk_taken, desk_limited, desk_typing, machines_typing, words, desk_words, private, goes, scrolls, saves, unknown, hangs, unlimited, person,
                                          orphan, shell, stopped, still, reader, letter, locked, life, suspended, older)}


def play(name):
    begun = time.monotonic()
    place = Place()
    try:
        skipped = PARTS[name](place)
    finally:
        place.end()
    said = " ".join(PARTS[name].__doc__.split())
    print(f"SKIP  {skipped}" if skipped else f"PASS  {said}   ({time.monotonic() - begun:.0f} s)")


only = [word[5:].split(",") for word in sys.argv[1:] if word.startswith("only=")]
wanted = only[0] if only else list(PARTS)
if len(wanted) == 1:
    play(wanted[0])
else:
    waiting, runs, bad = list(wanted), {}, []
    while waiting or runs:
        while waiting and len(runs) < 6:
            name = waiting.pop(0)
            runs[name] = subprocess.Popen([sys.executable, __file__, f"only={name}"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        for name in [name for name, run in runs.items() if run.poll() is not None]:
            run = runs.pop(name)
            print(run.stdout.read().rstrip())
            if run.returncode:
                bad.append(name)
        time.sleep(.05)
    if bad:
        print(f"FAIL  {len(bad)} of {len(wanted)} parts: {', '.join(bad)}", file=sys.stderr)
        sys.exit(1)
