#!/usr/bin/env python3
"""The keeper of the connection to another computer, with the real ssh and an sshd of this test. Run from the project root.

It has to end with whoever holds it, by whatever way, also while a view is open over it: nothing of ssh may be left here, and no program over
there. KOVAN_BIN names the program. Without an sshd it is SKIP.
"""
import json
import os
import pathlib
import pty
import select
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import termios
import time

KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
SSHD = "/usr/sbin/sshd"
if not os.path.exists(SSHD) or not shutil.which("ssh-keygen"):
    print("SKIP  no sshd on this computer")
    sys.exit(0)

# KOVAN keeps no connection where the name of its socket would be too long, and the folder that macOS gives is.
parent = os.path.realpath(os.environ.get("TMPDIR") or "/tmp")
root = pathlib.Path(tempfile.mkdtemp(prefix="kv-kc-", dir=parent if len(parent) <= 36 else "/tmp")).resolve()
os.chmod(root, 0o700)
MARK = f"6{os.getpid()}.5"     # a sleep of this length is ours, wherever it runs


def fail(*words):
    print("kept_connection:", *words, file=sys.stderr)
    sys.exit(1)


def until(what, seconds=5.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if what():
            return True
        time.sleep(0.05)
    return False


def running(*words):
    """The programs of this user whose words hold all of these."""
    rows = subprocess.run(["ps", "-axo", "pid=,args="], capture_output=True, text=True).stdout.splitlines()
    return [r.strip()[:150] for r in rows if all(w in r for w in words) and "ps -axo" not in r]


for name in ("host", "user", "other"):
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
""")
user = subprocess.run(["id", "-un"], capture_output=True, text=True, check=True).stdout.strip()
hosts = ""
for host, key in (("far", "user"), ("refused", "other")):
    hosts += f"""Host {host}
  HostName 127.0.0.1
  Port {port}
  HostKeyAlias test
  User {user}
  IdentitiesOnly yes
  IdentityAgent none
  IdentityFile {root}/{key}
  UserKnownHostsFile {root}/known
  GlobalKnownHostsFile none
"""
config = root / "ssh_config"
config.write_text(hosts)
env = dict(os.environ, KOVAN_LANGUAGE="en", KOVAN_SSH_CONFIG=str(config), HOME=str(root), XDG_RUNTIME_DIR=str(root))
for name in ("TMUX", "TMUX_PANE"):
    env.pop(name, None)
# KOVAN takes no program and no configuration of ssh out of the folder in which one stands. This one is empty.
(root / "stand").mkdir()
os.chdir(root / "stand")
server = subprocess.Popen([SSHD, "-D", "-e", "-f", str(root / "sshd_config")], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                          stderr=open(root / "sshd.log", "w"))


def connects():
    with socket.socket() as s:
        return s.connect_ex(("127.0.0.1", port)) == 0


def over(control, *words, tty="-T"):
    """A call that goes over the connection or not at all. A view has a terminal over there, "-tt": its program hears of the end by a
    hang-up. One without a terminal hears nothing, with any ssh."""
    return ["ssh", "-F", str(config), tty, "-o", "ControlMaster=no", "-o", "ProxyCommand=false", "-o", f"ControlPath={control}", "--", "far", *words]


def logins():
    return (root / "sshd.log").read_text().count("Accepted publickey")


def keeper(control, host="far", **more):
    return subprocess.Popen([KOVAN, "internal-machines", "keep", str(control), host], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, env=env, text=True, **more)


def nothing_left(control):
    if not until(lambda: not running(str(control)) and not running("sleep", MARK) and not os.path.exists(control), 8):
        fail("left behind:", running(str(control)), running("sleep", MARK), os.path.exists(control))


try:
    if not until(connects, 10) or server.poll() is not None:
        fail("the sshd of this test did not start")

    # It stands, and calls go over it without a login of their own.
    one = root / "c1"
    kept = keeper(one)
    if kept.stdout.readline() != "open\n":
        fail("it did not open:", kept.stderr.read())
    before = logins()
    for _ in range(5):
        done = subprocess.run(over(one, "echo", "there"), capture_output=True, text=True, timeout=20)
        if done.stdout != "there\n":
            fail("a call over it:", done)
    if logins() != before or before != 1:
        fail("logins:", before, logins())
    print("PASS  one login, and five calls over it")

    # Whoever holds it lets go, while somebody still works over it.
    view = subprocess.Popen(over(one, "sleep", MARK, tty="-tt"), stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if not until(lambda: len(running("sleep", MARK)) >= 2):
        fail("the view did not begin")
    kept.stdin.close()
    if kept.wait(8) != 0:
        fail("the end of its holder is no fault:", kept.returncode, kept.stderr.read())
    view.wait(8)
    nothing_left(one)
    print("PASS  its holder lets go with a view open: nothing is left, here or there")

    # Its holder is killed, and cannot say anything.
    two = root / "c2"
    code = "import subprocess, sys, time\np = subprocess.Popen(sys.argv[1:], stdin=subprocess.PIPE)\ntime.sleep(600)\n"
    holder = subprocess.Popen([sys.executable, "-c", code, KOVAN, "internal-machines", "keep", str(two), "far"], stdout=subprocess.PIPE,
                              env=env, text=True)
    if holder.stdout.readline() != "open\n":
        fail("the second did not open")
    view = subprocess.Popen(over(two, "sleep", MARK, tty="-tt"), stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if not until(lambda: len(running("sleep", MARK)) >= 2):
        fail("the second view did not begin")
    holder.send_signal(signal.SIGKILL)
    holder.wait(8)
    view.wait(12)
    nothing_left(two)
    print("PASS  its holder is killed with a view open: nothing is left, here or there")

    # The desk and the keeper are killed in one stroke, with a view open. Only the system can end ssh then, and macOS does not.
    if sys.platform == "linux":
        both = root / "c8"
        kept = keeper(both)
        if kept.stdout.readline() != "open\n":
            fail("the one for both did not open")
        view = subprocess.Popen(over(both, "sleep", MARK, tty="-tt"), stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if not until(lambda: len(running("sleep", MARK)) >= 2):
            fail("the view for both did not begin")
        kept.kill()
        kept.wait(8)
        view.wait(12)
        # The keeper would have taken the name of the socket away. Nobody answers behind it any more.
        if not until(lambda: not running(str(both)) and not running("sleep", MARK), 8):
            fail("left behind both:", running(str(both)), running("sleep", MARK))
        print("PASS  desk and keeper are killed in one stroke: no ssh is left")

    # The program of a view: over the connection where it stands, and by a login of its own where it does not. ssh is started once.
    far = root / "there" / "kovan"
    far.parent.mkdir()
    far.write_text('#!/bin/sh\n[ -t 0 ] && echo "view $*"\nread key\necho "got $key"\n')
    far.chmod(0o700)
    # The same CLI that reads the route supplies its defaults and encodes the
    # private pane's pin. Only the test SSH endpoint sees the join requests.
    (root / "far.toml").write_text(f'[[machine]]\nname="Far"\nssh="far"\nprogram={json.dumps(str(far))}\ninput=true\n')
    checked = subprocess.check_output(["kovan", "machines", "far.toml", "--config", "--json"],
                                      executable=KOVAN, cwd=root, env=env)
    route, = json.loads(checked)["machines"]
    if route["ssh"] != ["far"] or route["program"] != str(far) or not route["input"]:
        fail("unexpected route")
    (root / "local.toml").write_text(f'[[machine]]\nname="Local"\nsocket={json.dumps(str(root / "source"))}\n')
    subprocess.run(["tmux", "-S", "./source", "-f", "/dev/null", "new-session", "-d", "-s", "pin", "/bin/cat"],
                   cwd=root, env=env, check=True)
    try:
        rows = subprocess.check_output(["kovan", "machines", "local.toml", "--json"],
                                       executable=KOVAN, cwd=root, env=env)
        pane, = json.loads(rows)["machines"][0]["panes"]
        machine, pin = pane["target"].split("/", 1)
        if machine != "Local" or not pin:
            fail("missing local target")
    finally:
        subprocess.run(["tmux", "-S", "./source", "kill-session", "-t", "=pin"], cwd=root, env=env, check=True)

    def start_view(terminal, control=None):
        args = [KOVAN, "internal-machines", "join-routes", json.dumps(route), pin, "0"]
        if control is not None:
            args.append(str(control))
        return subprocess.Popen(args, stdin=terminal, stdout=terminal, stderr=terminal, env=env, start_new_session=True)

    def join(control):
        here, there = pty.openpty()
        shown, before = b"", logins()
        client = start_view(there, control)
        os.close(there)
        os.write(here, b"k\n")
        end = time.monotonic() + 15
        while time.monotonic() < end and select.select([here], [], [], max(0, end - time.monotonic()))[0]:
            try:
                part = os.read(here, 4096)
            except OSError:
                break
            if not part:
                break
            shown += part
        client.wait(5)
        os.close(here)
        shown = shown.decode(errors="replace")
        if f"machine-join {pin} --interactive" not in shown or shown.count("got k") != 1:
            fail("the view:", shown)
        return logins() - before

    seven = root / "c7"
    kept = keeper(seven)
    if kept.stdout.readline() != "open\n":
        fail("the one for the view did not open")
    if join(seven) != 0:
        fail("a view made a login beside the connection")
    kept.stdin.close()
    kept.wait(8)
    nothing_left(seven)
    if join(seven) != 1:
        fail("a view without a connection makes one login")
    print("PASS  a view goes over it, and alone when it has gone")

    # Somebody types on before the other computer is there. Enter has to arrive as Enter, for an agent takes a line end for a new line.
    far.write_text(f'#!/bin/sh\nsleep 0.3\nhead -c 9 > {root}/typed\n')
    here, there = pty.openpty()
    client = start_view(there)
    if not until(lambda: not termios.tcgetattr(there)[0] & termios.ICRNL, 5):
        fail("the client leaves the terminal as it was")
    os.close(there)
    os.write(here, b"hj\x7fi\r\x16\x13\n!")      # what somebody types: letters, Backspace, Enter, Ctrl+V, Ctrl+S, Ctrl+J
    end = time.monotonic() + 15
    shown = b""
    while time.monotonic() < end and client.poll() is None:
        if select.select([here], [], [], 0.1)[0]:
            try:
                shown += os.read(here, 4096)
            except OSError:
                break
    client.wait(5)
    os.close(here)
    typed = (root / "typed").read_bytes() if (root / "typed").exists() else b""
    if typed != b"hj\x7fi\r\x16\x13\n!" or b"hj" in shown:
        fail("typed before the other computer was there:", typed, shown)
    print("PASS  what is typed before the other computer is there arrives as it was typed")

    # A newer one stands. This one takes no new call, the view that is open goes on, and it ends with that view.
    old = root / "c5"
    kept = keeper(old)
    if kept.stdout.readline() != "open\n":
        fail("the old one did not open")
    view = subprocess.Popen(over(old, "while read l; do echo got $l; done"), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.DEVNULL, text=True)
    view.stdin.write("one\n")
    view.stdin.flush()
    if view.stdout.readline() != "got one\n":
        fail("the view over the old one")
    kept.stdin.write("r")
    kept.stdin.flush()
    if not until(lambda: not old.exists()):
        fail("a retired one still has its socket")
    if subprocess.run(over(old, "echo", "there"), capture_output=True, timeout=20).returncode == 0:
        fail("a retired one takes a new call")
    time.sleep(1)
    view.stdin.write("two\n")
    view.stdin.flush()
    if view.stdout.readline() != "got two\n" or kept.poll() is not None:
        fail("the view has gone with its socket")
    view.stdin.close()
    if kept.wait(8) != 0:
        fail("a retired one ends well:", kept.returncode)
    nothing_left(old)
    print("PASS  a retired one takes no new call and ends with its last view")

    # The line is cut from over there. The keeper says so by its code, and takes the socket away.
    three = root / "c3"
    kept = keeper(three)
    if kept.stdout.readline() != "open\n":
        fail("the third did not open")
    subprocess.run(over(three, "kill", "-9", "$PPID"), capture_output=True, timeout=20)
    if kept.wait(8) == 0:
        fail("a connection that was cut is no good end")
    nothing_left(three)
    print("PASS  a connection that is cut ends its keeper with a fault")

    four = root / "c4"
    kept = keeper(four, "refused")
    said = kept.stdout.read()      # and its holder still holds it
    if said or kept.wait(20) == 0:
        fail("a refused login:", said, kept.returncode)
    nothing_left(four)
    print("PASS  a refused login opens nothing")

    # Where none can be kept the desk is slower, and nothing on its screen says why. The check-up does, and makes nothing.
    name = "TMPDIR" if sys.platform == "darwin" else "XDG_RUNTIME_DIR"
    good, odd = root / "run", root / "run it"
    good.mkdir(mode=0o700)
    odd.mkdir(mode=0o700)

    def connection(value):
        here = {k: v for k, v in env.items() if k != name} | ({name: str(value)} if value else {})
        said = json.loads(subprocess.run([KOVAN, "doctor", "--json"], env=here, capture_output=True, text=True, timeout=20).stdout)
        return next(c["status"] for c in said["checks"] if c["id"] == "connection")

    said = [connection(good), connection(odd), connection(root / "gone")] + ([connection(None)] if sys.platform == "linux" else [])
    if said != ["pass"] + ["info"] * (len(said) - 1) or list(good.iterdir()) or list(odd.iterdir()):
        fail("the check-up:", said, list(good.iterdir()), list(odd.iterdir()))
    print("PASS  the check-up says where no connection can be kept")
finally:
    server.terminate()
    server.wait(5)
