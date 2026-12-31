//! The desk's side of the kept connection: one for each computer, opened behind the readings and never in front of anything.
//! Nothing depends on it. Where it does not stand, or does not answer, a reading goes alone, as it always did.
use super::keep;
use std::{
    fs,
    io::{Read, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        mpsc::{self, Receiver},
        Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

/// How long new calls go over one login. sshd looks at a key at the login alone, so one that was taken away has to be asked for again.
const RENEW: Duration = Duration::from_secs(600);
/// How long a computer is left without a connection that has failed twice.
const REST: Duration = Duration::from_secs(600);
/// So many readings in a row may fail over a connection that stands.
const MISSES: u32 = 3;
/// How long `ssh -G` may take. It reads files.
const ASK: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(super) struct Link(Mutex<State>);

#[derive(Default)]
struct State {
    /// The one that takes the calls.
    now: Option<Held>,
    /// One that is being opened.
    next: Option<Held>,
    /// Those that end with their last view, or are on their way out.
    old: Vec<Held>,
    failed: u32,
    misses: u32,
    /// The next call goes alone.
    alone: bool,
    rest: Option<Duration>,
}

/// A keeper. It ends when `desk` is closed, also by the end of this process.
struct Held {
    keeper: Child,
    desk: Option<ChildStdin>,
    said: Receiver<()>,
    stands: bool,
    control: PathBuf,
    host: String,
    since: Duration,
}

impl Held {
    fn open(host: &str) -> Option<Self> {
        let control = keep::socket(&keep::folder()?)?;
        let mut keeper = Command::new(crate::companion::program().ok()?)
            .env_remove("TMUX")
            .env_remove("TMUX_PANE")
            .args(["internal-machines", "keep"])
            .arg(&control)
            .arg(host)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            // The hang-up of a terminal that closes would end it before it has ended ssh.
            .process_group(0)
            .spawn()
            .ok()?;
        let desk = keeper.stdin.take();
        let mut out = keeper.stdout.take()?;
        let (tell, said) = mpsc::channel();
        thread::spawn(move || {
            let mut word = [0; keep::OPEN.len()];
            if out.read_exact(&mut word).is_ok() && word == keep::OPEN.as_bytes() {
                let _ = tell.send(());
            }
        });
        Some(Self {
            keeper,
            desk,
            said,
            stands: false,
            control,
            host: host.to_owned(),
            since: boot(),
        })
    }

    fn stands(&mut self) -> bool {
        self.stands |= self.said.try_recv().is_ok();
        self.stands
    }

    /// Whether the keeper has ended. This also collects it. One that was killed has left its ssh behind, and its socket says so.
    fn ended(&mut self) -> bool {
        if matches!(self.keeper.try_wait(), Ok(None)) {
            return false;
        }
        if self.control.exists() {
            // It can take a second, and a person who opens a terminal may be waiting for us.
            let (control, host) = (self.control.clone(), self.host.clone());
            thread::spawn(move || keep::quiet(&control, "exit", &host));
        }
        true
    }

    /// No new call, and the end with its last view.
    fn retire(&mut self) {
        if let Some(desk) = &mut self.desk {
            if desk.write_all(keep::RETIRE).is_err() {
                self.desk = None;
            }
        }
    }
}

impl State {
    fn retire(&mut self) {
        if let Some(mut held) = self.now.take() {
            held.retire();
            self.old.push(held);
        }
    }

    fn rest(&mut self) {
        self.failed = 0;
        self.rest = Some(boot() + REST);
    }

    /// What has happened since the last look.
    fn settle(&mut self) {
        self.old.retain_mut(|held| !held.ended());
        if self.now.as_mut().is_some_and(Held::ended) {
            self.now = None;
        }
        if let Some(mut next) = self.next.take() {
            if next.ended() {
                // A login that is refused now would be refused to every call: the old one takes no more either.
                self.retire();
                self.failed += 1;
                if self.failed >= 2 {
                    self.rest();
                }
            } else if next.stands() {
                self.retire();
                self.misses = 0;
                self.alone = false;
                self.now = Some(next);
            } else {
                self.next = Some(next);
            }
        }
    }
}

impl Link {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The socket for the next call to `host`, or None when it goes alone.
    pub(super) fn control(&self, host: &str) -> Option<PathBuf> {
        let mut state = self.state();
        state.settle();
        if std::mem::take(&mut state.alone) {
            return None;
        }
        let held = state.now.as_ref().filter(|held| held.host == host)?;
        Some(held.control.clone())
    }

    /// How a call over it went. `well` is any answer of the program over there, also a no.
    pub(super) fn went(&self, well: bool) {
        let mut state = self.state();
        if well {
            (state.failed, state.misses) = (0, 0);
            return;
        }
        state.alone = true;
        state.misses += 1;
        if state.misses >= MISSES {
            state.misses = 0;
            state.retire();
            state.rest();
        }
    }

    /// Behind a reading of `host` that went well: opens one, or a new one in good time. It waits for nothing but `ssh -G`, which it asks
    /// before each login: a person can change their settings while the desk stands. `said` is a `keep = true` of the person.
    pub(super) fn tend(&self, host: &str, said: bool) {
        {
            let mut state = self.state();
            state.settle();
            if state.now.as_ref().is_some_and(|held| held.host != host) {
                state.retire();
            }
            let fresh = |held: &Held| boot().saturating_sub(held.since) < RENEW;
            if state.next.is_some()
                || state.now.as_ref().is_some_and(fresh)
                || state.rest.is_some_and(|until| boot() < until)
            {
                return;
            }
            state.rest = None;
        }
        let allowed =
            asked(host).is_some_and(|words| allows(&words, std::env::home_dir().as_deref(), said));
        if !allowed {
            let mut state = self.state();
            state.retire();
            state.rest();
            return;
        }
        let next = Held::open(host);
        let mut state = self.state();
        if next.is_none() {
            state.rest();
        }
        state.next = next;
    }
}

/// What ssh would do for this host, by its own word.
fn asked(host: &str) -> Option<String> {
    let mut command = crate::tools::command("ssh").ok()?;
    if let Some(config) = super::ssh_config().ok()? {
        command.arg("-F").arg(config);
    }
    let mut child = command
        .args(["-G", "--", host])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut words = String::new();
        out.by_ref()
            .take(1 << 20)
            .read_to_string(&mut words)
            .ok()
            .map(|_| words)
    });
    match child.wait_timeout(ASK) {
        Ok(Some(status)) if status.success() => reader.join().ok()?,
        Ok(Some(_)) => None,
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

/// No, where the person shares connections in their own way, and where a key can want a touch: one touch would open that computer for
/// as long as the desk stands. In doubt no. `said` answers for the key, and never for a connection of the person's own.
fn allows(words: &str, home: Option<&Path>, said: bool) -> bool {
    let mut named = false;
    for line in words.lines() {
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        match key {
            "hostname" => named = !value.is_empty(),
            "controlmaster" if !matches!(value, "false" | "no") => return false,
            "controlpath" if value != "none" => return false,
            "pkcs11provider" if value != "none" && !said => return false,
            // An agent that a person has named for this host, as 1Password or Secretive: its keys often want a touch or a word, and
            // no file says so.
            "identityagent" if !said && !matches!(value, "none" | "SSH_AUTH_SOCK") => return false,
            "identityfile" if !said && !asks_nobody(value, home) => return false,
            _ => {}
        }
    }
    named
}

/// Whether the key of this name is there and wants no touch, or is not there at all: ssh names its usual ones also without them.
fn asks_nobody(name: &str, home: Option<&Path>) -> bool {
    if name == "none" {
        return true;
    }
    let path = match (name.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        (Some(_), None) => return false,
        (None, _) => PathBuf::from(name),
    };
    if !path.is_absolute() || name.contains('%') || name.contains("${") {
        return false;
    }
    let mut public = path.clone().into_os_string();
    public.push(".pub");
    match fs::read_to_string(&public) {
        Ok(text) => {
            let kind = text.split_whitespace().next().unwrap_or("");
            (kind.starts_with("ssh-") || kind.starts_with("ecdsa-")) && !kind.contains("sk-")
        }
        Err(_) => {
            matches!(fs::symlink_metadata(&path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
                && matches!(fs::symlink_metadata(&public), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
        }
    }
}

/// A clock that goes on while the computer sleeps.
fn boot() -> Duration {
    Duration::from_millis(crate::mux::hook::since_boot())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_is_kept_only_where_nothing_speaks_against_it() {
        let home = std::env::temp_dir().join(format!("kovan-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        let key = |name: &str, public: Option<&str>| {
            fs::write(home.join(name), "x").unwrap();
            if let Some(kind) = public {
                fs::write(
                    home.join(format!("{name}.pub")),
                    format!("{kind} AAAA me\n"),
                )
                .unwrap();
            }
        };
        key("plain", Some("ssh-ed25519"));
        key("curve", Some("ecdsa-sha2-nistp256"));
        key("touch", Some("sk-ssh-ed25519@openssh.com"));
        key("touch2", Some("sk-ecdsa-sha2-nistp256@openssh.com"));
        key("alone", None);
        let ask = |more: &str| {
            let words = format!("host far\nhostname 127.0.0.1\n{more}");
            allows(&words, Some(&home), false)
        };
        assert!(ask(
            "controlmaster false\nidentityfile ~/plain\nidentityfile ~/curve\n"
        ));
        // The usual agent, and none at all.
        assert!(ask("identityfile ~/plain\nidentityagent SSH_AUTH_SOCK\n"));
        assert!(ask("identityfile ~/plain\nidentityagent none\n"));
        // ssh names its usual keys, whether they are there or not.
        assert!(ask("identityfile ~/not-there\n"));
        for no in [
            "controlmaster auto\n",
            "controlmaster true\n",
            "controlpath /run/me/%C\n",
            "pkcs11provider /usr/lib/card.so\n",
            "identityfile ~/plain\nidentityagent ~/.1password/agent.sock\n",
            "identityagent /run/me/secretive\n",
            "identityagent $OTHER\n",
            "identityfile ~/plain\nidentityfile ~/touch\n",
            "identityfile ~/touch2\n",
            "identityfile ~/alone\n",
            "identityfile ~/%h\n",
            "identityfile keys/plain\n",
        ] {
            assert!(!ask(no), "{no}");
        }
        assert!(!allows("", Some(&home), true));
        assert!(!allows("hostname far\nidentityfile ~/plain\n", None, false));
        // A word of the person answers for the key, and not for their own ControlMaster.
        let touch = "hostname far\nidentityfile ~/touch\n";
        assert!(allows(touch, Some(&home), true));
        let agent = "hostname far\nidentityagent /run/me/secretive\n";
        assert!(allows(agent, Some(&home), true));
        assert!(!allows(
            &format!("{touch}controlmaster auto\n"),
            Some(&home),
            true
        ));
        fs::remove_dir_all(&home).unwrap();
    }
}
