//! The person's own settings. Three switches so far, and all start at "forbidden".
//!
//! Nothing that a project can set decides here: the home comes from the account's entry in the computer and
//! neither from HOME nor from XDG_CONFIG_HOME. A file of the computer's owner and two variables can make it
//! stricter and never looser. Every question opens the files anew, so whoever forbids it has forbidden it now.
pub(crate) mod flow;
pub(crate) mod language;
pub(super) mod screen;
use crate::i18n::{Lang, Msg};
use rustix::{
    fs::{self as at, AtFlags, Mode, OFlags},
    io::Errno,
};
use std::{
    fs::File,
    io::{self, IsTerminal, Read, Seek, Write},
    os::{fd::OwnedFd, unix::fs::MetadataExt},
    path::PathBuf,
    time::{Duration, Instant},
};
use toml::de::{DeTable, DeValue};

const FILE: &str = "settings.toml";
const FOLDER: &str = "kovan";
/// Written under the lock and put in the place of FILE. One name, so that a killed writer leaves one file at most.
const NEXT: &str = ".settings.next";
const LIMIT: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Switch {
    Worktrees,
    Links,
    /// What a program in a pane copies reaches the terminals that show it, on servers that KOVAN begins from then on.
    Clipboard,
}
const COUNT: usize = 3;
impl Switch {
    pub(crate) const ALL: [Self; COUNT] = [Self::Worktrees, Self::Links, Self::Clipboard];
    /// The word in the file, in the command and in the JSON.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Worktrees => "worktrees",
            Self::Links => "links",
            Self::Clipboard => "clipboard",
        }
    }
    fn variable(self) -> &'static str {
        match self {
            Self::Worktrees => "KOVAN_WORKTREES",
            Self::Links => "KOVAN_LINKS",
            Self::Clipboard => "KOVAN_CLIPBOARD",
        }
    }
    fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == word)
    }
}

/// Why a file does not count. A switch that it would hold is forbidden then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    Link,
    NotAFile,
    Owner,
    OthersWrite,
    TooLarge,
    NotToml,
    UnknownWord,
    UnknownKey(String),
    Unreadable(String),
    NoHome,
}
impl Fault {
    fn code(&self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::NotAFile => "not_a_file",
            Self::Owner => "wrong_owner",
            Self::OthersWrite => "others_can_write",
            Self::TooLarge => "too_large",
            Self::NotToml => "not_toml",
            Self::UnknownWord => "unknown_word",
            Self::UnknownKey(_) => "unknown_key",
            Self::Unreadable(_) => "unreadable",
            Self::NoHome => "no_home",
        }
    }
    fn text(&self, lang: Lang) -> String {
        let (words, detail) = match self {
            Self::Link => (Msg::SettingsLink, ""),
            Self::NotAFile => (Msg::SettingsNotAFile, ""),
            Self::Owner => (Msg::SettingsOwner, ""),
            Self::OthersWrite => (Msg::SettingsOthersWrite, ""),
            Self::TooLarge => (Msg::SettingsTooLarge, ""),
            Self::NotToml => (Msg::SettingsNotToml, ""),
            Self::UnknownWord => (Msg::SettingsUnknownWord, ""),
            Self::UnknownKey(key) => (Msg::SettingsUnknownKey, key.as_str()),
            Self::Unreadable(why) => (Msg::SettingsUnreadable, why.as_str()),
            Self::NoHome => (Msg::SettingsNoHome, ""),
        };
        words.text(lang).replace("{}", detail)
    }
}

/// Who decides about a switch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Holder {
    /// Nothing is written yet.
    Nobody,
    Person,
    /// The person's file is there and does not count.
    Broken(Fault),
    /// The computer's owner has forbidden it, or the owner's file is there and cannot be trusted.
    Owner(Option<Fault>),
    /// A variable of this surrounding forbids. `true` when its word looks like a permission.
    Variable(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct State {
    pub(crate) switch: Switch,
    pub(crate) allowed: bool,
    pub(crate) holder: Holder,
}

/// One look at everything that decides.
#[derive(Debug)]
pub(crate) struct Settings {
    pub(crate) states: [State; COUNT],
    /// Keys of the person's file that this KOVAN does not know. They stay there.
    pub(crate) unknown: Vec<String>,
    /// The person's file, also when it is not there. None when the computer names no home for the account.
    pub(crate) path: Option<PathBuf>,
    owner_path: PathBuf,
    /// What stood in the person's file. A change refuses when it is another text by then.
    seen: Option<Vec<u8>>,
}

/// Where a file may lie and whose it has to be.
struct Place {
    /// Links are allowed on the way to here: ~/.config may be one, and /etc is one on macOS.
    base: PathBuf,
    owner: u32,
}
impl Place {
    fn path(&self) -> PathBuf {
        self.base.join(FOLDER).join(FILE)
    }
}

struct Around {
    person: Option<Place>,
    owner: Place,
    variables: [Option<std::ffi::OsString>; COUNT],
}

/// The variable NAME, in a debug build alone: the tests put an /etc of their own there.
fn for_tests(name: &str) -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        std::env::var_os(name).map(PathBuf::from)
    } else {
        None
    }
}

impl Around {
    fn here() -> Self {
        let me = rustix::process::geteuid().as_raw();
        let etc = for_tests(concat!("KOVAN_TEST", "_ETC"));
        Self {
            person: crate::account::home().map(|home| Place {
                base: home.join(".config"),
                owner: me,
            }),
            owner: Place {
                owner: if etc.is_some() { me } else { 0 },
                base: etc.unwrap_or_else(|| "/etc".into()),
            },
            // In the order of Switch::ALL.
            variables: [
                std::env::var_os("KOVAN_WORKTREES"),
                std::env::var_os("KOVAN_LINKS"),
                std::env::var_os("KOVAN_CLIPBOARD"),
            ],
        }
    }
}

/// `NAME` in `dir`, opened without following a link. None when it is not there.
fn open_own(dir: &OwnedFd, name: &str, folder: bool, owner: u32) -> Result<Option<OwnedFd>, Fault> {
    let Some(fd) = checked_entry(dir, name, folder, owner)? else {
        return Ok(None);
    };
    if !folder && at::fstat(&fd).map_err(unreadable)?.st_size > LIMIT as i64 {
        return Err(Fault::TooLarge);
    }
    Ok(Some(fd))
}

fn checked_entry(
    dir: &OwnedFd,
    name: &str,
    folder: bool,
    owner: u32,
) -> Result<Option<OwnedFd>, Fault> {
    let kind = if folder {
        OFlags::DIRECTORY
    } else {
        // A pipe in its place must not hold us up.
        OFlags::NONBLOCK
    };
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | kind;
    let fd = match at::openat(dir, name, flags, Mode::empty()) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => {
            // A link answers with one of two codes, and a socket with a third. Only the words depend on this look.
            let kind = at::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)
                .map(|s| at::FileType::from_raw_mode(s.st_mode));
            return Err(match kind {
                Ok(at::FileType::Symlink) => Fault::Link,
                Ok(at::FileType::RegularFile) if !folder => unreadable(e),
                Ok(at::FileType::Directory) if folder => unreadable(e),
                Ok(_) => Fault::NotAFile,
                Err(_) => unreadable(e),
            });
        }
    };
    let file = File::from(fd);
    let meta = file.metadata().map_err(unreadable)?;
    if (folder && !meta.is_dir()) || (!folder && !meta.is_file()) {
        return Err(Fault::NotAFile);
    }
    if meta.uid() != owner {
        return Err(Fault::Owner);
    }
    if meta.mode() & 0o022 != 0 {
        return Err(Fault::OthersWrite);
    }
    Ok(Some(file.into()))
}

fn unreadable(e: impl Into<io::Error>) -> Fault {
    Fault::Unreadable(super::clean(&e.into().to_string()))
}

/// The folder `kovan` of a place. None when it or the folder around it is not there.
fn folder(place: &Place) -> Result<Option<OwnedFd>, Fault> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    match at::open(&place.base, flags, Mode::empty()) {
        Ok(base) => open_own(&base, FOLDER, true, place.owner),
        Err(Errno::NOENT) => Ok(None),
        Err(e) => Err(unreadable(e)),
    }
}

/// The text of the file in this folder. None when it is not there.
fn text_in(dir: &OwnedFd, owner: u32) -> Result<Option<Vec<u8>>, Fault> {
    let Some(fd) = open_own(dir, FILE, false, owner)? else {
        return Ok(None);
    };
    let mut text = Vec::new();
    File::from(fd)
        .take(LIMIT + 1)
        .read_to_end(&mut text)
        .map_err(unreadable)?;
    if text.len() as u64 > LIMIT {
        return Err(Fault::TooLarge);
    }
    Ok(Some(text))
}

fn text_of(place: &Place) -> Result<Option<Vec<u8>>, Fault> {
    match folder(place)? {
        Some(dir) => text_in(&dir, place.owner),
        None => Ok(None),
    }
}

/// What a file says about each switch, and the keys that nobody knows.
struct Said {
    words: [Result<Option<bool>, Fault>; COUNT],
    unknown: Vec<String>,
    flow: Result<flow::Section, Fault>,
}
fn parse(text: &[u8]) -> Result<Said, Fault> {
    let text = std::str::from_utf8(text).map_err(|_| Fault::NotToml)?;
    let table = DeTable::parse(text).map_err(|_| Fault::NotToml)?;
    let table = table.get_ref();
    let section = if table.get("flow").is_some() {
        flow::section(text)
    } else {
        Ok(flow::Section::default())
    };
    Ok(Said {
        words: Switch::ALL.map(|s| match table.get(s.key()).map(|value| value.get_ref()) {
            None => Ok(None),
            Some(DeValue::String(word)) if word == "use" => Ok(Some(true)),
            Some(DeValue::String(word)) if word == "forbidden" => Ok(Some(false)),
            Some(_) => Err(Fault::UnknownWord),
        }),
        unknown: table
            .keys()
            .map(|key| key.get_ref().as_ref())
            .filter(|key| Switch::named(key).is_none() && !(*key == "flow" && section.is_ok()))
            .map(super::clean)
            .collect(),
        flow: section,
    })
}

/// The lock of the computer's owner: Some when it forbids this switch, with the fault when the file cannot be trusted.
/// A key that nobody knows is a fault here. `worktree`, without its s, was meant as a lock.
fn locked(said: &Result<Option<Said>, Fault>, index: usize) -> Option<Option<Fault>> {
    match said {
        Err(fault) => Some(Some(fault.clone())),
        Ok(None) => None,
        Ok(Some(said)) => {
            if let Some(key) = said.unknown.first() {
                return Some(Some(Fault::UnknownKey(key.clone())));
            }
            match &said.words[index] {
                Err(fault) => Some(Some(fault.clone())),
                Ok(Some(false)) => Some(None),
                Ok(_) => None,
            }
        }
    }
}

fn look(around: &Around) -> Settings {
    let read = |place: &Place| -> Result<Option<Vec<u8>>, Fault> { text_of(place) };
    let owner = read(&around.owner).and_then(|text| text.as_deref().map(parse).transpose());
    let person = match &around.person {
        Some(place) => read(place),
        None => Err(Fault::NoHome),
    };
    let said = match &person {
        Ok(Some(text)) => parse(text).map(Some),
        Ok(None) => Ok(None),
        Err(fault) => Err(fault.clone()),
    };
    let state = |index: usize| {
        let mut allowed = false;
        let variable = around.variables[index].as_ref().filter(|v| !v.is_empty());
        let holder = if let Some(fault) = locked(&owner, index) {
            Holder::Owner(fault)
        } else if let Some(word) = variable {
            Holder::Variable(word != "forbidden")
        } else {
            match &said {
                Err(fault) => Holder::Broken(fault.clone()),
                Ok(None) => Holder::Nobody,
                Ok(Some(said)) => match &said.words[index] {
                    Err(fault) => Holder::Broken(fault.clone()),
                    Ok(None) => Holder::Nobody,
                    Ok(Some(word)) => {
                        allowed = *word;
                        Holder::Person
                    }
                },
            }
        };
        State {
            switch: Switch::ALL[index],
            allowed,
            holder,
        }
    };
    Settings {
        states: std::array::from_fn(state),
        unknown: said
            .ok()
            .flatten()
            .map(|said| said.unknown)
            .unwrap_or_default(),
        path: around.person.as_ref().map(Place::path),
        owner_path: around.owner.path(),
        seen: person.ok().flatten(),
    }
}

/// What counts now, and who decides it. For the screen, the command and a launch alike.
pub(crate) fn read() -> Settings {
    look(&Around::here())
}

impl Settings {
    fn state(&self, switch: Switch) -> &State {
        &self.states[switch as usize]
    }

    /// Whether KOVAN may do it now. The one place that knows that links need worktrees.
    pub(crate) fn in_effect(&self, switch: Switch) -> bool {
        self.state(switch).allowed
            && (switch != Switch::Links || self.state(Switch::Worktrees).allowed)
    }

    /// Who holds this switch, in words.
    pub(crate) fn held(&self, switch: Switch, lang: Lang) -> String {
        let person = self
            .path
            .as_deref()
            .map(|p| super::clean(&p.to_string_lossy()))
            .unwrap_or_default();
        let owner = super::clean(&self.owner_path.to_string_lossy());
        match &self.state(switch).holder {
            Holder::Nobody => Msg::SettingsNobody.text(lang).into(),
            Holder::Person => Msg::SettingsPerson.text(lang).into(),
            Holder::Broken(Fault::NoHome) => Fault::NoHome.text(lang),
            Holder::Broken(fault) => format!("{person}: {}", fault.text(lang)),
            Holder::Owner(None) => Msg::SettingsByOwner.text(lang).replace("{}", &owner),
            Holder::Owner(Some(fault)) => format!("{owner}: {}", fault.text(lang)),
            Holder::Variable(permission) => if *permission {
                Msg::SettingsVariableCannotAllow
            } else {
                Msg::SettingsByVariable
            }
            .text(lang)
            .replace("{}", switch.variable()),
        }
    }
}

fn refused(words: impl Into<String>) -> io::Error {
    io::Error::other(words.into())
}

/// Whether an agent stands above this process. A fence for the honest one: an agent that types into another pane, has a
/// server of its own or writes the file itself gets by. The mark of the pane is not asked: it outlives the agent, and
/// would shut out the person who types there next.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn agent_above() -> bool {
    let mut pid = std::process::id();
    for _ in 0..64 {
        match super::hook::parent(pid) {
            Some(above) if above > 1 && above != pid => pid = above,
            _ => return false,
        }
        if super::hook::is_agent(pid) {
            return true;
        }
    }
    // Nobody stands so deep by chance.
    true
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn agent_above() -> bool {
    false
}

/// Set one switch for the person. `seen` is the look that the person decided on.
pub(crate) fn change(
    switch: Switch,
    allow: bool,
    seen: &Settings,
    lang: Lang,
) -> io::Result<Settings> {
    require_person(lang, Msg::SettingsNoTerminal, Msg::SettingsAgentAbove)?;
    write(&Around::here(), switch, allow, seen, lang)
}

pub(crate) fn require_person(lang: Lang, terminal: Msg, agent: Msg) -> io::Result<()> {
    if !io::stdin().is_terminal() {
        return Err(refused(terminal.text(lang)));
    }
    if agent_above() {
        return Err(refused(agent.text(lang)));
    }
    Ok(())
}

fn write(
    around: &Around,
    switch: Switch,
    allow: bool,
    seen: &Settings,
    lang: Lang,
) -> io::Result<Settings> {
    let may = |now: &Settings| match now.state(switch).holder {
        Holder::Nobody | Holder::Person => Ok(()),
        _ => Err(refused(now.held(switch, lang))),
    };
    // Before a folder is made: whoever may not change it finds nothing new on the disk either.
    may(&look(around))?;
    let place = around
        .person
        .as_ref()
        .ok_or_else(|| refused(Fault::NoHome.text(lang)))?;
    let bad = |fault: Fault| refused(fault.text(lang));
    let dir = File::from(make_folder(place).map_err(bad)?);
    let _lock = hold(&dir, lang)?;
    let dir: &OwnedFd = &dir.try_clone()?.into();
    // Under the lock, and through the folder that is locked.
    may(&look(around))?;
    let text = text_in(dir, place.owner).map_err(bad)?;
    if text != seen.seen {
        return Err(refused(Msg::SettingsChangedMeanwhile.text(lang)));
    }
    let next = edited(text.as_deref(), switch, allow).map_err(bad)?;
    if next.len() as u64 > LIMIT {
        return Err(bad(Fault::TooLarge));
    }
    let mut doubt = None;
    if text.as_deref() != Some(next.as_slice()) {
        doubt = put(dir, place.owner, &next).map_err(bad)?;
    }
    let now = look(around);
    if now.seen.as_deref() != Some(next.as_slice()) || now.state(switch).allowed != allow {
        return Err(refused(Msg::SettingsNotReadBack.text(lang)));
    }
    if let Some(fault) = doubt {
        let words = Msg::SettingsNotOnDisk.text(lang);
        return Err(refused(words.replace("{}", &fault.text(lang))));
    }
    Ok(now)
}

fn make_folder(place: &Place) -> Result<OwnedFd, Fault> {
    if let Some(dir) = folder(place)? {
        return Ok(dir);
    }
    // The home itself is never made.
    for path in [place.base.clone(), place.base.join(FOLDER)] {
        match at::mkdir(&path, Mode::RWXU) {
            Ok(()) | Err(Errno::EXIST) => {}
            Err(e) => return Err(unreadable(e)),
        }
    }
    folder(place)?.ok_or_else(|| unreadable(Errno::NOENT))
}

/// The lock on the folder, which stays the same when the file in it is another one.
fn hold(dir: &File, lang: Lang) -> io::Result<super::DirLock> {
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        match dir.try_lock() {
            Ok(()) => return Ok(super::DirLock(dir.try_clone()?)),
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(refused(Msg::SettingsBusy.text(lang)));
            }
        }
    }
}

/// The text with one word changed. Every other byte stays: notes, order, line ends and keys of a later KOVAN.
fn edited(text: Option<&[u8]>, switch: Switch, allow: bool) -> Result<Vec<u8>, Fault> {
    let word = if allow { "\"use\"" } else { "\"forbidden\"" };
    let Some(text) = text else {
        return Ok(format!(
            "# Settings of KOVAN. `kovan settings` shows what counts and who decides it.\n{} = {word}\n",
            switch.key()
        )
        .into_bytes());
    };
    let old = std::str::from_utf8(text).map_err(|_| Fault::NotToml)?;
    let table = DeTable::parse(old).map_err(|_| Fault::NotToml)?;
    let mut new = old.to_owned();
    if let Some(value) = table.get_ref().get(switch.key()) {
        new.replace_range(value.span(), word);
    } else {
        // At the top, before any table begins, and behind a mark of the byte order.
        let start = if old.starts_with('\u{feff}') { 3 } else { 0 };
        let end = if old.contains("\r\n") { "\r\n" } else { "\n" };
        new.insert_str(start, &format!("{} = {word}{end}", switch.key()));
    }
    // Read what it would say before it is written: this word is the new one, and each other switch says what it said.
    let (mut before, after) = (parse(text)?, parse(new.as_bytes())?);
    before.words[switch as usize] = Ok(Some(allow));
    if after.words != before.words || after.unknown != before.unknown {
        return Err(Fault::NotToml);
    }
    Ok(new.into_bytes())
}

/// The whole text into a file beside it, onto the disk, and into its place. Until then the old one counts, and a
/// fault means that it still does. Some: the new one counts, and only the disk has not confirmed its place.
fn put(dir: &OwnedFd, owner: u32, text: &[u8]) -> Result<Option<Fault>, Fault> {
    put_named(dir, owner, text, NEXT, FILE)
}

fn put_named(
    dir: &OwnedFd,
    owner: u32,
    text: &[u8],
    next: &str,
    name: &str,
) -> Result<Option<Fault>, Fault> {
    let flags =
        OFlags::RDWR | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let mut file = File::from(
        at::openat(dir, next, flags, Mode::RUSR | Mode::WUSR).map_err(|e| match e {
            Errno::LOOP | Errno::MLINK => Fault::Link,
            e => unreadable(e),
        })?,
    );
    // A writer that was killed may have left one. It is ours, and no second name of another file.
    let meta = file.metadata().map_err(unreadable)?;
    if !meta.is_file() || meta.uid() != owner || meta.nlink() != 1 {
        return Err(Fault::NotAFile);
    }
    let written = (|| {
        at::fchmod(&file, Mode::RUSR | Mode::WUSR)?;
        file.set_len(0)?;
        file.rewind()?;
        file.write_all(text)?;
        file.sync_all()?;
        at::renameat(dir, next, dir, name)?;
        Ok::<_, io::Error>(())
    })();
    written.map_err(unreadable)?;
    Ok(at::fsync(dir).err().map(unreadable))
}

/// Serialize a catalog edit with the other writers of the same directory.
/// The caller has finished asking the user before reaching this point.
pub(crate) fn save_modules(
    dir: OwnedFd,
    lang: Lang,
    check: impl Fn() -> io::Result<()>,
    bytes: &[u8],
    verify: impl Fn() -> io::Result<()>,
) -> io::Result<()> {
    let file = File::from(dir);
    let _lock = hold(&file, lang)?;
    let dir: OwnedFd = file.into();
    check()?;
    let owner = rustix::process::geteuid().as_raw();
    let result = put_named(&dir, owner, bytes, ".modules.next", "modules-v1.json")
        .map_err(|fault| refused(fault.text(lang)))?;
    verify()?;
    if let Some(fault) = result {
        return Err(refused(
            Msg::SettingsNotOnDisk
                .text(lang)
                .replace("{}", &fault.text(lang)),
        ));
    }
    Ok(())
}

pub(crate) fn run(args: &[&str]) -> io::Result<()> {
    let lang = Lang::from_env();
    match args {
        [] => {
            print!("{}", page(&read(), lang));
            Ok(())
        }
        ["--json"] => {
            println!("{}", json(&read()));
            Ok(())
        }
        // The page that a comma opens in Home, for whoever has a terminal for it alone.
        ["--screen"] => {
            if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                return Err(refused(Msg::SettingsScreenTerminal.text(lang)));
            }
            screen::open(lang)
        }
        [name, word @ ("use" | "forbidden")] if Switch::named(name).is_some() => {
            let switch = Switch::named(name).unwrap_or(Switch::Worktrees);
            let allow = *word == "use";
            let now = change(switch, allow, &read(), lang)?;
            print!("{}", page(&now, lang));
            if switch == Switch::Clipboard {
                let (words, more) = behind(allow, &running(), lang);
                println!("\n{words}");
                if let Some(more) = more {
                    println!("{more}");
                }
            }
            Ok(())
        }
        _ => Err(refused(Msg::SettingsUsage.text(lang))),
    }
}

/// The servers that run on the sockets of this account, as far as the clipboard goes. A server that stands still answers nobody and goes
/// on later, so what is not known counts as running.
struct Running {
    /// The socket of KOVAN's own, and whether that one hands copies on. None: it does not run.
    own: Option<(PathBuf, bool)>,
    /// Whether another one runs beside it.
    beside: bool,
}

/// The whole look takes no longer than this twice, however many sockets lie there: once for KOVAN's own, once for the others.
const LOOK: Duration = Duration::from_millis(300);

fn running() -> Running {
    match super::own_socket().as_deref() {
        Ok([flag, path]) if flag == "-S" => return running_at(std::path::Path::new(path)),
        // Nobody knows where it stands, so nothing is said of the user's own server.
        Err(_) => {
            return Running {
                own: None,
                beside: true,
            }
        }
        _ => {}
    }
    let folder = super::wire::folder(std::env::var_os("TMUX_TMPDIR")).ok();
    folder
        .and_then(|root| super::wire::named("kovan", &root))
        .map_or(
            Running {
                own: None,
                beside: false,
            },
            |socket| running_at(&socket),
        )
}

fn running_at(socket: &std::path::Path) -> Running {
    use std::os::unix::fs::FileTypeExt;
    let runs = |path: &std::path::Path, end: Instant| {
        if !std::fs::symlink_metadata(path).is_ok_and(|file| file.file_type().is_socket()) {
            return false;
        }
        let left = end.saturating_duration_since(Instant::now());
        let gone = [io::ErrorKind::ConnectionRefused, io::ErrorKind::NotFound];
        // No time at all would mean without an end.
        left.is_zero()
            || super::wire::connect(path, left).map_or_else(|e| !gone.contains(&e.kind()), |_| true)
    };
    let end = Instant::now() + LOOK;
    let own = runs(socket, end).then(|| {
        let mux = super::Mux {
            socket: vec!["-S".into(), socket.to_string_lossy().into_owned()],
            anchor: None,
        };
        let ask = ["-N", "show-options", "-sqv", "set-clipboard"];
        let left = end.saturating_duration_since(Instant::now());
        let word = mux.query_with_timeout(&ask, left);
        (socket.to_owned(), word.map_or(true, |word| word == "on"))
    });
    let end = Instant::now() + LOOK;
    let mut others = socket
        .parent()
        .and_then(|dir| dir.read_dir().ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != socket);
    Running {
        own,
        beside: others.any(|path| runs(&path, end)),
    }
}

/// A server that runs stays as it is, in both directions, and whoever changes the switch hears of it. The second one is for a command
/// alone: how to end it at once, or how to take in a server that KOVAN has not begun.
fn behind(allow: bool, running: &Running, lang: Lang) -> (String, Option<String>) {
    // KOVAN also begins servers on other sockets, and those cannot be told from the ones of a person.
    let settled = match &running.own {
        Some((_, on)) => !running.beside && *on == allow,
        None => !running.beside,
    };
    let words = match (allow, settled) {
        (true, true) => Msg::SettingsClipboardAllowed,
        (true, false) => Msg::SettingsClipboardLater,
        (false, true) => Msg::SettingsClipboardForbidden,
        (false, false) => Msg::SettingsClipboardStill,
    };
    if allow {
        let lines = || {
            Msg::SettingsClipboardInclude
                .text(lang)
                .replace("{}", &super::copies_by_hand())
        };
        return (words.text(lang).into(), running.beside.then(lines));
    }
    let stop = (!settled).then(|| {
        let quoted = |path: &std::path::Path| super::tmux_quote(&path.to_string_lossy());
        let socket = match &running.own {
            Some((socket, true)) => quoted(socket),
            _ => "SOCKET".into(),
        };
        let command = format!(
            "{} -S {socket} set-option -s set-clipboard external",
            quoted(crate::core_path())
        );
        Msg::SettingsClipboardStop
            .text(lang)
            .replace("{}", &command)
    });
    (words.text(lang).into(), stop)
}

fn page(now: &Settings, lang: Lang) -> String {
    let mut text = String::new();
    for state in &now.states {
        let word = if state.allowed {
            Msg::SettingsUse
        } else {
            Msg::SettingsForbidden
        };
        text += &format!(
            "{:<10} {:<10} {}",
            state.switch.key(),
            word.text(lang),
            now.held(state.switch, lang)
        );
        if state.allowed && !now.in_effect(state.switch) {
            text += &format!("; {}", Msg::SettingsNeedsWorktrees.text(lang));
        }
        text.push('\n');
    }
    if let Some(path) = &now.path {
        let path = super::clean(&path.to_string_lossy());
        text += &format!("{}\n", Msg::SettingsPath.text(lang).replace("{}", &path));
    }
    if !now.unknown.is_empty() {
        let keys = now.unknown.join(", ");
        text += &format!(
            "{}\n",
            Msg::SettingsNotKnown.text(lang).replace("{}", &keys)
        );
    }
    text += &flow::headline(&flow::read().summary(), lang);
    text.push('\n');
    text += Msg::FlowScope.text(lang);
    text.push('\n');
    text += Msg::SettingsLimit.text(lang);
    text.push('\n');
    text
}

fn json(now: &Settings) -> serde_json::Value {
    let switches: Vec<_> = now
        .states
        .iter()
        .map(|state| {
            let (held_by, fault) = match &state.holder {
                Holder::Nobody => ("nobody", None),
                Holder::Person => ("person", None),
                Holder::Broken(fault) => ("person", Some(fault)),
                Holder::Owner(fault) => ("owner", fault.as_ref()),
                Holder::Variable(_) => ("variable", None),
            };
            serde_json::json!({
                "name": state.switch.key(),
                "state": if state.allowed { "use" } else { "forbidden" },
                "in_effect": now.in_effect(state.switch),
                "held_by": held_by,
                "fault": fault.map(Fault::code),
                "variable": matches!(state.holder, Holder::Variable(_)).then(|| state.switch.variable()),
            })
        })
        .collect();
    serde_json::json!({
        "version": 1,
        "flow_auto_wake": flow::read().summary(),
        "path": now.path.as_deref().map(|p| p.to_string_lossy()),
        "owner_path": now.owner_path.to_string_lossy(),
        "switches": switches,
        "unknown": now.unknown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};
    use std::path::Path;

    /// A home and an /etc of its own, with real files. The next run uses the same names again.
    struct Ground(Around, PathBuf);
    fn ground(name: &str) -> Ground {
        let me = rustix::process::geteuid().as_raw();
        let root = std::env::temp_dir().join(format!(
            "kovan-settings-{me}-{}-{name}-{}",
            std::process::id(),
            super::super::lifecycle::now()
        ));
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("etc")).unwrap();
        let around = Around {
            person: Some(Place {
                base: root.join("home/.config"),
                owner: me,
            }),
            owner: Place {
                base: root.join("etc"),
                owner: me,
            },
            variables: [None, None, None],
        };
        Ground(around, root)
    }
    impl Ground {
        fn person(&self) -> &Place {
            self.0.person.as_ref().unwrap()
        }
        fn now(&self) -> Settings {
            look(&self.0)
        }
        fn set(&self, switch: Switch, allow: bool) -> io::Result<Settings> {
            write(&self.0, switch, allow, &self.now(), Lang::En)
        }
        fn both(&self) -> [(bool, Holder); 2] {
            let [worktrees, links, _] = self.now().states.map(|s| (s.allowed, s.holder));
            [worktrees, links]
        }
        fn text(&self) -> String {
            std::fs::read_to_string(self.person().path()).unwrap()
        }
    }
    impl Drop for Ground {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }
    fn lay(place: &Place, text: &str) {
        let dir = place.base.join(FOLDER);
        std::fs::create_dir_all(&dir).unwrap();
        mode(&dir, 0o700);
        std::fs::write(place.path(), text).unwrap();
        mode(&place.path(), 0o600);
    }
    fn mode(path: &Path, bits: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap();
    }
    const NO: (bool, Holder) = (false, Holder::Nobody);

    #[test]
    fn flow_owner_folder_wrong_uid_cannot_grant() {
        let mut g = ground("flow-uid");
        lay(&g.0.owner, "[flow]\nauto_wake = true\n");
        assert!(flow::policy(&g.0).on());
        let dir = folder(&g.0.owner).unwrap().unwrap();
        let different = g.0.owner.owner.wrapping_add(1);
        assert_eq!(
            open_own(&dir, FILE, false, different).unwrap_err(),
            Fault::Owner
        );
        g.0.owner.owner = different;
        let policy = flow::policy(&g.0);
        assert_eq!(policy.summary()["reason"], "wrong_owner");
        assert!(!policy.on());
    }

    #[test]
    fn flow_settings_coexist_with_personal_switches() {
        let g = ground("flow-settings");
        lay(
            &g.0.owner,
            "links = \"forbidden\"\n[flow]\nauto_wake = true\n",
        );
        lay(g.person(), "[flow]\nauto_wake = false\n");
        assert_eq!(flow::policy(&g.0).summary()["reason"], "personal_off");
        assert_eq!(g.both(), [NO, (false, Holder::Owner(None))]);
        g.set(Switch::Worktrees, true).unwrap();
        assert!(g.text().contains("[flow]\nauto_wake = false"));
        assert_eq!(flow::policy(&g.0).summary()["reason"], "personal_off");
        assert!(g.now().unknown.is_empty());
    }

    #[test]
    fn both_start_at_forbidden_and_a_look_writes_nothing() {
        let g = ground("start");
        assert_eq!(g.both(), [NO, NO]);
        assert!(!g.person().base.exists());
        // One is used, the other one is not.
        let now = g.set(Switch::Worktrees, true).unwrap();
        assert!(now.states[0].allowed && !now.states[1].allowed);
        assert_eq!(g.both(), [(true, Holder::Person), NO]);
        let bits = |p: &Path| std::fs::metadata(p).unwrap().mode() & 0o777;
        assert_eq!(bits(&g.person().path()), 0o600);
        assert_eq!(bits(&g.person().base.join(FOLDER)), 0o700);
        assert!(!g.person().base.join(FOLDER).join(NEXT).exists());
        g.set(Switch::Worktrees, false).unwrap();
        assert_eq!(g.both(), [(false, Holder::Person), NO]);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_forbids_with_its_reason() {
        let use_all = "worktrees = \"use\"\nlinks = \"use\"\nclipboard = \"use\"\n";
        for (text, fault) in [
            ("worktrees = ", Fault::NotToml),
            ("worktrees = \"use\"\nworktrees = \"use\"\n", Fault::NotToml),
        ] {
            let g = ground("words");
            lay(g.person(), text);
            assert_eq!(
                g.both()[0],
                (false, Holder::Broken(fault.clone())),
                "{text}"
            );
            assert_eq!(g.both()[1], (false, Holder::Broken(fault)), "{text}");
            assert!(g.set(Switch::Links, true).is_err());
            assert_eq!(g.text(), text, "a broken file is not written over");
        }
        // Another word breaks its own switch and leaves the other one alone.
        for word in [
            "\"Use\"",
            "\"allowed\"",
            "\"\"",
            "true",
            "1",
            "[\"use\"]",
            "{ a = 1 }",
        ] {
            let g = ground("word");
            lay(
                g.person(),
                &format!("worktrees = {word}\nlinks = \"use\"\n"),
            );
            assert_eq!(
                g.both()[0],
                (false, Holder::Broken(Fault::UnknownWord)),
                "{word}"
            );
            assert_eq!(g.both()[1], (true, Holder::Person), "{word}");
            assert!(g.set(Switch::Worktrees, true).is_err(), "{word}");
        }
        type Spoil = fn(&Place);
        let spoiled: [(Spoil, Fault); 8] = [
            (|p| mode(&p.path(), 0o620), Fault::OthersWrite),
            (|p| mode(&p.path(), 0o602), Fault::OthersWrite),
            (|p| mode(&p.base.join(FOLDER), 0o720), Fault::OthersWrite),
            (
                |p| std::fs::write(p.path(), vec![b'#'; LIMIT as usize + 1]).unwrap(),
                Fault::TooLarge,
            ),
            (
                |p| {
                    std::fs::rename(p.path(), p.base.join("there")).unwrap();
                    symlink(p.base.join("there"), p.path()).unwrap();
                },
                Fault::Link,
            ),
            (
                |p| {
                    std::fs::rename(p.base.join(FOLDER), p.base.join("there")).unwrap();
                    symlink(p.base.join("there"), p.base.join(FOLDER)).unwrap();
                },
                Fault::Link,
            ),
            (
                |p| {
                    std::fs::rename(p.path(), p.base.join("there")).unwrap();
                    std::fs::create_dir(p.path()).unwrap();
                },
                Fault::NotAFile,
            ),
            (
                |p| {
                    std::fs::rename(p.path(), p.base.join("there")).unwrap();
                    let made = std::process::Command::new("mkfifo")
                        .args(["-m", "600"])
                        .arg(p.path())
                        .status();
                    assert!(made.unwrap().success());
                },
                Fault::NotAFile,
            ),
        ];
        for (n, (spoil, fault)) in spoiled.into_iter().enumerate() {
            for owners in [false, true] {
                let g = ground("spoiled");
                lay(g.person(), use_all);
                assert!(g.now().states.iter().all(|s| s.allowed));
                let holder = if owners {
                    lay(&g.0.owner, use_all);
                    assert!(g.now().states.iter().all(|s| s.allowed));
                    spoil(&g.0.owner);
                    Holder::Owner(Some(fault.clone()))
                } else {
                    spoil(g.person());
                    Holder::Broken(fault.clone())
                };
                assert_eq!(
                    g.both(),
                    [(false, holder.clone()), (false, holder)],
                    "{n} {owners}"
                );
                assert!(g.set(Switch::Links, false).is_err(), "{n} {owners}");
            }
        }
    }

    #[test]
    fn a_file_of_somebody_else_does_not_count() {
        let mut g = ground("owner");
        lay(g.person(), "worktrees = \"use\"\n");
        lay(&g.0.owner, "worktrees = \"use\"\n");
        g.0.owner.owner += 1;
        assert_eq!(g.both()[0], (false, Holder::Owner(Some(Fault::Owner))));
        g.0.owner.base = g.1.join("nothing");
        assert_eq!(g.both()[0], (true, Holder::Person));
        g.0.person.as_mut().unwrap().owner += 1;
        assert_eq!(g.both()[0], (false, Holder::Broken(Fault::Owner)));
        g.0.person = None;
        assert_eq!(g.both()[0], (false, Holder::Broken(Fault::NoHome)));
    }

    #[test]
    fn the_owner_and_a_variable_only_make_it_stricter() {
        let mut g = ground("strict");
        // The word "use" of the owner allows nothing.
        lay(&g.0.owner, "worktrees = \"use\"\nlinks = \"use\"\n");
        assert_eq!(g.both(), [NO, NO]);
        lay(g.person(), "worktrees = \"use\"\nlinks = \"use\"\n");
        assert!(g.both().iter().all(|(allowed, _)| *allowed));
        lay(&g.0.owner, "worktrees = \"forbidden\"\n");
        assert_eq!(
            g.both(),
            [(false, Holder::Owner(None)), (true, Holder::Person)]
        );
        let now = g.now();
        assert!(now.states[1].allowed && Switch::ALL.iter().all(|s| !now.in_effect(*s)));
        let before = g.text();
        assert!(g.set(Switch::Worktrees, true).is_err());
        assert_eq!(g.text(), before);
        // A lock with a slip of the pen, and one for something that comes later: both hold everything.
        for text in ["worktree = \"forbidden\"\n", "later = 1\n", "worktrees"] {
            lay(&g.0.owner, text);
            for (allowed, holder) in g.both() {
                assert!(
                    !allowed && matches!(holder, Holder::Owner(Some(_))),
                    "{text}"
                );
            }
        }
        lay(&g.0.owner, "");
        for (word, held) in [
            ("forbidden", Some(false)),
            ("use", Some(true)),
            ("0", Some(true)),
            ("", None),
        ] {
            g.0.variables = [Some(word.into()), None, None];
            let expected = match held {
                Some(permission) => (false, Holder::Variable(permission)),
                None => (true, Holder::Person),
            };
            assert_eq!(g.both(), [expected, (true, Holder::Person)], "{word:?}");
            assert_eq!(g.set(Switch::Worktrees, true).is_err(), held.is_some());
        }
    }

    #[test]
    fn the_clipboard_is_a_switch_of_its_own() {
        let mut g = ground("clipboard");
        let on = |g: &Ground| g.now().in_effect(Switch::Clipboard);
        assert!(!on(&g), "as it comes");
        // Needs no other one, and takes none with it.
        let now = g.set(Switch::Clipboard, true).unwrap();
        assert!(on(&g) && !now.states[0].allowed && !now.states[1].allowed);
        g.set(Switch::Worktrees, true).unwrap();
        g.set(Switch::Worktrees, false).unwrap();
        assert!(on(&g));
        for word in ["forbidden", "use"] {
            g.0.variables[2] = Some(word.into());
            assert!(!on(&g), "a variable never allows: {word}");
        }
        g.0.variables[2] = None;
        lay(&g.0.owner, "clipboard = \"forbidden\"\n");
        assert!(!on(&g) && g.set(Switch::Clipboard, true).is_err());
        lay(&g.0.owner, "");
        g.set(Switch::Clipboard, false).unwrap();
        assert!(!on(&g));
    }

    #[test]
    fn whoever_turns_the_clipboard_hears_what_runs_on() {
        let run = |beside, own: Option<bool>| Running {
            own: own.map(|on| ("/t/tmux-1/kovan".into(), on)),
            beside,
        };
        for lang in [Lang::En, Lang::Tr] {
            let says = |allow, running: Running| behind(allow, &running, lang);
            // Nothing runs, or only KOVAN's own as it is wanted now.
            for (allow, beside, own, words) in [
                (true, false, None, Msg::SettingsClipboardAllowed),
                (true, false, Some(true), Msg::SettingsClipboardAllowed),
                (true, false, Some(false), Msg::SettingsClipboardLater),
                (false, false, None, Msg::SettingsClipboardForbidden),
                (false, false, Some(false), Msg::SettingsClipboardForbidden),
            ] {
                let said = says(allow, run(beside, own));
                assert_eq!(said, (words.text(lang).into(), None), "{allow} {beside}");
            }
            // Another server can be one of a person, and KOVAN says what to type there. It has nothing in it that is left to fill in.
            for own in [None, Some(true), Some(false)] {
                let (words, more) = says(true, run(true, own));
                assert_eq!(words, Msg::SettingsClipboardLater.text(lang));
                let more = more.unwrap();
                assert!(more.ends_with(&crate::mux::copies_by_hand()) && !more.contains("{}"));
            }
            // To forbid ends nothing that runs. The way to do that now names the server where it is known.
            for (beside, own, socket) in [
                (false, Some(true), "-S '/t/tmux-1/kovan' "),
                (true, Some(true), "-S '/t/tmux-1/kovan' "),
                (true, Some(false), "-S SOCKET "),
                (true, None, "-S SOCKET "),
            ] {
                let (words, stop) = says(false, run(beside, own));
                assert_eq!(words, Msg::SettingsClipboardStill.text(lang));
                let stop = stop.unwrap();
                assert!(stop.contains(socket), "{stop}");
                assert!(stop.ends_with("set-option -s set-clipboard external"));
            }
        }
    }

    /// Servers that let nobody in: their queue is full and nobody takes anything out of it. macOS refuses such a connection at once.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_server_that_stands_still_counts_as_running_and_holds_nobody_up() {
        use rustix::net::{AddressFamily, SocketAddrUnix, SocketType};
        use std::os::unix::net::{UnixListener, UnixStream};
        let root = std::env::temp_dir().join(format!("kovan-still-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let own = root.join("kovan");
        let still = |path: &Path| {
            let server =
                rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None).unwrap();
            // Another test begins a program meanwhile. It must not hold this server open behind us.
            rustix::io::fcntl_setfd(&server, rustix::io::FdFlags::CLOEXEC).unwrap();
            rustix::net::bind(&server, &SocketAddrUnix::new(path).unwrap()).unwrap();
            rustix::net::listen(&server, 0).unwrap();
            (server, UnixStream::connect(path).unwrap())
        };
        let look = || {
            let begun = Instant::now();
            let found = running_at(&own);
            assert!(begun.elapsed() < LOOK * 3, "{:?}", begun.elapsed());
            (found.own.map(|(_, on)| on), found.beside)
        };
        // A program that another test is starting has a copy of each socket until it runs, so one that we have closed can answer a
        // moment longer.
        let nobody = || {
            let end = Instant::now() + Duration::from_secs(5);
            while look().1 && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(10));
            }
            look()
        };
        assert_eq!(look(), (None, false), "nothing there");
        // What an ended server leaves behind, and what is no socket.
        for n in 0..40 {
            drop(UnixListener::bind(root.join(format!("ended{n}"))).unwrap());
        }
        std::fs::write(root.join("notes"), "").unwrap();
        std::fs::create_dir(root.join("folder")).unwrap();
        assert_eq!(nobody(), (None, false), "nobody behind them");
        let own_one = still(&own);
        assert_eq!(look(), (Some(true), false), "it can go on later");
        let others: Vec<_> = (0..20)
            .map(|n| still(&root.join(format!("still{n}"))))
            .collect();
        assert_eq!(look(), (Some(true), true));
        drop(own_one);
        std::fs::remove_file(&own).unwrap();
        assert_eq!(look(), (None, true));
        drop(others);
        assert_eq!(nobody(), (None, false));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn growing_edit_preserves_file_at_size_limit() {
        let g = ground("limit");
        let prefix = "worktrees = \"use\"\nlinks = \"use\"\n#";
        let original = format!("{prefix}{}", "x".repeat(LIMIT as usize - prefix.len()));
        lay(g.person(), &original);
        let before = g.both();
        assert!(before.iter().all(|s| s.0));
        assert!(g.set(Switch::Links, false).is_err());
        let after = g.text();
        assert_eq!(after.len(), original.len());
        assert_eq!(after, original);
        assert_eq!(g.both(), before);

        // An edit that fits exactly is still allowed.
        lay(g.person(), &original[..original.len() - 6]);
        g.set(Switch::Links, false).unwrap();
        assert_eq!(g.text().len(), LIMIT as usize);
    }

    #[test]
    fn one_word_changes_and_every_other_byte_stays() {
        let g = ground("bytes");
        for (before, after) in [
            ("links='use' # mine\n", "links=\"forbidden\" # mine\n"),
            (
                "# note\r\nlinks = \"use\"\r\n\r\n[later]\r\nlinks = \"use\"\r\n",
                "# note\r\nlinks = \"forbidden\"\r\n\r\n[later]\r\nlinks = \"use\"\r\n",
            ),
            ("\"links\" = \"\"\"use\"\"\"", "\"links\" = \"forbidden\""),
            ("later = 1", "links = \"forbidden\"\nlater = 1"),
            (
                "\r\n[later]\r\nx = 1\r\n",
                "links = \"forbidden\"\r\n\r\n[later]\r\nx = 1\r\n",
            ),
            ("", "links = \"forbidden\"\n"),
            ("\u{feff}a = 1\n", "\u{feff}links = \"forbidden\"\na = 1\n"),
        ] {
            lay(g.person(), before);
            g.set(Switch::Links, false).unwrap();
            assert_eq!(g.text(), after);
            // The same word once more is no new file.
            let inode = std::fs::metadata(g.person().path()).unwrap().ino();
            g.set(Switch::Links, false).unwrap();
            assert_eq!(std::fs::metadata(g.person().path()).unwrap().ino(), inode);
        }
    }

    #[test]
    fn a_change_on_an_old_look_is_refused() {
        let g = ground("look");
        let empty = g.now();
        g.set(Switch::Links, true).unwrap();
        let before = g.text();
        let e = write(&g.0, Switch::Worktrees, true, &empty, Lang::En).unwrap_err();
        assert_eq!(e.to_string(), Msg::SettingsChangedMeanwhile.text(Lang::En));
        assert_eq!(g.text(), before);
        // Many at once: each one counts or is refused, and the file is whole at every look.
        std::thread::scope(|s| {
            for n in 0..8 {
                let g = &g;
                s.spawn(move || {
                    for k in 0..20 {
                        let switch = Switch::ALL[(n + k) % 2];
                        let _ = g.set(switch, k % 3 == 0);
                        let now = g.now();
                        assert!(now
                            .states
                            .iter()
                            .all(|s| s.holder != Holder::Broken(Fault::NotToml)));
                        assert!(now.seen.is_some(), "never without a file");
                    }
                });
            }
        });
    }

    #[test]
    fn what_a_killed_writer_left_is_used_again_and_a_planted_name_is_not() {
        let g = ground("left");
        lay(g.person(), "links = \"use\"\n");
        let next = g.person().base.join(FOLDER).join(NEXT);
        std::fs::write(&next, "worktrees = \"use\"\nlinks = \"use\"\nhalf a li").unwrap();
        assert_eq!(g.both()[0], NO);
        g.set(Switch::Links, false).unwrap();
        assert_eq!(g.text(), "links = \"forbidden\"\n");
        assert!(!next.exists());
        // A link, and a second name of another file: neither is written into.
        let other = g.1.join("other");
        std::fs::write(&other, "keep").unwrap();
        symlink(&other, &next).unwrap();
        assert!(g.set(Switch::Links, true).is_err());
        std::fs::remove_file(&next).unwrap();
        std::fs::hard_link(&other, &next).unwrap();
        assert!(g.set(Switch::Links, true).is_err());
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "keep");
        assert_eq!(g.text(), "links = \"forbidden\"\n");
    }
}
