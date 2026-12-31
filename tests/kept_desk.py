#!/usr/bin/env python3
"""A desk that reads another computer logs in once and then keeps the connection. Run from the project root.

The real ssh, an sshd of this test, and the log of that sshd as the witness: it counts the logins. KOVAN_BIN names the program. Without an
sshd it is SKIP.
"""
import os
import pathlib
import shlex
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time

KOVAN = os.path.abspath(os.environ.get("KOVAN_BIN", "target/debug/kovan"))
CORE = os.path.join(os.path.dirname(KOVAN), "core", "tmux")
TMUX = CORE if os.path.exists(CORE) else shutil.which("tmux")
SSHD = "/usr/sbin/sshd"
if not os.path.exists(SSHD) or not shutil.which("ssh-keygen") or not TMUX:
    print("SKIP  no sshd or no tmux on this computer")
    sys.exit(0)

# KOVAN keeps no connection where the name of its socket would be too long, and the folder that macOS gives is.
parent = os.path.realpath(os.environ.get("TMPDIR") or "/tmp")
root = pathlib.Path(tempfile.mkdtemp(prefix="kv-kd-", dir=parent if len(parent) <= 36 else "/tmp")).resolve()
os.chmod(root, 0o700)
(root / "run").mkdir(mode=0o700)
(root / "stand").mkdir()


def fail(*words):
    print("kept_desk:", *words, file=sys.stderr)
    if (root / "log").exists():
        print((root / "log").read_text()[-3000:], file=sys.stderr)
    sys.exit(1)


def until(what, seconds=10.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if what():
            return True
        time.sleep(0.1)
    return False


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
""")
user = subprocess.run(["id", "-un"], capture_output=True, text=True, check=True).stdout.strip()
base = f"""  HostName 127.0.0.1
  Port {port}
  HostKeyAlias test
  User {user}
  IdentitiesOnly yes
  IdentityAgent none
  IdentityFile {root}/user
  UserKnownHostsFile {root}/known
  GlobalKnownHostsFile none
"""
(root / "ssh_config").write_text(f"Host far\n{base}Host no\n{base}Host shared\n{base}  ControlMaster auto\n  ControlPath {root}/own\n  ControlPersist no\n"
                                 f"Host touch touch2\n{base}  IdentityFile {root}/card\n")
# No such key is on this computer: a public half that says what it is, beside a private one that ssh passes over.
(root / "card.pub").write_text("sk-ssh-ed25519@openssh.com AAAAGnNrLXNzaC1lZDI1NTE5QG9wZW5zc2guY29t test\n")
(root / "card").write_text("")
(root / "card").chmod(0o600)
# The test endpoint records each reading and returns the real private server's inventory.
far = root / "there" / "kovan"
far.parent.mkdir()
inventory = shlex.join([KOVAN, "-S", str(root / "t"), "machine-inventory"])
far.write_text(f'#!/bin/sh\necho read >> {shlex.quote(str(root / "reads"))}\nexec {inventory}\n')
far.chmod(0o700)
env = dict(os.environ, KOVAN_SSH_CONFIG=str(root / "ssh_config"), HOME=str(root), XDG_RUNTIME_DIR=str(root / "run"),
           TMPDIR=str(root / "run"), TMUX_TMPDIR=str(root / "run"), TERM="xterm-256color", LANG="C.UTF-8", KOVAN_LANG="en")
for name in ("TMUX", "TMUX_PANE", "SSH_AUTH_SOCK"):
    env.pop(name, None)
os.chdir(root / "stand")
server = subprocess.Popen([SSHD, "-D", "-e", "-f", str(root / "sshd_config")], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                          stderr=open(root / "log", "w"))


def tmux(*words):
    return subprocess.run([TMUX, "-S", str(root / "t"), "-f", "/dev/null", *words], capture_output=True, text=True, env=env, timeout=20)


def connects():
    with socket.socket() as s:
        return s.connect_ex(("127.0.0.1", port)) == 0


def logins():
    return (root / "log").read_text().count("Accepted publickey")


def reads():
    return (root / "reads").read_text().count("read") if (root / "reads").exists() else 0


def sockets():
    return [p for p in (root / "run").rglob("*") if p.is_socket() and p.parent.name == "kovan-ssh"]


def one_socket(other=None, seconds=20.0):
    """The one socket that stands, and not `other`. Asked once each time: an old one goes and a new one comes while we look."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        found = sockets()
        if len(found) == 1 and found[0] != other:
            return found[0]
        time.sleep(0.1)
    fail("not one connection:", found, "beside", other)


def ours():
    rows = subprocess.run(["ps", "-axo", "pid=,args="], capture_output=True, text=True).stdout.splitlines()
    return [int(r.split()[0]) for r in rows if str(root) in r and ("internal-machines keep" in r or "ControlPath=" in r)]


def desk(host, more=""):
    (root / "reads").unlink(missing_ok=True)
    (root / "machines.toml").write_text(f'[[machine]]\nname="Far"\nssh="{host}"\nprogram="{far}"\n{more}')
    made = tmux("new-session", "-d", "-s", host, "-x", "120", "-y", "30", "/usr/bin/env", "-u", "TMUX", "-u", "TMUX_PANE", KOVAN, "desk", "--machines", str(root / "machines.toml"))
    if made.returncode:
        fail("no desk:", made.stderr)
    if not until(lambda: reads() >= 1):
        fail("the desk does not read:", tmux("capture-pane", "-p", "-t", f"={host}:").stdout)
    return int(tmux("display-message", "-p", "-t", f"={host}:", "#{pane_pid}").stdout)


try:
    if not until(connects) or server.poll() is not None:
        fail("the sshd of this test did not start")
    # A tmux whose last session ends says no to the next one while it closes. This session keeps it.
    tmux("new-session", "-d", "-s", "hold", "sleep", "600")
    pid = desk("far")
    if not until(lambda: len(sockets()) == 1):
        fail("no connection is kept", sockets())
    if not until(lambda: reads() >= 6, 25):
        fail("too few readings", reads())
    # The first reading, and the connection behind it. A second reading can come before that one stands.
    if not 2 <= logins() <= 3:
        fail("logins:", logins(), "readings:", reads())
    print(f"PASS  {reads()} readings with {logins()} logins")

    # The connection is cut. The readings go on, and a new one is opened behind them.
    before, had, old = logins(), reads(), one_socket()
    keeper = next(p for p in ours() if "internal-machines keep" in subprocess.run(["ps", "-o", "args=", "-p", str(p)], capture_output=True, text=True).stdout)
    children = subprocess.run(["ps", "-axo", "pid=,ppid="], capture_output=True, text=True).stdout.split("\n")
    for row in children:
        if row.split()[1:] == [str(keeper)]:
            os.kill(int(row.split()[0]), signal.SIGKILL)
    if not until(lambda: any(one != old for one in sockets()) and reads() >= had + 4, 25):
        fail("behind the cut:", sockets(), reads() - had)
    if logins() - before > 3:
        fail("logins behind the cut:", logins() - before)
    print("PASS  a connection that was cut is opened anew, and the readings go on")

    # The keeper is killed, and cannot end its ssh. The desk does it. A view holds it, else it would end by itself.
    held = one_socket(old)
    view = subprocess.Popen(["ssh", "-F", str(root / "ssh_config"), "-T", "-o", "ControlMaster=no", "-o", "ProxyCommand=false", "-o",
                             f"ControlPath={held}", "--", "far", "sleep", "60"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1)
    rows = subprocess.run(["ps", "-axo", "pid=,args="], capture_output=True, text=True).stdout.splitlines()
    os.kill(next(int(r.split()[0]) for r in rows if "internal-machines keep" in r and str(held) in r), signal.SIGKILL)
    if not until(lambda: not held.exists() and view.poll() is not None):
        fail("an ssh whose keeper was killed lives on")
    if not until(lambda: len(sockets()) == 1, 20):
        fail("no new one behind a killed keeper")
    print("PASS  a keeper that is killed leaves no ssh either")

    # The desk is killed. Nothing of it is left.
    os.kill(pid, signal.SIGKILL)
    if not until(lambda: not ours() and not sockets()):
        fail("left behind:", ours(), sockets())
    print("PASS  a desk that is killed leaves no ssh and no socket")

    # Who shares connections in a way of their own keeps it.
    pid = desk("shared")
    if not until(lambda: reads() >= 4, 25):
        fail("too few readings", reads())
    if sockets():
        fail("a connection beside the one of the person", sockets())
    os.kill(pid, signal.SIGTERM)
    print("PASS  who has a ControlMaster of their own gets none of ours")

    # keep = false says no. So does a key that can want a touch, and there keep = true says yes.
    def kept(host, more, what):
        pid = desk(host, more)
        if not until(lambda: reads() >= 3, 25):
            fail("too few readings", reads())
        if len(sockets()) != what:
            fail(host, more, "sockets:", sockets())
        os.kill(pid, signal.SIGKILL)
        if not until(lambda: not sockets() and not ours()):
            fail("left behind:", ours(), sockets())

    kept("no", "keep=false\n", 0)
    kept("touch", "", 0)
    kept("touch2", "keep=true\n", 1)
    print("PASS  keep = false says no, and a key that wants a touch needs keep = true")
finally:
    for name in tmux("list-sessions", "-F", "#{session_id}").stdout.split():
        tmux("kill-session", "-t", name)
    server.terminate()
    server.wait(5)
