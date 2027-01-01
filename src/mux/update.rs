//! `kovan update --check` looks whether a newer signed release is offered, and changes nothing.
//! `kovan update` and `kovan update --back`: this installation, and nothing beside it, gets the newest signed release, or goes back
//! to the version of before. What runs goes on: no server, no agent and no open window is ended.
//!
//! Both files of the new version are laid down under names that nobody takes yet. Then the two programs change places in one step,
//! so that at each moment a whole program stands at `bin/kovan`, and the one of before lives on as the very same file, below
//! `lib/kovan` in a folder with its number. It keeps the name `kovan` there: by that name `open --all` knows an open sidebar.
//!
//! `lib/kovan/turns` remembers each change, one line: `turn` or `back`, then the version that came and the one that went, each with
//! the sum of its program, the name of its tmux and the sum of that. A line counts when the program that came is the one that
//! stands there, so one that was written before a stop says nothing wrong.
use super::{home, machines, DirLock, Mux};
use crate::i18n::{fill, Lang, Msg};
use rustix::fs::{renameat_with, RenameFlags, CWD};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    env, fs,
    io::{self, BufRead, IsTerminal, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use wait_timeout::ChildExt;

const NOW: &str = env!("CARGO_PKG_VERSION");
const SOURCE: &str = "https://raw.githubusercontent.com/umitkacar/kovan-z/main/install.sh";
const RELEASES: &str = "https://github.com/umitkacar/kovan-z/releases/download";
const GRANTS: [&str; 3] = ["machine-operator.toml", "operator.toml", "activity.toml"];

pub(super) fn run(args: &[&str]) -> io::Result<()> {
    match args {
        [] => forward(),
        ["--back"] => back(),
        ["--check"] => look(false),
        ["--check", "--json"] => look(true),
        ["--check", ..] => {
            eprintln!("kovan: usage: kovan update --check [--json]");
            std::process::exit(2);
        }
        _ => Err(io::Error::other(
            "usage: kovan update [--back | --check [--json]]",
        )),
    }
}

fn say(msg: Msg, values: &[&str]) -> String {
    let values: Vec<String> = values.iter().map(|value| plain(value)).collect();
    let values: Vec<&str> = values.iter().map(String::as_str).collect();
    fill(msg.text(Lang::from_env()), &values)
}

/// A name out of a file or a folder goes to a terminal.
fn plain(text: &str) -> String {
    text.chars()
        .map(|c| {
            let turns = matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
            if c.is_control() || turns {
                '?'
            } else {
                c
            }
        })
        .collect()
}

/// A stop before the change of places: it says so.
fn stop(msg: Msg, values: &[&str]) -> io::Error {
    let words = say(msg, values);
    // A command stands at the end of its line, to be copied.
    let between = if words.ends_with('\n') { "" } else { " " };
    io::Error::other(format!("{words}{between}{}", say(Msg::TurnNothing, &[])))
}

/// An error of the system behind the yes and before the change: where, and that nothing was changed.
fn unchanged(place: &Path, e: io::Error) -> io::Error {
    if e.kind() == io::ErrorKind::Other {
        return e;
    }
    let place = plain(&place.to_string_lossy());
    io::Error::other(format!("{place}: {e}. {}", say(Msg::TurnNothing, &[])))
}

fn sum(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn sum_of(file: &Path) -> io::Result<String> {
    fs::read(file).map(|bytes| sum(&bytes))
}

/// Only a clear "there is none" is a no.
fn stands(path: &Path) -> bool {
    !matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

/// A mark between two steps. Only a debug build knows a word for the tests: they stop there, or `NAME+FILE` waits until that file is there.
fn step(name: &str) {
    let Some(word) = word_for_tests() else {
        return;
    };
    if word == name {
        std::process::exit(9);
    }
    if let Some(sign) = word.strip_prefix(name).and_then(|w| w.strip_prefix('+')) {
        let begun = std::time::Instant::now();
        while !Path::new(sign).exists() && begun.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn word_for_tests() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    env::var(concat!("KOVAN_TEST", "_STEP")).ok()
}

fn for_tests(name: &str) -> bool {
    word_for_tests().is_some_and(|word| word == name)
}

// ---- the installation

/// One version of KOVAN: its number, the sum of its program, the name of its tmux and the sum of that.
#[derive(Clone, Debug, PartialEq)]
struct Pair {
    version: String,
    program: String,
    tmux: String,
    tmux_sum: String,
}

impl Pair {
    fn line(&self) -> String {
        format!(
            "{} {} {} {}",
            self.version, self.program, self.tmux, self.tmux_sum
        )
    }
    fn read(words: &[&str]) -> Option<Self> {
        let [version, program, tmux, tmux_sum] = words else {
            return None;
        };
        let hex = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        let own = *tmux == "tmux" || *tmux == format!("tmux-{version}");
        (Version::read(version).is_some() && hex(program) && hex(tmux_sum) && own).then(|| Self {
            version: (*version).into(),
            program: (*program).into(),
            tmux: (*tmux).into(),
            tmux_sum: (*tmux_sum).into(),
        })
    }
}

struct Place {
    prefix: PathBuf,
    bin: PathBuf,
    lib: PathBuf,
}

impl Place {
    /// This installation, if it is one that its person may change by this command.
    fn here() -> io::Result<Self> {
        let bin = crate::companion::program()?;
        // The last lines are commands with this path. One that a terminal cannot show as it is would name another place.
        if bin.to_str().is_none_or(|path| plain(path) != path) {
            return Err(stop(Msg::TurnCheckout, &[&bin.to_string_lossy()]));
        }
        let real = bin.canonicalize()?;
        let has = |name: &str| real.components().any(|part| part.as_os_str() == name);
        if has("Cellar") {
            return Err(stop(Msg::TurnBrew, &[]));
        }
        if has("node_modules") {
            return Err(stop(Msg::TurnNpm, &[]));
        }
        if real.starts_with("/usr") && !real.starts_with("/usr/local") {
            return Err(stop(Msg::TurnPackage, &[&real.to_string_lossy()]));
        }
        let prefix = bin
            .parent()
            .filter(|dir| dir.ends_with("bin") && bin.ends_with("kovan"))
            .and_then(Path::parent)
            .ok_or_else(|| stop(Msg::TurnCheckout, &[&bin.to_string_lossy()]))?
            .to_owned();
        let place = Self {
            lib: prefix.join("lib/kovan"),
            prefix,
            bin,
        };
        let me = rustix::process::geteuid().as_raw();
        for (path, folder) in [
            (&place.prefix, true),
            (&place.prefix.join("bin"), true),
            (&place.prefix.join("lib"), true),
            (&place.lib, true),
            (&place.bin, false),
        ] {
            let meta = path.symlink_metadata()?;
            if meta.uid() != me || meta.is_dir() != folder || meta.is_symlink() {
                return Err(stop(Msg::TurnNotYours, &[&path.to_string_lossy()]));
            }
        }
        Ok(place)
    }

    /// One change at a time in one installation, whatever the surroundings of who asks.
    fn lock(&self) -> io::Result<DirLock> {
        Mux::lock(&self.lib, |_| false)?.ok_or_else(|| stop(Msg::TurnLocked, &[]))
    }

    /// The version that stands here, as this program knows it.
    fn pair(&self) -> io::Result<Pair> {
        let whole = |e: io::Error| match e.kind() {
            io::ErrorKind::NotFound => self.not_whole(),
            _ => e,
        };
        let core = crate::companion::path();
        Ok(Pair {
            version: NOW.into(),
            program: sum_of(&self.bin).map_err(whole)?,
            tmux: crate::companion::numbered().unwrap_or("tmux").into(),
            tmux_sum: sum_of(core).map_err(whole)?,
        })
    }

    /// The program with this sum that was put aside.
    fn kept(&self, program: &str) -> Option<PathBuf> {
        fs::read_dir(&self.lib)
            .ok()?
            .flatten()
            .map(|entry| entry.path().join("kovan"))
            .find(|file| {
                file.symlink_metadata().is_ok_and(|m| m.is_file())
                    && sum_of(file).is_ok_and(|found| found == program)
            })
    }

    /// A free place to put a program of this version aside. One that lies there already may be running, so it is left.
    fn shelf(&self, version: &str) -> io::Result<PathBuf> {
        for n in 1..100 {
            let folder = self.lib.join(if n == 1 {
                version.to_owned()
            } else {
                format!("{version}-{n}")
            });
            let file = folder.join("kovan");
            if stands(&file) {
                continue;
            }
            fs::create_dir_all(&folder)?;
            return Ok(file);
        }
        Err(stop(Msg::TurnConflict, &[&self.lib.to_string_lossy()]))
    }

    fn turns(&self) -> io::Result<Vec<(bool, Pair, Pair)>> {
        let text = match fs::read_to_string(self.lib.join("turns")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            text => text?,
        };
        Ok(text.lines().filter_map(turn).collect())
    }

    /// How the program that stands here came: by an update, or by the way back.
    fn last_turn(&self) -> io::Result<Option<(bool, Pair, Pair)>> {
        let now = sum_of(&self.bin)?;
        Ok(self
            .turns()?
            .into_iter()
            .rev()
            .find(|(_, came, _)| came.program == now))
    }

    /// The program of before, where it came by an update and the pair of before is whole; with it both versions.
    fn way_back(&self) -> io::Result<Option<(PathBuf, Pair, Pair)>> {
        let Some((false, came, went)) = self.last_turn()? else {
            return Ok(None);
        };
        let whole = sum_of(&self.lib.join(&went.tmux)).is_ok_and(|found| found == went.tmux_sum);
        Ok(self
            .kept(&went.program)
            .filter(|_| whole)
            .map(|aside| (aside, came, went)))
    }

    fn remember(&self, kind: &str, came: &Pair, went: &Pair) -> io::Result<()> {
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(self.lib.join("turns"))?;
        // An empty line in front: the last one may have been cut short.
        writeln!(file, "\n{kind} {} {}", came.line(), went.line())?;
        file.sync_all()
    }

    /// What the grant files beside this program say, each with its sum. A missing one is a word, too.
    fn grants(&self) -> Vec<(PathBuf, Option<String>)> {
        GRANTS
            .iter()
            .map(|name| {
                let file = self.lib.join(name);
                let found = if stands(&file) {
                    Some(sum_of(&file).unwrap_or_else(|_| "unread".into()))
                } else {
                    None
                };
                (file, found)
            })
            .collect()
    }

    fn told_grants(&self) -> Vec<String> {
        let mut lines = vec![];
        for (file, found) in self.grants() {
            if found.is_none() {
                continue;
            }
            let name = file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let invalid = || say(Msg::TurnInvalid, &[&name]);
            lines.push(match name.as_str() {
                "machine-operator.toml" => match machines::Operator::told(&file) {
                    Ok((socket, keyboard, sessions)) => {
                        let msg = if keyboard {
                            Msg::TurnMayType
                        } else {
                            Msg::TurnMayLook
                        };
                        say(msg, &[&name, &sessions.join(", "), &socket])
                    }
                    Err(_) => invalid(),
                },
                "operator.toml" => match home::desk::told(&file) {
                    Ok(Some((socket, true))) => say(Msg::TurnMayDesk, &[&name, &socket]),
                    Ok(Some((socket, false))) => say(Msg::TurnNoDesk, &[&name, &socket]),
                    _ => invalid(),
                },
                _ => match home::activity::told(&file) {
                    Some(socket) => say(Msg::TurnLimits, &[&name, &socket]),
                    None => say(Msg::TurnLimitsAll, &[&name]),
                },
            });
        }
        lines
    }

    /// The program at its place answers for itself, and its tmux is the one that was written down.
    fn good(&self, pair: &Pair) -> bool {
        sum_of(&self.lib.join(&pair.tmux)).is_ok_and(|found| found == pair.tmux_sum)
            && ready(&self.bin, &pair.version, false).is_ok()
    }

    /// `aside` and the program at its place change places. Where a disk cannot do that, the old one is copied aside first and the new
    /// one laid over it. Either way a whole program stands there at each moment. The answer: did the file itself go aside?
    fn change(&self, aside: &Path, went: &str) -> io::Result<bool> {
        use rustix::io::Errno;
        let shelf = self.shelf(went)?;
        let done = if for_tests("copies") {
            Err(Errno::INVAL)
        } else {
            renameat_with(CWD, aside, CWD, &self.bin, RenameFlags::EXCHANGE)
        };
        match done {
            Ok(()) => {
                step("changed");
                settle_folder(&self.prefix.join("bin"));
                // Only to have it in the folder with its own number. Where it stays in the other one, it is found by its sum.
                let _ = fs::rename(aside, &shelf);
                settle_folder(&self.lib);
                Ok(true)
            }
            Err(e)
                if [Errno::INVAL, Errno::NOSYS, Errno::OPNOTSUPP, Errno::NOTSUP].contains(&e) =>
            {
                lay(&fs::read(&self.bin)?, &shelf, 0o755)?;
                let next = beside(&self.bin, "next");
                lay(&fs::read(aside)?, &next, 0o755)?;
                fs::rename(&next, &self.bin)?;
                settle_folder(&self.prefix.join("bin"));
                Ok(false)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Which program does the word kovan start for whoever typed this?
    fn word(&self) -> Option<PathBuf> {
        let found = env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .map(|dir| dir.join("kovan"))
            .find(|file| {
                file.metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })?;
        let same = |a: &Path, b: &Path| matches!((a.metadata(), b.metadata()), (Ok(a), Ok(b)) if (a.dev(), a.ino()) == (b.dev(), b.ino()));
        Some(if same(&found, &self.bin) {
            self.bin.clone()
        } else {
            found
        })
    }

    /// What a person types to reach this very installation. The word alone only where it is certain to start this one; a line with it
    /// would else go to another copy, and ask that one to go back.
    fn typed(&self) -> String {
        match self.word() {
            Some(word) if word == self.bin => "kovan".into(),
            _ => quoted(&self.bin.to_string_lossy()),
        }
    }

    fn not_whole(&self) -> io::Error {
        stop(Msg::TurnNotWhole, &[&self.typed()])
    }

    fn last_lines(&self, version: &str, went_itself: bool) {
        match self.word() {
            Some(word) if word == self.bin => println!("{}", say(Msg::TurnWord, &[version])),
            other => {
                let place = self.bin.to_string_lossy();
                println!("{}", say(Msg::TurnPath, &[version, &place]));
                if let Some(other) = other {
                    println!("{}", say(Msg::TurnOther, &[&other.to_string_lossy()]));
                }
            }
        }
        let sidebars = if went_itself {
            Msg::TurnSidebars
        } else {
            Msg::TurnNoExchange
        };
        println!("{}", say(sidebars, &[&self.typed()]));
        println!("{}", say(Msg::TurnDesks, &[]));
    }
}

/// One word for a shell. Plain letters go as they are.
fn quoted(path: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+".contains(c);
    if path.chars().all(plain) {
        path.into()
    } else {
        format!("'{}'", path.replace('\'', r"'\''"))
    }
}

fn turn(line: &str) -> Option<(bool, Pair, Pair)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [kind @ ("turn" | "back"), pairs @ ..] = words.as_slice() else {
        return None;
    };
    if pairs.len() != 8 {
        return None;
    }
    Some((
        *kind == "back",
        Pair::read(&pairs[..4])?,
        Pair::read(&pairs[4..])?,
    ))
}

fn beside(file: &Path, word: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".{word}-{}", std::process::id()));
    name.into()
}

/// What was renamed is on the disk, as far as the disk says so.
fn settle_folder(folder: &Path) {
    if let Ok(open) = fs::File::open(folder) {
        let _ = open.sync_all();
    }
}

/// A new file of its own, looked at again, and under its name only when it is whole. A disk that fills up leaves nothing at that name.
fn write_whole(bytes: &[u8], to: &Path, mode: u32) -> io::Result<PathBuf> {
    let next = beside(to, "new");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&next)?;
    let written = (|| {
        file.write_all(bytes)?;
        file.set_permissions(fs::Permissions::from_mode(mode))?;
        file.sync_all()?;
        if fs::read(&next)? != bytes {
            return Err(io::Error::other(say(Msg::TurnUnwritten, &[])));
        }
        Ok(())
    })();
    if let Err(e) = written {
        // The file that was made here gives its room back; it stays empty, under a name that nobody takes.
        let _ = file.set_len(0);
        return Err(e);
    }
    Ok(next)
}

/// Lay a file down where none is. The same bytes that lie there already are good, others are a conflict.
fn lay(bytes: &[u8], to: &Path, mode: u32) -> io::Result<()> {
    let same = || {
        to.symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o777 == mode)
            && fs::read(to).is_ok_and(|found| found == bytes)
    };
    if stands(to) {
        return if same() {
            Ok(())
        } else {
            Err(stop(Msg::TurnConflict, &[&to.to_string_lossy()]))
        };
    }
    let next = write_whole(bytes, to, mode)?;
    // Under the lock nobody of ours puts one there meanwhile.
    fs::rename(&next, to)?;
    if let Some(folder) = to.parent() {
        settle_folder(folder);
    }
    Ok(())
}

/// A list of ours that no program runs from may be replaced.
fn replace(bytes: &[u8], to: &Path) -> io::Result<()> {
    let next = write_whole(bytes, to, 0o600)?;
    fs::rename(&next, to)
}

/// `doctor` of that program: is it whole, does its tmux start, and does it say this very number? If not, its own words for it.
fn ready(program: &Path, version: &str, smoke: bool) -> Result<(), String> {
    let mut command = Command::new(program);
    command
        .args(["doctor", "--json"])
        .env_remove("TMUX")
        .env_remove("TMUX_PANE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if smoke {
        command.arg("--smoke");
    }
    let name = program.to_string_lossy();
    let mut child = command.spawn().map_err(|e| format!("{name}: {e}"))?;
    let ended = child.wait_timeout(Duration::from_secs(60));
    if !matches!(ended, Ok(Some(_))) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("{name} doctor: no answer in 60 seconds"));
    }
    let mut said = String::new();
    if let Some(out) = child.stdout.take() {
        out.take(1 << 20)
            .read_to_string(&mut said)
            .map_err(|e| format!("{name}: {e}"))?;
    }
    let said: serde_json::Value =
        serde_json::from_str(&said).map_err(|_| format!("{name} doctor: no answer"))?;
    if said["ready"] == true && said["version"] == version {
        return Ok(());
    }
    let failed = said["checks"]
        .as_array()
        .and_then(|checks| checks.iter().find(|check| check["status"] == "fail"));
    Err(match failed {
        Some(check) => {
            let words = |key: &str| check[key].as_str().unwrap_or_default().to_owned();
            // The cure for a broken tmux speaks of an installation, and the one that stands here is whole.
            match check["id"].as_str() {
                Some("smoke") => format!("{}. {}", words("message"), words("fix")),
                _ => format!("{}.", words("message")),
            }
        }
        None => format!("{name}: {}", said["version"].as_str().unwrap_or("?")),
    })
}

// ---- the release

/// A version as https://semver.org orders them: 0.9.0-alpha.9 before 0.9.0-alpha.10 before 0.9.0.
#[derive(Debug, PartialEq, Eq)]
struct Version {
    core: [u64; 3],
    before: Vec<Result<u64, String>>,
}

impl Version {
    fn read(text: &str) -> Option<Self> {
        let good = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        if text.len() > 40 || !text.chars().all(good) {
            return None;
        }
        let (core, before) = match text.split_once('-') {
            Some((core, before)) => (core, before.split('.').collect()),
            None => (text, vec![]),
        };
        let mut numbers = core.split('.').map(|n| n.parse().ok());
        let core = [numbers.next()??, numbers.next()??, numbers.next()??];
        if numbers.next().is_some() || before.iter().any(|part| part.is_empty()) {
            return None;
        }
        Some(Self {
            core,
            before: before
                .into_iter()
                .map(|part| part.parse().map_err(|_| part.to_owned()))
                .collect(),
        })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core.cmp(&other.core).then_with(|| {
            // Without a word behind it a version is the later one; of two words a number comes before letters.
            match (self.before.is_empty(), other.before.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.before.cmp(&other.before),
            }
        })
    }
}
impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The number that the one command of KOVAN installs.
fn number(script: &str) -> Option<String> {
    let value = script
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("version="))?;
    let value = value.trim_end().trim_matches(['\'', '"']);
    Version::read(value).map(|_| value.to_owned())
}

/// Release files of one's own, for a computer without a network: the same folder that the installer takes.
fn own_archive() -> io::Result<Option<PathBuf>> {
    match env::var_os("KOVAN_ARCHIVE_DIR").filter(|dir| !dir.is_empty()) {
        Some(dir) if Path::new(&dir).is_absolute() => Ok(Some(dir.into())),
        Some(_) => Err(stop(Msg::TurnArchive, &[])),
        None => Ok(None),
    }
}

/// One file, by its name, from one address. Nothing of the person goes along.
fn fetch(own: Option<&Path>, address: &str, name: &str, work: &Path) -> io::Result<PathBuf> {
    let to = work.join(name);
    let good = match own {
        Some(dir) => fs::copy(dir.join(name), &to).is_ok(),
        None => crate::tools::command("curl")?
            .args(["--proto", "=https", "--proto-redir", "=https"])
            .args(["--retry", "2", "--connect-timeout", "15"])
            .args(["--max-time", "180", "--max-filesize", "200000000", "-fsSL"])
            .arg(address)
            .arg("-o")
            .arg(&to)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status()?
            .success(),
    };
    if good {
        Ok(to)
    } else {
        // Where it was looked for: the person's own folder, or the address.
        let there = own.map(|dir| dir.join(name).to_string_lossy().into_owned());
        Err(stop(Msg::TurnFetch, &[there.as_deref().unwrap_or(address)]))
    }
}

/// The key of the owner that this very program was built with.
fn signers() -> String {
    if cfg!(debug_assertions) {
        // Only a debug build knows a word for the tests.
        let word = env::var_os(concat!("KOVAN_TEST", "_SIGNERS"));
        if let Some(text) = word.and_then(|file| fs::read_to_string(file).ok()) {
            return text;
        }
    }
    include_str!("../../release-signers").into()
}

fn machine() -> io::Result<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") => Ok("Linux-x86_64"),
        ("macos", "aarch64") => Ok("Darwin-arm64"),
        _ => Err(stop(Msg::TurnNoPlace, &[])),
    }
}

/// The unpacked package of this version, behind the owner's signature and the sum of the signed list. Never one without.
fn package(own: Option<&Path>, version: &str, work: &Path) -> io::Result<PathBuf> {
    let name = format!("kovan-{version}-{}", machine()?);
    let file = |what: &str| fetch(own, &format!("{RELEASES}/v{version}/{what}"), what, work);
    let list = file("SHA256SUMS")?;
    let signature = file("SHA256SUMS.sig")?;
    let key = work.join("signers");
    fs::write(&key, signers())?;
    let signed = crate::tools::command("ssh-keygen")?
        .args(["-Y", "verify", "-f"])
        .arg(&key)
        .args(["-I", "kovan-release", "-n", "kovan-release", "-s"])
        .arg(&signature)
        .stdin(fs::File::open(&list)?)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?
        .success();
    if !signed {
        return Err(stop(Msg::TurnSignature, &[]));
    }
    let list = fs::read_to_string(&list)?;
    let wanted = list
        .lines()
        .find_map(|line| line.strip_suffix(&format!("  {name}.tar.gz")))
        .ok_or_else(|| stop(Msg::TurnList, &[]))?;
    let archive = file(&format!("{name}.tar.gz"))?;
    if sum_of(&archive)? != wanted {
        return Err(stop(Msg::TurnSum, &[]));
    }
    let unpacked = crate::tools::command("tar")?
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(work)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()?
        .success();
    let folder = work.join(&name);
    let plain = |file: &str| {
        folder
            .join(file)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
    };
    if !unpacked || !plain("release/kovan") || !plain("core/tmux") {
        return Err(stop(Msg::TurnUnpack, &[]));
    }
    Ok(folder)
}

/// The papers go along with the program, as the installer lays them.
fn papers(package: &Path, to: &Path) -> io::Result<()> {
    let mut files: Vec<(PathBuf, PathBuf)> =
        ["LICENSE", "NOTICE", "THIRD_PARTY.md", "vendor/tmux/COPYING"]
            .iter()
            .map(|name| (package.join(name), to.join(name)))
            .collect();
    for entry in fs::read_dir(package.join("licenses"))? {
        let entry = entry?;
        files.push((entry.path(), to.join("licenses").join(entry.file_name())));
    }
    files.push((
        package.join("core/libevent-COPYING"),
        to.join("licenses/libevent-COPYING"),
    ));
    for (from, to) in files {
        if let Some(folder) = to.parent() {
            fs::create_dir_all(folder)?;
        }
        lay(&fs::read(from)?, &to, 0o644)?;
    }
    Ok(())
}

// ---- a look

/// The files of a look are small. A page that goes on and on is no answer.
const SMALL: u64 = 1 << 20;
/// So long a look may take as a whole.
const LOOK: Duration = Duration::from_secs(20);

/// Why nobody knows here what is offered.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Why {
    NotReached,
    NotNow,
    TooLate,
    NoNumber,
    NotSigned,
    NotForThis,
    NoTool,
    WrongFolder,
}

impl Why {
    fn words(self) -> (&'static str, Msg) {
        match self {
            Why::NotReached => ("not-reached", Msg::LookNotReached),
            Why::NotNow => ("not-now", Msg::LookNotNow),
            Why::TooLate => ("too-late", Msg::LookTooLate),
            Why::NoNumber => ("no-number", Msg::LookNoNumber),
            Why::NotSigned => ("not-signed", Msg::LookNotSigned),
            Why::NotForThis => ("not-for-this-computer", Msg::LookNotForThis),
            Why::NoTool => ("no-tool", Msg::LookNoTool),
            Why::WrongFolder => ("wrong-folder", Msg::LookWrongFolder),
        }
    }
}

/// What `--check --json` says. `offered` and not "newest": the number comes from a page that is not signed, so an old release could
/// stand there and hide a newer one. A release that nobody has signed, or a false program, it can not bring.
#[derive(Serialize)]
struct Seen {
    schema: &'static str,
    here: &'static str,
    offered: Option<String>,
    state: &'static str,
    why: Option<&'static str>,
    how: &'static str,
    observed_at_ms: u64,
}

/// Looks, for a person who asks, and changes nothing. Nothing of it lies on the disk, either.
fn look(json: bool) -> io::Result<()> {
    let found = offered(Instant::now() + LOOK);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let place = Place::here();
    let how = if place.is_ok() {
        "kovan-update"
    } else {
        other_way()
    };
    let newer = |version: &String| Version::read(version) > Version::read(NOW);
    let state = match &found {
        Ok(version) if newer(version) => "newer",
        Ok(_) => "current",
        Err(_) => "unknown",
    };
    if json {
        let seen = Seen {
            schema: "kovan.update.check/1",
            here: NOW,
            why: found.as_ref().err().map(|why| why.words().0),
            offered: found.ok(),
            state,
            how,
            observed_at_ms: u64::try_from(now.as_millis()).unwrap_or(u64::MAX),
        };
        println!("{}", serde_json::to_string(&seen)?);
        return Ok(());
    }
    match found {
        Ok(version) if newer(&version) => {
            println!("{}", say(Msg::LookNewer, &[&version, NOW]));
            let way = match (how, &place) {
                (_, Ok(place)) => say(Msg::LookHere, &[&place.typed()]),
                ("package", _) => say(Msg::LookPackage, &[]),
                ("homebrew", _) => say(Msg::LookElsewhere, &["Homebrew"]),
                ("npm", _) => say(Msg::LookElsewhere, &["npm"]),
                _ => say(Msg::LookSource, &[]),
            };
            println!("{way}");
        }
        Ok(_) => println!("{}", say(Msg::LookCurrent, &[NOW])),
        Err(why) => {
            let why = say(why.words().1, &[]);
            println!("{}", say(Msg::LookUnknown, &[&why, NOW]));
        }
    }
    Ok(())
}

/// How a copy gets a newer one that `kovan update` does not change.
fn other_way() -> &'static str {
    let real = crate::companion::program().and_then(|bin| bin.canonicalize());
    let real = real.unwrap_or_default();
    let has = |name: &str| real.components().any(|part| part.as_os_str() == name);
    if has("Cellar") {
        "homebrew"
    } else if has("node_modules") {
        "npm"
    } else if real.starts_with("/usr") && !real.starts_with("/usr/local") {
        "package"
    } else {
        "source"
    }
}

/// The version that the page names, when the owner has signed it and the signed list has an archive of it for this computer.
fn offered(end: Instant) -> Result<String, Why> {
    let system = machine().map_err(|_| Why::NotForThis)?;
    let own = own_archive().map_err(|_| Why::WrongFolder)?;
    let file =
        |address: &str, name: &str, absent| small(own.as_deref(), address, name, end, absent);
    let script = file(SOURCE, "install.sh", Why::NoNumber)?;
    let version = number(&String::from_utf8_lossy(&script)).ok_or(Why::NoNumber)?;
    let paper = |name: &str| {
        let address = format!("{RELEASES}/v{version}/{name}");
        file(&address, name, Why::NotSigned)
    };
    let (list, signature) = (paper("SHA256SUMS")?, paper("SHA256SUMS.sig")?);
    signed(&list, &signature, end)?;
    let archive = format!("  kovan-{version}-{system}.tar.gz");
    let list = String::from_utf8_lossy(&list);
    if list
        .lines()
        .any(|line| line.strip_suffix(&archive).is_some())
    {
        Ok(version)
    } else {
        Err(Why::NotForThis)
    }
}

/// One small file, as `fetch` gets it, and held in memory. `absent`: what it means when the other side answers and has none.
fn small(
    own: Option<&Path>,
    address: &str,
    name: &str,
    end: Instant,
    absent: Why,
) -> Result<Vec<u8>, Why> {
    if let Some(folder) = own {
        let (file, mut bytes) = (folder.join(name), Vec::new());
        // A pipe under that name would hold the look for good.
        if !file.metadata().is_ok_and(|meta| meta.is_file()) {
            return Err(Why::WrongFolder);
        }
        return fs::File::open(file)
            .and_then(|file| file.take(SMALL).read_to_end(&mut bytes))
            .map(|_| bytes)
            .map_err(|_| Why::WrongFolder);
    }
    let mut curl = crate::tools::command("curl").map_err(|_| Why::NoTool)?;
    let left = end.saturating_duration_since(Instant::now());
    curl.args(["--proto", "=https", "--proto-redir", "=https"])
        .args(["--max-time", &left.as_secs().max(1).to_string()])
        .args(["--max-filesize", &SMALL.to_string()])
        // Behind the file it says with which number the other side has answered: its own exit status is one for every refusal.
        .args(["--write-out", "\\n%{http_code}", "-fsSL", address]);
    let (status, mut bytes) = within(curl, None, end)?;
    let number = bytes.split_off(bytes.len().saturating_sub(4));
    match (status, number.as_slice()) {
        (Some(0), b"\n200") => Ok(bytes),
        // There is no such file, or one that is none of ours.
        (Some(22), b"\n404" | b"\n410") | (Some(63), _) => Err(absent),
        (Some(22), _) => Err(Why::NotNow),
        (Some(28), _) => Err(Why::TooLate),
        _ => Err(Why::NotReached),
    }
}

/// Whether the owner has signed this list: the same question as in `package`, with both small files in pipes.
fn signed(list: &[u8], signature: &[u8], end: Instant) -> Result<(), Why> {
    let mut keygen = crate::tools::command("ssh-keygen").map_err(|_| Why::NoTool)?;
    let pipe = |bytes: &[u8]| through(bytes).map_err(|_| Why::NotSigned);
    let (key, mark) = (pipe(signers().as_bytes())?, pipe(signature)?);
    let name = |pipe: &io::PipeReader| format!("/dev/fd/{}", pipe.as_raw_fd());
    keygen
        .args(["-Y", "verify", "-f", &name(&key)])
        .args(["-I", "kovan-release", "-n", "kovan-release"])
        .args(["-s", &name(&mark)]);
    match within(keygen, Some(list.to_vec()), end)? {
        (Some(0), _) => Ok(()),
        _ => Err(Why::NotSigned),
    }
}

/// A pipe with these bytes in it, which the next program inherits. They fit in at once on every system.
fn through(bytes: &[u8]) -> io::Result<io::PipeReader> {
    const FITS: usize = 4096;
    if bytes.len() > FITS {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    let (from, mut to) = io::pipe()?;
    to.write_all(bytes)?;
    rustix::io::fcntl_setfd(&from, rustix::io::FdFlags::empty())?;
    Ok(from)
}

/// The exit status of a program and what it has written, little more than `SMALL` at most. At the end of the time it is ended.
fn within(
    mut command: Command,
    input: Option<Vec<u8>>,
    end: Instant,
) -> Result<(Option<i32>, Vec<u8>), Why> {
    let left = || end.saturating_duration_since(Instant::now());
    let stdin = input.as_ref().map_or_else(Stdio::null, |_| Stdio::piped());
    let child = command
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = child.map_err(|_| Why::NoTool)?;
    if let (Some(input), Some(mut pipe)) = (input, child.stdin.take()) {
        // A program that does not read to the end has decided already.
        std::thread::spawn(move || pipe.write_all(&input));
    }
    let output = child.stdout.take().map(|pipe| {
        super::aside(move || {
            let mut bytes = Vec::new();
            // With room for the number behind a file of the greatest size.
            pipe.take(SMALL + 4).read_to_end(&mut bytes).map(|_| bytes)
        })
    });
    let Ok(Some(status)) = child.wait_timeout(left()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Why::TooLate);
    };
    let bytes = output.and_then(|from| from.recv_timeout(left()).ok());
    match bytes {
        Some(Ok(bytes)) => Ok((status.code(), bytes)),
        _ => Err(Why::TooLate),
    }
}

// ---- the two ways

fn work_folder() -> io::Result<PathBuf> {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let folder = env::temp_dir().join(format!("kovan-update-{}-{time}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&folder)?;
    Ok(folder)
}

fn forward() -> io::Result<()> {
    let place = Place::here()?;
    if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
        return Err(stop(Msg::TurnTerminal, &[]));
    }
    machine()?;
    let _lock = place.lock()?;
    // Somebody may have changed it between the start of this program and the lock, and a broken one is no way back.
    if ready(&place.bin, NOW, false).is_err() {
        if place.way_back()?.is_some() {
            println!("{}", say(Msg::TurnBackWay, &[&place.typed()]));
        }
        return Err(place.not_whole());
    }
    let work = work_folder()?;
    let done = forward_with(&place, &work);
    // Also behind a no and behind an error: it holds the archive and all that was in it.
    if stands(&work.join("SHA256SUMS")) {
        println!("{}", say(Msg::TurnCache, &[&work.to_string_lossy()]));
    }
    done
}

fn forward_with(place: &Place, work: &Path) -> io::Result<()> {
    let old = place.pair()?;
    let own = own_archive()?;
    println!("{}", say(Msg::TurnAsking, &[]));
    let script = fetch(own.as_deref(), SOURCE, "install.sh", work)?;
    let version =
        number(&fs::read_to_string(script)?).ok_or_else(|| stop(Msg::TurnNoNumber, &[]))?;
    if Version::read(&version) <= Version::read(NOW) {
        println!("{}", say(Msg::TurnNewest, &[NOW]));
        return Ok(());
    }
    println!("{}", say(Msg::TurnFetching, &[&version]));
    let package = package(own.as_deref(), &version, work)?;
    ready(&package.join("release/kovan"), &version, true)
        .map_err(|why| stop(Msg::TurnSmoke, &[&why]))?;
    let program = fs::read(package.join("release/kovan"))?;
    let tmux = fs::read(package.join("core/tmux"))?;
    let new = Pair {
        program: sum(&program),
        tmux: format!("tmux-{version}"),
        tmux_sum: sum(&tmux),
        version,
    };

    // What is shown is what holds: the sums are taken before the words are made out of the files, and looked at again behind the yes.
    let grants = place.grants();
    println!("\nKOVAN {} → {}", plain(&old.version), plain(&new.version));
    println!("{}", plain(&place.bin.to_string_lossy()));
    let told = place.told_grants();
    if !told.is_empty() {
        println!("{}", say(Msg::TurnGrants, &[]));
        for line in told {
            println!("  {line}");
        }
    }
    println!("{}", say(Msg::TurnGoesOn, &[]));
    print!("{} ", say(Msg::TurnAsk, &[]));
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer)?;
    if !matches!(
        answer.trim().to_lowercase().as_str(),
        "y" | "yes" | "e" | "evet"
    ) {
        println!("{}", say(Msg::TurnNothing, &[]));
        return Ok(());
    }

    // All of it lies there and changes nothing yet. Where that fails, a full disk for one, everything goes on as it was.
    let aside = lay_down(place, &package, &new, &program, &tmux)
        .map_err(|e| unchanged(&place.prefix, e))?;
    turn_over(place, "turn", &aside, &new, &old, &grants)?;
    println!("{}", say(Msg::TurnBackWay, &[&place.typed()]));
    Ok(())
}

/// Both files of the new version under names that nobody takes yet, and what goes with them. The answer: where the program lies.
fn lay_down(
    place: &Place,
    package: &Path,
    new: &Pair,
    program: &[u8],
    tmux: &[u8],
) -> io::Result<PathBuf> {
    papers(
        package,
        &place.prefix.join("share/doc/kovan").join(&new.version),
    )?;
    step("papers");
    let core = place.lib.join(&new.tmux);
    lay(tmux, &core, 0o755)?;
    step("tmux");
    lay(
        format!("{}\n", new.tmux_sum).as_bytes(),
        &place.lib.join(format!("{}.sha256", new.tmux)),
        0o644,
    )?;
    step("sum");
    let versions = place.lib.join("versions");
    let mut list = match fs::read_to_string(&versions) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        list => list?,
    };
    if !list
        .lines()
        .any(|line| line.split_whitespace().next() == Some(new.version.as_str()))
    {
        if !list.is_empty() && !list.ends_with('\n') {
            list.push('\n');
        }
        list.push_str(&new.line());
        list.push('\n');
        replace(list.as_bytes(), &versions)?;
    }
    step("versions");
    let aside = match place.kept(&new.program) {
        Some(file) => file,
        None => {
            let file = place.shelf(&new.version)?;
            lay(program, &file, 0o755)?;
            file
        }
    };
    step("program");
    Ok(aside)
}

/// The last look, the one step, and the new one's own word. Without a good word the two change places again.
fn turn_over(
    place: &Place,
    kind: &str,
    aside: &Path,
    came: &Pair,
    went: &Pair,
    grants: &[(PathBuf, Option<String>)],
) -> io::Result<()> {
    // Whoever goes back may do so because the version that goes is not whole any more. Its program is what its line was found by.
    let went_whole = kind == "back"
        || sum_of(&place.lib.join(&went.tmux)).is_ok_and(|found| found == went.tmux_sum);
    let same = sum_of(&place.bin).is_ok_and(|found| found == went.program)
        && went_whole
        && sum_of(aside).is_ok_and(|found| found == came.program)
        && place.grants() == grants;
    if !same {
        return Err(stop(Msg::TurnMoved, &[]));
    }
    place
        .remember(kind, came, went)
        .map_err(|e| unchanged(&place.lib.join("turns"), e))?;
    step("remembered");
    let itself = place
        .change(aside, &went.version)
        .map_err(|e| unchanged(&place.bin, e))?;
    step("aside");
    if !place.good(came) {
        let kept = place.kept(&went.program);
        let undone = match &kept {
            Some(file) => place.change(file, &came.version).map(drop),
            None => Err(io::ErrorKind::NotFound.into()),
        };
        // Changed, and changed back: its own sentence says all. Where the way back fails as well, the refused one stands there: the one
        // moment in which a person has to act.
        return Err(io::Error::other(match undone {
            Ok(()) => say(Msg::TurnRefused, &[&came.version]),
            Err(e) => {
                let mut lines = vec![say(Msg::TurnStuck, &[&came.version, &e.to_string()])];
                if let Some(file) = kept {
                    lines.push(say(Msg::TurnStuckPlace, &[&file.to_string_lossy()]));
                    // Behind the way back that command would say that it is back already.
                    if kind != "back" {
                        lines.push(say(Msg::TurnStuckBack, &[&place.typed()]));
                    }
                }
                lines.join("\n")
            }
        }));
    }
    place.last_lines(&came.version, itself);
    Ok(())
}

fn back() -> io::Result<()> {
    let place = Place::here()?;
    let _lock = place.lock()?;
    if let Some((true, came, _)) = place.last_turn()? {
        println!(
            "{}",
            say(Msg::TurnBackAlready, &[&came.version, &place.typed()])
        );
        return Ok(());
    }
    let (aside, came, went) = place
        .way_back()?
        .ok_or_else(|| stop(Msg::TurnNoneKept, &[]))?;
    let (came, went) = (&came, &went);
    let grants = place.grants();
    println!("KOVAN {} → {}", plain(&came.version), plain(&went.version));
    let named: Vec<String> = grants
        .iter()
        .filter(|(_, found)| found.is_some())
        .filter_map(|(file, _)| Some(file.file_name()?.to_string_lossy().into_owned()))
        .collect();
    if !named.is_empty() {
        println!("{} {}", say(Msg::TurnGrants, &[]), named.join(", "));
    }
    turn_over(&place, "back", &aside, went, came, &grants)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_stand_in_their_order() {
        let order = [
            "0.8.9",
            "0.9.0-alpha.2",
            "0.9.0-alpha.9",
            "0.9.0-alpha.10",
            "0.9.0-alpha.10.1",
            "0.9.0-beta.1",
            "0.9.0",
            "0.10.0-alpha.1",
            "1.0.0",
        ];
        for (i, a) in order.iter().enumerate() {
            for (j, b) in order.iter().enumerate() {
                let (a, b) = (Version::read(a).unwrap(), Version::read(b).unwrap());
                assert_eq!(a.cmp(&b), i.cmp(&j), "{a:?} {b:?}");
            }
        }
        for bad in [
            "",
            "1",
            "1.0",
            "1.0.0.0",
            "1.0.x",
            "1.0.0-",
            "1.0.0-a..b",
            "1.0.0 ",
            "../1.0.0",
            "1.0.0-a/b",
        ] {
            assert!(Version::read(bad).is_none(), "{bad:?}");
        }
        assert!(Version::read(NOW).is_some());
    }

    #[test]
    fn the_number_is_read_out_of_both_scripts() {
        assert_eq!(
            number("#!/bin/sh\n    version=0.9.0-alpha.22\n").as_deref(),
            Some("0.9.0-alpha.22")
        );
        assert_eq!(
            number("version='0.9.0'\nversion=9.9.9\n").as_deref(),
            Some("0.9.0")
        );
        assert!(number(include_str!("../../install.sh")).is_some());
        for none in [
            "",
            "conversion=1.0.0",
            "version=$(date)",
            "version=latest",
            "version='1.0.0; x'",
        ] {
            assert_eq!(number(none), None, "{none:?}");
        }
    }

    #[test]
    fn a_path_goes_through_a_shell_as_one_word() {
        assert_eq!(
            quoted("/home/a/.local/bin/kovan"),
            "/home/a/.local/bin/kovan"
        );
        for path in [
            "/a place/bin/kovan",
            "/it's/kovan",
            "/$HOME/kovan",
            "/ş/kovan",
            "/a;b/kovan",
            "/*/kovan",
        ] {
            let said = Command::new("/bin/sh")
                .args(["-c", &format!("printf %s {}", quoted(path))])
                .output()
                .unwrap();
            assert_eq!(String::from_utf8(said.stdout).unwrap(), path);
        }
    }

    #[test]
    fn a_line_that_was_cut_short_is_no_turn() {
        let pair = |version: &str, tmux: &str| Pair {
            version: version.into(),
            program: sum(version.as_bytes()),
            tmux: tmux.into(),
            tmux_sum: sum(tmux.as_bytes()),
        };
        let (new, old) = (pair("0.9.1", "tmux-0.9.1"), pair("0.9.0", "tmux"));
        let line = format!("turn {} {}", new.line(), old.line());
        assert_eq!(turn(&line), Some((false, new.clone(), old.clone())));
        assert_eq!(
            turn(&line.replacen("turn", "back", 1)),
            Some((true, new, old))
        );
        for end in [line.len() - 1, line.len() - 70, 9, 0] {
            assert_eq!(turn(&line[..end]), None, "{end}");
        }
        assert_eq!(turn(&line.replacen("tmux-0.9.1", "../x", 1)), None);
        assert_eq!(turn(&line.replacen("tmux-0.9.1", "tmux-0.9.2", 1)), None);
    }
}
