//! An open terminal of a server that belongs to somebody, for as long as they let us type there.
//!
//! Who opens such a terminal asks for the right first, and then tmux's own client has it. tmux knows nothing of our files, so KOVAN stays beside
//! it: the client is our child in the same terminal, and once a second we read whether the right still stands. At a clear no we end that child and
//! nothing else, no other terminal, no session and no server. We read and write nothing in the terminal meanwhile.
//!
//! The looks have a thread of their own. A folder on a disk that does not answer can hold one up for ever, and whoever leaves the terminal then
//! must not wait for it.
use super::typed::Typed;
use crate::i18n::{Lang, Msg};
use rustix::{
    fs::{fstat, OFlags},
    process::{kill_process, waitpid, Pid, Signal, WaitOptions, WaitStatus},
    termios::{self, OptionalActions, Termios},
};
use signal_hook::consts::{SIGCHLD, SIGHUP, SIGINT, SIGQUIT, SIGTERM};
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    os::{fd::AsFd, unix::net::UnixStream},
    path::Path,
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{channel, sync_channel, Receiver, RecvTimeoutError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

/// Between two looks.
const EACH: Duration = Duration::from_secs(1);
/// So many looks in a row find no file, or none that is valid, before that is a no: an editor lays the new file down behind the old one.
const LOOKS: u32 = 3;
/// So long the client may take to give the terminal back when it is told to. One that is halted never does, and tmux goes on reading its keys.
const GOES: Duration = Duration::from_secs(1);
/// How long a sentence stands on the right side of a desk that takes the pane away behind it.
const READ: Duration = Duration::from_secs(30);

/// For the child: somebody watches, so it goes on as the client itself. An older KOVAN does not know the word and does the same.
const CHILD: &str = "KOVAN_ATTACH_WATCHED";
/// For the watcher: the desk that has started it knows that a KOVAN stands between its pane and the client, and nobody is behind us there.
pub(super) const DESK: &str = "KOVAN_ATTACH_DESK";

/// What one look says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Right {
    Good,
    /// A valid file that does not give it.
    Gone,
    /// No file, or one that would open no door: a no when it stays so.
    Unclear,
    /// Nobody has said anything: the disk does not answer.
    Unknown,
}

/// What the reader of a file has to say for a look, when it brings nothing.
pub(super) fn unread(why: &io::Error, file: &Path) -> Right {
    use io::ErrorKind::{NotADirectory, NotFound, PermissionDenied};
    match why.kind() {
        // Our own words: not private, too long, not valid.
        _ if why.raw_os_error().is_none() => Right::Unclear,
        NotFound | NotADirectory => Right::Unclear,
        // It is there, and nobody may read it. A folder that cannot be entered says nothing of the file.
        PermissionDenied if file.symlink_metadata().is_ok() => Right::Unclear,
        _ => Right::Unknown,
    }
}

/// Counts the looks.
#[derive(Default)]
struct Looks(u32);

impl Looks {
    /// Whether this one is the end.
    fn end(&mut self, right: Right) -> bool {
        match right {
            Right::Good => self.0 = 0,
            Right::Gone => return true,
            Right::Unclear => self.0 += 1,
            Right::Unknown => (),
        }
        self.0 >= LOOKS
    }
}

/// Whether we are the child of a watcher.
pub(super) fn is_watched() -> bool {
    env::var_os(CHILD).is_some()
}

/// Becomes the client. For the child alone, and only while its watcher is there. Linux ends it when that one is ended hard, for nobody would look any
/// more; macOS has no such word.
pub(super) fn become_client(mut client: Command) -> io::Error {
    use std::os::unix::process::CommandExt;
    #[cfg(target_os = "linux")]
    if let Err(why) = rustix::process::set_parent_process_death_signal(Some(Signal::TERM)) {
        return why.into();
    }
    // It can have gone before that was said. Then somebody else is our parent by now.
    let watcher = rustix::process::getppid().map(|pid| pid.as_raw_nonzero().get().to_string());
    if watcher != env::var(CHILD).ok() {
        return io::Error::other("nobody watches over this terminal");
    }
    client.env_remove(CHILD).env_remove(DESK).exec()
}

/// Starts this very command once more as a child that becomes the client, and ends with it. `right` gets the PID of the client.
pub(super) fn watch(right: impl FnMut(u32) -> Right + Send + 'static) -> io::Result<()> {
    if opened_by_an_older_desk() {
        return say_and_wait(Msg::DeskOlder);
    }
    let saved = termios::tcgetattr(io::stdin()).ok();
    let (mut wake, bell) = UnixStream::pair()?;
    let told = Arc::new(AtomicUsize::new(0));
    for signal in [SIGTERM, SIGHUP] {
        signal_hook::flag::register_usize(signal, Arc::clone(&told), signal as usize)?;
    }
    // The client decides what they mean. Without a hand on them they would end us and leave it alone in the terminal.
    for signal in [SIGINT, SIGQUIT] {
        signal_hook::flag::register(signal, Arc::default())?;
    }
    for signal in [SIGCHLD, SIGTERM, SIGHUP] {
        signal_hook::low_level::pipe::register(signal, bell.try_clone()?)?;
    }
    let mut client = Command::new(crate::companion::program()?);
    client
        .args(env::args_os().skip(1))
        .env(CHILD, std::process::id().to_string());
    if let Some((keys, screen)) = opened_once_more() {
        client.stdin(keys).stdout(screen);
    }
    let child = Client(Pid::from_child(&client.spawn()?));
    // The second opening is the client's alone.
    drop(client);
    let gone = Arc::new(AtomicBool::new(false));
    let look = looks(child.0, right, Arc::clone(&gone), bell)?;

    let mut byte = [0; 64];
    let status = loop {
        if let Some(status) = child.state()? {
            let stop = status.stopping_signal();
            // tmux's Ctrl+Z has given the terminal back and halted the client. The shell waits for us, so we halt too. When somebody goes on
            // with fg it goes to both, and the right is looked at before anything else. One that is halted from outside is no such thing: tmux
            // goes on reading its keys.
            if stop == Some(Signal::TSTP.as_raw()) {
                let _ = kill_process(rustix::process::getpid(), Signal::TSTP);
                let _ = look.send(());
            } else if stop.is_none() {
                break status;
            }
            continue;
        }
        if gone.load(Ordering::Acquire) {
            child.end(&mut wake)?;
            give_back(saved.as_ref());
            std::process::exit(1);
        }
        if told.swap(0, Ordering::AcqRel) != 0 {
            break child.end(&mut wake)?;
        }
        // Every signal that counts and a clear no write here. A read that is interrupted looks again.
        match wake.read(&mut byte) {
            Err(why) if why.kind() != io::ErrorKind::Interrupted => return Err(why),
            _ => (),
        }
    };
    if let Some(signal) = status.terminating_signal() {
        let _ = signal_hook::low_level::emulate_default_handler(signal);
        std::process::exit(128 + signal);
    }
    match status.exit_status() {
        Some(0) => Ok(()),
        code => std::process::exit(code.unwrap_or(1)),
    }
}

/// This very terminal, opened once more for the client alone: what it reads from, and what it writes to.
///
/// The server of tmux gets the opening that its client has, and reads there without waiting (`O_NONBLOCK`). That flag belongs to the opening and not
/// to the terminal. In one that is shared with us and with the shell behind us a program that only reads ends at once, as long as the flag is there;
/// and a shell takes it away, as it always does. When tmux stood still meanwhile, its server waits at its next read for ever, with every session that
/// it has (seen on a Mac, with tmux alone as well). So each has its own. Where the terminal cannot be opened by its name, it is as with tmux alone.
fn opened_once_more() -> Option<(File, File)> {
    let keys = this_terminal()?;
    let device = |of: rustix::io::Result<rustix::fs::Stat>| of.ok().map(|stat| stat.st_rdev);
    let whole =
        termios::isatty(io::stdout()) && device(fstat(io::stdout())) == device(fstat(&keys));
    let screen = keys.try_clone().ok()?;
    whole.then_some((keys, screen))
}

/// A new opening of the terminal that we read from, by its name. It does not become ours by that, and it is looked at whether it is the same one.
fn this_terminal() -> Option<File> {
    use std::os::unix::{ffi::OsStrExt, fs::OpenOptionsExt};
    let name = termios::ttyname(io::stdin(), Vec::new()).ok()?;
    let new = File::options()
        .read(true)
        .write(true)
        .custom_flags(OFlags::NOCTTY.bits().cast_signed())
        .open(std::ffi::OsStr::from_bytes(name.to_bytes()))
        .ok()?;
    let (here, there) = (fstat(io::stdin()).ok()?, fstat(&new).ok()?);
    (termios::isatty(&new) && here.st_rdev == there.st_rdev).then_some(new)
}

/// The child that we have started and not yet waited for, so its number belongs to nobody else.
struct Client(Pid);

impl Client {
    /// What has become of it since the last question, when something has.
    fn state(&self) -> io::Result<Option<WaitStatus>> {
        let how = WaitOptions::NOHANG | WaitOptions::UNTRACED;
        Ok(waitpid(Some(self.0), how)?.map(|(_, status)| status))
    }

    /// Asks it to give the terminal back, and ends it when it does not. tmux itself puts the terminal in order behind one that was ended.
    fn end(&self, wake: &mut UnixStream) -> io::Result<WaitStatus> {
        let _ = kill_process(self.0, Signal::TERM);
        // One that is halted hears it only when it goes on.
        let _ = kill_process(self.0, Signal::CONT);
        let begun = Instant::now();
        let mut byte = [0; 64];
        loop {
            if let Some(status) = self.state()?.filter(|status| !status.stopped()) {
                wake.set_read_timeout(None)?;
                return Ok(status);
            }
            let left = GOES.saturating_sub(begun.elapsed());
            if left.is_zero() {
                let _ = kill_process(self.0, Signal::KILL);
                wake.set_read_timeout(None)?;
            } else {
                wake.set_read_timeout(Some(left))?;
            }
            let _ = wake.read(&mut byte);
        }
    }
}

/// Rings when the looks are over, in whatever way: a terminal at which nobody looks any more would keep its right for ever.
struct Over {
    gone: Arc<AtomicBool>,
    bell: UnixStream,
}

impl Drop for Over {
    fn drop(&mut self) {
        self.gone.store(true, Ordering::Release);
        let _ = self.bell.write_all(b"!");
    }
}

/// Looks once a second, and at once when it is asked to. It ends at a no, and then `gone` is said.
fn looks(
    client: Pid,
    mut right: impl FnMut(u32) -> Right + Send + 'static,
    gone: Arc<AtomicBool>,
    bell: UnixStream,
) -> io::Result<std::sync::mpsc::Sender<()>> {
    let (look, asked) = channel();
    let client = client.as_raw_nonzero().get().unsigned_abs();
    let over = Over { gone, bell };
    thread::Builder::new().spawn(move || {
        let _over = over;
        let mut looks = Looks::default();
        while asked.recv_timeout(EACH) != Err(RecvTimeoutError::Disconnected) {
            if looks.end(right(client)) {
                return;
            }
        }
    })?;
    Ok(look)
}

/// Waits a moment for the server of tmux: behind a client that was ended hard it is the server that puts the settings back. One that stands still does
/// it when it goes on.
fn until_let_go(saved: Option<&Termios>) {
    let modes = |t: &Termios| {
        (
            t.input_modes,
            t.output_modes,
            t.control_modes,
            t.local_modes,
        )
    };
    let held = || {
        saved.is_some_and(|saved| {
            termios::tcgetattr(io::stdin()).is_ok_and(|now| modes(&now) != modes(saved))
        })
    };
    let begun = Instant::now();
    while begun.elapsed() < GOES && held() {
        thread::sleep(Duration::from_millis(10));
    }
}

/// Says why it has ended and leaves the terminal as it was. Where a shell may stand behind us, what somebody goes on typing does not reach it.
fn give_back(saved: Option<&Termios>) {
    let lang = Lang::from_env();
    // Behind a client that had to be ended it is the server that leaves the second screen, a moment later. What is said before goes with it.
    until_let_go(saved);
    thread::sleep(Duration::from_millis(50));
    let why = format!("kovan: {}\r\n", Msg::TypingTaken.text(lang));
    let mut out = io::stdout();
    let mut say = |words: &str| {
        let _ = out.write_all(words.as_bytes()).and_then(|()| out.flush());
    };
    let Some((saved, keys)) = saved.and_then(|saved| Some((saved, read_on(saved)?))) else {
        return say(&why);
    };
    if nobody_behind(env::var_os(DESK).is_some()) {
        // A desk drops what is typed at a side that is over.
        say(&why);
    } else {
        // Who waits here asks the terminal where its cursor is, at places by chance. That needs a screen of its own, or it goes through the text
        // that the person has there.
        say(&format!("\x1b[?1049h\x1b[2J\x1b[H{why}"));
        Typed::new(keys).drain(&mut io::stdout(), lang);
        say(&format!("\x1b[?1049l{why}"));
    }
    let _ = termios::tcsetattr(io::stdin(), OptionalActions::Flush, saved);
}

/// Nobody is behind us when whoever started this says so, or when a program has opened the terminal for it: then we are the first in it, and nothing
/// passes the keys of another terminal on, where a shell may wait or a pane beside this one.
pub(super) fn nobody_behind(last: bool) -> bool {
    let passed_on = ["SSH_CONNECTION", "SSH_TTY", "TMUX", "STY", "ZELLIJ"]
        .iter()
        .any(|name| env::var_os(name).is_some());
    last || (!passed_on
        && rustix::process::getsid(None).is_ok_and(|first| first == rustix::process::getpid()))
}

/// What is typed from now on comes to us. Through an opening of our own, since the one that we were given can be shared with the server of tmux: see
/// `opened_once_more`. Without one we read from what we were given: a key for nobody is better taken than left to the shell.
fn read_on(saved: &Termios) -> Option<Receiver<Vec<u8>>> {
    let given = || {
        io::stdin()
            .as_fd()
            .try_clone_to_owned()
            .ok()
            .map(File::from)
    };
    let mut terminal = this_terminal().or_else(given)?;
    let mut raw = saved.clone();
    raw.make_raw();
    termios::tcsetattr(io::stdin(), OptionalActions::Now, &raw).ok()?;
    let (keys, typed) = sync_channel::<Vec<u8>>(64);
    thread::spawn(move || {
        let mut some = [0; 256];
        loop {
            match terminal.read(&mut some) {
                Ok(n @ 1..) if keys.send(some[..n].to_vec()).is_ok() => (),
                // Shared with a server that stands still, and it lets nobody wait there. To end here would leave the next line to the shell.
                Err(why) if why.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(why) if why.kind() == io::ErrorKind::Interrupted => (),
                _ => break,
            }
        }
    });
    Some(typed)
}

/// A desk of before that was open through an update starts the helper of now. It knows its terminal by the number of the client and would wait for it
/// without an end. Nothing is attached there: a terminal without a watcher would keep a right that is taken away.
fn opened_by_an_older_desk() -> bool {
    env::var_os(DESK).is_none()
        && rustix::process::getppid()
            .and_then(|parent| words(parent.as_raw_nonzero().get().unsigned_abs()))
            .is_some_and(|words| is_a_desk(&words))
}

fn is_a_desk(words: &[String]) -> bool {
    words
        .windows(2)
        .any(|pair| pair[0] == "-L" && pair[1].starts_with("kovan-desk-"))
}

/// The words that a program of this person was started with.
fn words(pid: u32) -> Option<Vec<String>> {
    if let Ok(line) = std::fs::read(format!("/proc/{pid}/cmdline")) {
        return Some(
            line.split(|byte| *byte == 0)
                .map(|word| String::from_utf8_lossy(word).into_owned())
                .collect(),
        );
    }
    let line = crate::tools::command("ps")
        .ok()?
        .args(["-ww", "-o", "args=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    Some(
        String::from_utf8_lossy(&line.stdout)
            .split_whitespace()
            .map(str::to_owned)
            .collect(),
    )
}

fn say_and_wait(why: Msg) -> io::Result<()> {
    eprintln!("{}", why.text(Lang::from_env()));
    if let Ok(saved) = termios::tcgetattr(io::stdin()) {
        let mut raw = saved.clone();
        raw.make_raw();
        termios::tcsetattr(io::stdin(), OptionalActions::Flush, &raw)?;
        let (key, came) = channel();
        thread::spawn(move || {
            let _ = io::stdin().lock().read(&mut [0; 64]);
            let _ = key.send(());
        });
        let _ = came.recv_timeout(READ);
        let _ = termios::tcsetattr(io::stdin(), OptionalActions::Flush, &saved);
    }
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_no_is_a_valid_file_at_once_and_a_missing_one_at_the_third_look_in_a_row() {
        use Right::{Gone, Good, Unclear, Unknown};
        let ends = |looks: &[Right]| {
            let mut count = Looks::default();
            looks.iter().position(|right| count.end(*right))
        };
        assert_eq!(ends(&[Good, Gone]), Some(1));
        assert_eq!(ends(&[Unclear, Unclear, Unclear]), Some(2));
        assert_eq!(ends(&[Unclear, Unclear, Good, Unclear, Unclear]), None);
        // Nobody has said anything: that is no look, and it takes nothing back either.
        assert_eq!(ends(&[Unknown; 9]), None);
        assert_eq!(
            ends(&[Unclear, Unknown, Unclear, Unknown, Unclear]),
            Some(4)
        );
    }

    #[test]
    fn a_terminal_at_which_nobody_looks_any_more_is_told_to_end() {
        let us = rustix::process::getpid();
        for broken in [true, false] {
            let (mut wake, bell) = UnixStream::pair().unwrap();
            wake.set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let gone = Arc::new(AtomicBool::new(false));
            let right = move |_| {
                assert!(!broken, "a look that breaks");
                Right::Gone
            };
            let look = looks(us, right, Arc::clone(&gone), bell).unwrap();
            assert!(!gone.load(Ordering::Acquire));
            look.send(()).unwrap();
            assert_eq!(wake.read(&mut [0; 8]).unwrap(), 1, "{broken}");
            assert!(gone.load(Ordering::Acquire), "{broken}");
        }
    }

    #[test]
    fn an_error_of_the_disk_is_no_word_of_the_owner() {
        let gone = Path::new("/nowhere/at/all");
        let here = Path::new("/");
        let kind = |code| io::Error::from_raw_os_error(code);
        assert_eq!(unread(&kind(libc::ENOENT), gone), Right::Unclear);
        assert_eq!(unread(&kind(libc::ENOTDIR), gone), Right::Unclear);
        assert_eq!(unread(&kind(libc::EIO), here), Right::Unknown);
        // A folder that cannot be entered, and a file that is there and that nobody may read.
        assert_eq!(unread(&kind(libc::EACCES), gone), Right::Unknown);
        assert_eq!(unread(&kind(libc::EACCES), here), Right::Unclear);
        assert_eq!(
            unread(&io::Error::other("not private"), here),
            Right::Unclear
        );
    }

    #[test]
    fn a_desk_is_known_by_the_name_of_its_server() {
        let words = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
        assert!(is_a_desk(&words(
            "/p/tmux -L kovan-desk-12-34 -f /dev/null new-session"
        )));
        // The desk of machines compares no client, so it takes the helper as it is.
        assert!(!is_a_desk(&words(
            "/p/tmux -L kovan-machines-12-34 -f /dev/null"
        )));
        assert!(!is_a_desk(&words("/p/tmux -S /tmp/kovan-desk-1 attach")));
        assert!(!is_a_desk(&words("-L")));
    }
}
