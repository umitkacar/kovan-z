//! The keeper: one small process between the desk and the connection to another computer.
//! It holds `ssh` with a control socket and `cat` at the far end. Its own input is a pipe that only the desk holds, so it hears of
//! every end of the desk, also of one by KILL. ssh alone does not: with a view open over it, it would live on and take new calls.
use super::ssh_config;
use crate::mux::hook::slept;
use rustix::process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions};
use std::{
    ffi::OsString,
    fs,
    io::{self, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};
use wait_timeout::ChildExt;

/// What the keeper says to the desk when the connection stands, from end to end.
pub(super) const OPEN: &str = "open\n";
/// What the desk says when a newer connection stands: take no new call, and end with the last view that is open.
pub(super) const RETIRE: &[u8] = b"r";
/// How long a login may take. Over a computer in between it was 6 to 9 s, which is no fault.
const LOGIN: Duration = Duration::from_secs(15);
/// How often one looks whether the computer has slept, and whether a retired connection has ended with its last view.
const LOOK: Duration = Duration::from_millis(500);
/// So many milliseconds may the two clocks part before it was a sleep.
const SLEPT: u64 = 2000;
/// How long each step of the end may take.
const END: Duration = Duration::from_secs(1);
/// The system gives the longest name of a socket, 108 on Linux and 104 on a Mac with the zero at its end, and ssh adds 17
/// characters while it makes one.
const LONGEST: usize = if cfg!(target_os = "macos") { 104 } else { 108 } - 1 - 17;

/// The person's own ssh file is made for somebody at a prompt. What it may open there is closed for a connection that nobody looks
/// at. The same words as in the window.
const SAFE: [&str; 16] = [
    "BatchMode=yes",
    "StrictHostKeyChecking=yes",
    "UpdateHostKeys=no",
    "LogLevel=ERROR",
    "ClearAllForwardings=yes",
    "ForwardAgent=no",
    "ForwardX11=no",
    "Tunnel=no",
    "GSSAPIDelegateCredentials=no",
    "PermitLocalCommand=no",
    "RemoteCommand=none",
    "SessionType=default",
    "ForkAfterAuthentication=no",
    "StdinNull=no",
    "ServerAliveInterval=2",
    "ServerAliveCountMax=2",
];

/// ssh as the person has it, with the options above and the socket at `control`.
pub(super) fn ssh(control: &Path) -> io::Result<Command> {
    let mut command = crate::tools::command("ssh")?;
    command.env_remove("TMUX").env_remove("TMUX_PANE");
    if let Some(config) = ssh_config()? {
        command.arg("-F").arg(config);
    }
    for option in SAFE {
        command.args(["-o", option]);
    }
    let mut path = OsString::from("ControlPath=");
    path.push(control);
    command.arg("-o").arg(path);
    Ok(command)
}

/// The folder for the sockets, which is their whole lock: whoever can open one runs any program over there. None where it cannot
/// be one that this person alone can enter. Then no connection is kept.
pub(super) fn folder() -> Option<PathBuf> {
    ours(&place()?)
}

fn place() -> Option<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        std::env::temp_dir()
    } else {
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?)
    };
    Some(base.join("kovan-ssh"))
}

/// Whether there is a place for the sockets at all. For `kovan doctor`, which makes nothing: the folder may be missing yet.
pub(super) fn has_place() -> bool {
    place().is_some_and(|folder| {
        folder.is_absolute()
            && folder.parent().is_some_and(Path::is_dir)
            && (fs::symlink_metadata(&folder).is_err() || ours(&folder).is_some())
            && socket(&folder).is_some()
    })
}

fn ours(folder: &Path) -> Option<PathBuf> {
    if !folder.is_absolute() {
        return None;
    }
    match fs::DirBuilder::new().mode(0o700).create(folder) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return None,
        _ => {}
    }
    // One that is there already can be a link, or belong to somebody else.
    let there = fs::symlink_metadata(folder).ok()?;
    let mine = there.uid() == rustix::process::geteuid().as_raw();
    (there.is_dir() && mine && there.permissions().mode() & 0o077 == 0).then(|| folder.to_owned())
}

/// A name that nobody can guess, in that folder. None when the whole would be too long for a socket, or when ssh would read it in
/// another way: a space, a quote, or one of its own `%h`.
pub(super) fn socket(folder: &Path) -> Option<PathBuf> {
    let path = folder.join(chance().ok()?);
    let name = path.as_os_str().as_bytes();
    let plain = |byte: &u8| byte.is_ascii_alphanumeric() || b"/._-+".contains(byte);
    (name.len() <= LONGEST && name.iter().all(plain)).then_some(path)
}

enum Event {
    /// What we sent has come back: it stands from end to end.
    Stands,
    /// ssh has nothing more to say.
    Gone,
    /// The desk has another one now.
    Retired,
    /// The desk has let go of us, or has gone itself.
    Left,
}

/// `kovan internal-machines keep SOCKET HOST`. Says "open" once, and ends when the desk or the connection does.
pub(super) fn run(control: &str, host: &str) -> io::Result<()> {
    let control = Path::new(control);
    if !control.is_absolute() || host.is_empty() || host.starts_with('-') {
        return Err(io::Error::other("expected a socket and a host"));
    }
    let mut command = ssh(control)?;
    // The one end that we cannot see to ourselves: we and the desk by force in one stroke. With a view open ssh would live on then, and
    // take new calls. Linux ends it for us, with the THREAD that starts it: that has to stay the first one, which lives as long as we do.
    crate::mux::snapshot::follow::goes_with_us(&mut command);
    let mut child = command
        .args(["-T", "-o", "ControlMaster=yes", "-o", "ControlPersist=no"])
        .args(["-o", &format!("ConnectTimeout={}", LOGIN.as_secs())])
        .args(["--", host, "cat"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // With its ProxyCommand and whatever else it starts, so that all of it ends together.
        .process_group(0)
        .spawn()?;
    let result = watch(&mut child, || quiet(control, "stop", host));
    end(&mut child, control, host);
    result
}

/// `stop` closes the socket. By measure (OpenSSH 9.6) a view that is open goes on then, a new call is refused, and ssh ends by itself with
/// the last of them.
///
/// Behind a sleep of this computer nobody knows whether the other end is still there, and a key into it would be lost. So then it ends,
/// with all that goes over it, before a person has typed.
fn watch(child: &mut Child, stop: impl Fn()) -> io::Result<()> {
    let before = slept();
    let has_slept = || slept().saturating_sub(before) > SLEPT;
    let (tell, hear) = mpsc::channel();
    let mut far = child.stdin.take().expect("piped");
    let mut from = child.stdout.take().expect("piped");
    // A login script over there can print anything, so the word is one of this moment.
    let word = format!("kovan-{}-{}\n", std::process::id(), chance()?);
    far.write_all(word.as_bytes())?;
    let answers = tell.clone();
    thread::spawn(move || {
        let (mut heard, mut part, mut stands) = (Vec::new(), [0; 512], false);
        while let Ok(n @ 1..) = from.read(&mut part) {
            if stands {
                continue;
            }
            heard.extend_from_slice(&part[..n]);
            if heard.windows(word.len()).any(|w| w == word.as_bytes()) {
                stands = true;
                heard.clear();
                let _ = answers.send(Event::Stands);
            } else if heard.len() > 4096 {
                heard.drain(..heard.len() - 4096);
            }
        }
        let _ = answers.send(Event::Gone);
    });
    thread::spawn(move || {
        let (mut desk, mut part) = (io::stdin().lock(), [0; 16]);
        while let Ok(n @ 1..) = desk.read(&mut part) {
            if part[..n].contains(&RETIRE[0]) {
                let _ = tell.send(Event::Retired);
            }
        }
        // An end, or an error: both say that it has gone.
        let _ = tell.send(Event::Left);
    });
    let lost = || io::Error::new(io::ErrorKind::NotConnected, "the connection has ended");
    match hear.recv_timeout(LOGIN) {
        Ok(Event::Stands) => {}
        Ok(Event::Left | Event::Retired) => return Ok(()),
        Ok(Event::Gone) | Err(RecvTimeoutError::Disconnected) => return Err(lost()),
        Err(RecvTimeoutError::Timeout) => {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the login took too long",
            ))
        }
    }
    let mut out = io::stdout().lock();
    out.write_all(OPEN.as_bytes())?;
    out.flush()?;
    drop(out);
    loop {
        match hear.recv_timeout(LOOK) {
            Ok(Event::Left) => return Ok(()),
            Ok(Event::Retired) => break,
            Err(RecvTimeoutError::Timeout) if !has_slept() => {}
            _ => return Err(lost()),
        }
    }
    stop();
    // With this `cat` ends over there, and ssh stays for the views alone. It may have nothing more to say then, and that is not its
    // end: only its process tells that.
    drop(far);
    let pid = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
    while !pid.is_none_or(has_ended) {
        if matches!(hear.recv_timeout(LOOK), Ok(Event::Left)) || has_slept() {
            break;
        }
    }
    Ok(())
}

/// Sixteen signs that nobody can guess.
fn chance() -> io::Result<String> {
    let mut random = [0; 8];
    fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    Ok(random.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// A word to the ssh that holds the socket, and no longer than a moment.
pub(super) fn quiet(control: &Path, word: &str, host: &str) {
    let asked = ssh(control).and_then(|mut command| {
        command
            .args(["-O", word, "--", host])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    });
    if let Ok(mut asked) = asked {
        if matches!(asked.wait_timeout(END), Ok(None)) {
            let _ = asked.kill();
            let _ = asked.wait();
        }
    }
}

/// Whether it has ended. It is not collected by this, so its number, and that of its group, stay its own.
fn has_ended(pid: Pid) -> bool {
    let look = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    !matches!(waitid(WaitId::Pid(pid), look), Ok(None))
}

/// First by its own word, which also ends the views and the ports that go over it. Then its whole group, by force: ssh may have left
/// somebody there. It is collected last.
fn end(child: &mut Child, control: &Path, host: &str) {
    let Some(pid) = i32::try_from(child.id()).ok().and_then(Pid::from_raw) else {
        return;
    };
    if !has_ended(pid) {
        quiet(control, "exit", host);
        let begun = Instant::now();
        while !has_ended(pid) && begun.elapsed() < END {
            thread::sleep(Duration::from_millis(10));
        }
    }
    let _ = kill_process_group(pid, Signal::KILL);
    let _ = child.wait();
    let _ = fs::remove_file(control);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kovan-keep-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        dir
    }

    #[test]
    fn only_a_folder_that_nobody_else_can_enter_takes_a_socket() {
        let dir = scratch("folder");
        let place = dir.join("a");
        assert_eq!(ours(&place), Some(place.clone()));
        // It is there already, and still ours.
        assert_eq!(ours(&place), Some(place.clone()));
        fs::set_permissions(&place, fs::Permissions::from_mode(0o750)).unwrap();
        assert_eq!(ours(&place), None);
        fs::set_permissions(&place, fs::Permissions::from_mode(0o700)).unwrap();
        let link = dir.join("link");
        symlink(&place, &link).unwrap();
        assert_eq!(ours(&link), None);
        fs::write(dir.join("file"), "").unwrap();
        assert_eq!(ours(&dir.join("file")), None);
        assert_eq!(ours(Path::new("a/b")), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_socket_has_another_name_each_time_and_is_never_too_long() {
        let short = Path::new("/run/user/1000/kovan-ssh");
        let (one, two) = (socket(short).unwrap(), socket(short).unwrap());
        assert_ne!(one, two);
        assert_eq!(one.parent(), Some(short));
        let room = LONGEST - 17;
        let fits = format!("/{}", "a".repeat(room - 1));
        assert!(socket(Path::new(&fits)).is_some());
        assert!(socket(Path::new(&format!("{fits}a"))).is_none());
        for other in ["/run/a b", "/run/%h", "/run/${HOME}", "/run/\"a", "/run/~a"] {
            assert!(socket(Path::new(other)).is_none(), "{other}");
        }
    }
}
