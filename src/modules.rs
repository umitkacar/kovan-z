//! `kovan modules --json`: which modules this person has added, and whether each of them answers.
//!
//! A module is a program by itself. KOVAN starts none that does not stand in the person's own list, by its whole path and its sum,
//! and asks it for one line about itself. `kovan modules count` asks one that offers it for a second line, a number: how many
//! messages wait. `kovan modules questions`, `turns` and `recent` ask for some more, each for its own: how questions stand, which
//! next step open tasks wait for, and what the last day has brought. KOVAN receives no message, no title, no sender and no length.
//! A module runs with the rights of the account like any other program: the checks here say WHICH program is started, not what it
//! does.
use rustix::{
    fd::OwnedFd,
    fs::{fstat, open, openat, FileType, Mode, OFlags, Stat},
    process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions},
};
use serde::{de, ser::SerializeMap, Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fmt,
    fs::{self, File},
    io::{self, Read},
    os::unix::{ffi::OsStrExt, process::CommandExt},
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

mod edit;
pub(crate) use edit::edit;

const LIST: &str = ".config/kovan/modules-v1.json";
/// The list, and one line of an answer.
const LINE: usize = 65_536;
const PROGRAM: usize = 16 << 20;
const WORDS: usize = 2048;
const MOST: usize = 32;
/// From the start of the program until it has ended.
/// The trials have more time: many of them start Python in the same moment, and on a busy Mac one of them came too late for 2 s.
const HELLO: Duration = Duration::from_secs(if cfg!(test) { 6 } else { 2 });
const RUNTIME: &str = "/usr/bin/python3";
const MAJOR: u64 = 1;
const SCHEMA: &str = "kovan.modules/1";
/// What KOVAN asks for behind hello, each only of a module that offers it.
const UNREAD: &str = "unread";
const MOST_COUNTED: u64 = 999_999;

/// Some numbers that a module says of itself as a whole, for all names in it together.
#[derive(Debug)]
pub(crate) struct Kind {
    /// What the module offers in `counts`, what it is asked for, and the word behind `kovan modules`.
    word: &'static str,
    schema: &'static str,
    /// Why there is none, when the module is ready and does not offer it.
    not_offered: &'static str,
    /// For a person who has written it otherwise than it is meant.
    what: &'static str,
    fields: &'static [&'static str],
}

static SUMMARIES: [Kind; 3] = [
    Kind {
        word: "questions",
        schema: "kovan.modules.questions/1",
        not_offered: "no-questions",
        what: "the questions of one module",
        fields: &["waiting", "unhandled", "newer"],
    },
    Kind {
        word: "turns",
        schema: "kovan.modules.turns/1",
        not_offered: "no-turns",
        what: "the next steps of the tasks in one module",
        fields: &[
            "assign",
            "submit",
            "attach_evidence",
            "review",
            "resubmit",
            "close",
        ],
    },
    Kind {
        word: "recent",
        schema: "kovan.modules.recent/1",
        not_offered: "no-recent",
        what: "the last day of one module",
        fields: &["decisions", "posts_24h", "replies_24h"],
    },
];

/// What a module itself says about an operation for this person. That it is ready says nothing of it. KOVAN knows no plan and judges none: it
/// passes the word on, and where a module has not said one plainly the word is `unknown`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Access {
    Allowed,
    PlanRequired,
    Unknown,
}

/// The reason for a number that is not there. `access` has the same with a low line, as the states have.
const PLAN: &str = "plan-required";
/// A module that was asked ends with this, and with one line, when the operation wants a plan. The number alone says nothing: another program that
/// a module has started may end with it, too.
const WANTS_A_PLAN: i32 = 6;

/// Every operation that KOVAN can ask for, always in this order.
fn operations() -> impl Iterator<Item = &'static str> {
    std::iter::once(UNREAD).chain(SUMMARIES.iter().map(|kind| kind.word))
}

pub(crate) fn summary_of(word: &str) -> Option<&'static Kind> {
    SUMMARIES.iter().find(|kind| kind.word == word)
}

fn home() -> io::Result<PathBuf> {
    if !cfg!(target_os = "linux") {
        return Err(io::Error::other(
            "modules are read on Linux alone for now: a Mac brings no program that could run one",
        ));
    }
    crate::account::home().ok_or_else(|| io::Error::other("this account has no home"))
}

fn in_the_list(e: io::Error) -> io::Error {
    io::Error::new(e.kind(), format!("the list of modules, ~/{LIST}: {e}"))
}

pub(crate) fn run() -> io::Result<()> {
    let rows = all(Path::new("/"), &home()?).map_err(in_the_list)?;
    println!("{}", serde_json::to_string(&rows)?);
    // For the person at the terminal: which folder, which file. A page has the fixed word in `why`.
    for row in &rows {
        if let Some(note) = &row.note {
            eprintln!("kovan: {}: {note}", row.name);
        }
    }
    Ok(())
}

/// How many messages wait, for one name or for all together. The exit status: 0 with an answer, also when the number is not known;
/// 2 when no module and nobody can have such a name.
pub(crate) fn count(name: &str, label: Option<&str>) -> io::Result<u8> {
    if !is_name(name) {
        eprintln!(
            "kovan: a module's name is mesh- and what it is, in small letters, digits and hyphens"
        );
        return Ok(2);
    }
    if !label.is_none_or(is_label) {
        eprintln!("kovan: a name begins with a letter or a digit; then letters, digits, - and _ follow, 48 at most, none with an accent");
        return Ok(2);
    }
    let answer = counted(Path::new("/"), &home()?, name, label).map_err(in_the_list)?;
    println!("{}", serde_json::to_string(&answer)?);
    Ok(0)
}

/// The numbers of one kind, for all names together. The exit status is as for `count`.
pub(crate) fn summary(kind: &'static Kind, name: &str, more: &[&str]) -> io::Result<u8> {
    if !is_name(name) || !more.is_empty() {
        let (what, word) = (kind.what, kind.word);
        eprintln!("kovan: {what}, of all names together: kovan modules {word} mesh-NAME --json");
        return Ok(2);
    }
    let answer = summed(Path::new("/"), &home()?, kind, name).map_err(in_the_list)?;
    println!("{}", serde_json::to_string(&answer)?);
    Ok(0)
}

/// `unread` is None when it is not known, and `why` says why: that is another thing than 0.
#[derive(Debug, Serialize)]
struct Count {
    module: String,
    r#as: Option<String>,
    state: &'static str,
    why: Option<&'static str>,
    access: Access,
    unread: Option<u64>,
}

/// The numbers and how long they took, or why there are none: then each of them is null, and the time too.
#[derive(Debug)]
struct Summary {
    kind: &'static Kind,
    module: String,
    state: &'static str,
    access: Access,
    known: Result<(u64, Vec<u64>), &'static str>,
}

impl Serialize for Summary {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let known = self.known.as_ref().ok();
        let mut all = serializer.serialize_map(None)?;
        all.serialize_entry("schema", self.kind.schema)?;
        all.serialize_entry("module", &self.module)?;
        all.serialize_entry("state", self.state)?;
        all.serialize_entry("why", &self.known.as_ref().err())?;
        all.serialize_entry("access", &self.access)?;
        // The whole call, hello included. It is not `age_ms` of the list.
        all.serialize_entry("elapsed_ms", &known.map(|(elapsed, _)| elapsed))?;
        for (n, field) in self.kind.fields.iter().enumerate() {
            all.serialize_entry(field, &known.and_then(|(_, numbers)| numbers.get(n)))?;
        }
        all.end()
    }
}

fn counted(ground: &Path, home: &Path, name: &str, label: Option<&str>) -> io::Result<Count> {
    let (state, access, number) = behind_hello(ground, home, name, UNREAD, "no-count", |entry| {
        let mut words = vec!["count"];
        if let Some(label) = label {
            words.extend(["--as", label]);
        }
        numbers(home, name, entry, &words, &[UNREAD])
    })?;
    Ok(Count {
        module: name.to_owned(),
        r#as: label.map(str::to_owned),
        state: state.words()[0],
        why: number.as_ref().err().copied(),
        access,
        unread: number.ok().and_then(|all| all.first().copied()),
    })
}

fn summed(ground: &Path, home: &Path, kind: &'static Kind, name: &str) -> io::Result<Summary> {
    let begun = Instant::now();
    let (state, access, all) =
        behind_hello(ground, home, name, kind.word, kind.not_offered, |entry| {
            numbers(home, name, entry, &[kind.word], kind.fields)
        })?;
    Ok(Summary {
        kind,
        module: name.to_owned(),
        state: state.words()[0],
        access,
        known: all.map(|numbers| (millis(begun), numbers)),
    })
}

fn millis(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX >> 11)
}

/// Asks one module of the list who it is, and then `ask`s it for what it offers as `word`. With its state goes whether it allows that, and the
/// answer, or why there is none: `not_offered`, when it does not offer that. What wants a plan by its own word is not asked.
fn behind_hello<T>(
    ground: &Path,
    home: &Path,
    name: &str,
    word: &str,
    not_offered: &'static str,
    ask: impl FnOnce(&Entry) -> Result<T, &'static str>,
) -> io::Result<(State, Access, Result<T, &'static str>)> {
    let not_there = || {
        let text = format!("{name} does not stand in it");
        io::Error::new(io::ErrorKind::NotFound, text)
    };
    let list = book(ground, home)?;
    let entry = list.get(name).ok_or_else(not_there)?;
    let mut asked = look(ground, home, &list, Some(name))?;
    // Whether what it needs is there, only the others can say.
    if asked
        .iter()
        .any(|one| one.state == State::DependencyMissing)
    {
        asked = look(ground, home, &list, None)?;
    }
    let one = asked
        .into_iter()
        .find(|one| one.name == name)
        .ok_or_else(not_there)?;
    let access = one.access(word);
    Ok(if one.state != State::Ready {
        (one.state, access, Err(one.state.words()[1]))
    } else if !one.counts.contains(&word) {
        (one.state, access, Err(not_offered))
    } else if access == Access::PlanRequired {
        (one.state, access, Err(PLAN))
    } else {
        // The list and the program are looked at anew: only the one that has said hello is asked, and only while the person has it on.
        let now = book(ground, home)?;
        let now = now.get(name).ok_or_else(not_there)?;
        if now == entry && is_the_one(ground, entry) {
            let answer = ask(entry);
            // The word has changed since its hello. It counts for this answer alone.
            let changed = matches!(&answer, Err(why) if *why == PLAN);
            let access = if changed {
                Access::PlanRequired
            } else {
                access
            };
            (one.state, access, answer)
        } else {
            let other = if now.enabled {
                State::Missing(Lack::Changed)
            } else {
                State::Disabled
            };
            (other, Access::Unknown, Err(other.words()[1]))
        }
    })
}

fn is_the_one(ground: &Path, entry: &Entry) -> bool {
    let path = Path::new(&entry.path);
    whole(ground, path, PROGRAM).is_ok_and(|program| {
        format!("{:x}", Sha256::digest(&program.bytes)) == entry.sha256
            && program.stands(ground, path)
    })
}

/// The numbers that the module says to `words`, one for each of `fields` and nothing else, or why there are none.
fn numbers(
    home: &Path,
    name: &str,
    entry: &Entry,
    words: &[&str],
    fields: &[&str],
) -> Result<Vec<u64>, &'static str> {
    let path = Path::new(&entry.path);
    let folder = path.parent().ok_or("no-answer")?;
    let words = [&[offers(name).ok_or("no-answer")?], words, &["--json"]].concat();
    let line = match told(Path::new(RUNTIME), home, folder, path, &words) {
        Ok((Some(0), line)) => line,
        Ok((Some(WANTS_A_PLAN), line)) if wants_a_plan(&line) => return Err(PLAN),
        _ => return Err("no-answer"),
    };
    let Some(Value::Object(said)) = one_line(&line) else {
        return Err("not-understood");
    };
    let number = |field: &&str| {
        said.get(*field)
            .and_then(Value::as_u64)
            .filter(|number| said.len() == fields.len() && *number <= MOST_COUNTED)
            .ok_or("not-understood")
    };
    fields.iter().map(number).collect()
}

fn wants_a_plan(line: &[u8]) -> bool {
    one_line(line) == Some(serde_json::json!({"access": "plan_required"}))
}

/// A name that anybody can write, and it goes to the module as a word of its own. It cannot be taken for an option.
fn is_label(label: &str) -> bool {
    label.len() <= 48
        && label.starts_with(|c: char| c.is_ascii_alphanumeric())
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn all(ground: &Path, home: &Path) -> io::Result<Vec<Row>> {
    Ok(look(ground, home, &book(ground, home)?, None)?
        .into_iter()
        .map(Asked::row)
        .collect())
}

/// The person's list. Below `ground` each folder is checked. It is the root, but for the tests.
fn book(ground: &Path, home: &Path) -> io::Result<BTreeMap<String, Entry>> {
    let list = home.join(LIST);
    // Nobody has added one, and then nobody has to know who can write into which folder. Whatever else keeps KOVAN from the list
    // is an error, and never "none".
    if fs::symlink_metadata(&list).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
        return Ok(BTreeMap::new());
    }
    listed(&whole(ground, &list, LINE)?.bytes)
}

/// Asks every module in the list, or `only` one.
fn look(
    ground: &Path,
    home: &Path,
    list: &BTreeMap<String, Entry>,
    only: Option<&str>,
) -> io::Result<Vec<Asked>> {
    let asked: Vec<_> = thread::scope(|scope| {
        let each: Vec<_> = list
            .iter()
            .filter(|(name, _)| only.is_none_or(|only| only == name.as_str()))
            .map(|(name, entry)| {
                let around = around(home, list, name, entry);
                scope.spawn(move || ask(ground, home, name, entry, around))
            })
            .collect();
        each.into_iter().map(|one| one.join()).collect()
    });
    let mut asked = asked
        .into_iter()
        .map(|one| one.map_err(|_| io::Error::other("a module could not be asked")))
        .collect::<io::Result<Vec<_>>>()?;
    meet(&mut asked);
    Ok(asked)
}

/// The folder of a module, which holds `active` with the program and `data`. None when the path names no module, and for the home
/// and all above it, where every module lies.
fn folder_of<'a>(home: &Path, name: &str, entry: &'a Entry) -> Option<&'a Path> {
    let path = Path::new(&entry.path);
    let active = path.parent().filter(|dir| dir.ends_with("active"))?;
    let named = path.file_name()? == format!("{name}.pyz").as_str();
    active
        .parent()
        .filter(|folder| named && !home.starts_with(folder))
}

/// The folder of another module in the list that this one lies in. A copy of that one would carry this one's data as well, and
/// whoever puts the copy back would undo what this one has written since.
fn around(
    home: &Path,
    list: &BTreeMap<String, Entry>,
    name: &str,
    entry: &Entry,
) -> Option<PathBuf> {
    let own = folder_of(home, name, entry)?;
    list.iter()
        .filter(|(other, _)| *other != name)
        .filter_map(|(other, entry)| folder_of(home, other, entry))
        .find(|folder| own.starts_with(folder))
        .map(Path::to_owned)
}

/// A module that needs another one is ready when that one is. Only what is missing stays in `needs`. Two that need each other are
/// never ready: none of them comes first.
fn meet(asked: &mut [Asked]) {
    loop {
        let ready: Vec<String> = asked
            .iter()
            .filter(|one| one.state == State::Ready)
            .map(|one| format!("{}/{MAJOR}", one.name))
            .collect();
        let mut more = false;
        for one in asked.iter_mut() {
            if one.state != State::DependencyMissing {
                continue;
            }
            one.needs.retain(|need| !ready.contains(need));
            if one.needs.is_empty() {
                one.state = State::Ready;
                more = true;
            }
        }
        if !more {
            return;
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    sha256: String,
    enabled: bool,
}

fn listed(text: &[u8]) -> io::Result<BTreeMap<String, Entry>> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct List {
        version: u64,
        modules: BTreeMap<String, Entry>,
    }
    // First as a whole: a map would keep the last of two entries with one name.
    let once: Once = serde_json::from_slice(text)?;
    let list: List = serde_json::from_value(once.0)?;
    let hex =
        |sum: &str| sum.len() == 64 && sum.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if list.version != 1
        || list.modules.len() > MOST
        || !list.modules.iter().all(|(name, entry)| {
            is_name(name) && hex(&entry.sha256) && is_plain(Path::new(&entry.path))
        })
    {
        return Err(io::Error::other("not a list that this KOVAN knows"));
    }
    Ok(list.modules)
}

/// `mesh-` and what it is, which is also the capability that it has to offer.
fn offers(name: &str) -> Option<&str> {
    name.strip_prefix("mesh-").filter(|rest| is_word(rest))
}

fn is_name(name: &str) -> bool {
    offers(name).is_some()
}

fn is_word(word: &str) -> bool {
    word.len() <= 48
        && word.starts_with(|c: char| c.is_ascii_lowercase())
        && word
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

/// Absolute, and each part is a name.
fn is_plain(path: &Path) -> bool {
    path.is_absolute()
        && path
            .as_os_str()
            .as_bytes()
            .split(|b| *b == b'/')
            .skip(1)
            .all(|part| !matches!(part, b"" | b"." | b".."))
}

/// One JSON value in which no object names a field twice.
struct Once(Value);

impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: de::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any;
        impl<'de> de::Visitor<'de> for Any {
            type Value = Once;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("JSON")
            }
            fn visit_bool<E>(self, v: bool) -> Result<Once, E> {
                Ok(Once(v.into()))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Once, E> {
                Ok(Once(v.into()))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Once, E> {
                Ok(Once(v.into()))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Once, E> {
                Ok(Once(v.into()))
            }
            fn visit_str<E>(self, v: &str) -> Result<Once, E> {
                Ok(Once(v.into()))
            }
            fn visit_unit<E>(self) -> Result<Once, E> {
                Ok(Once(Value::Null))
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut from: A) -> Result<Once, A::Error> {
                let mut all = vec![];
                while let Some(Once(one)) = from.next_element()? {
                    all.push(one);
                }
                Ok(Once(all.into()))
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut from: A) -> Result<Once, A::Error> {
                let mut all = Map::new();
                while let Some((name, Once(one))) = from.next_entry::<String, Once>()? {
                    if all.insert(name, one).is_some() {
                        return Err(de::Error::custom("a field stands there twice"));
                    }
                }
                Ok(Once(all.into()))
            }
        }
        from.deserialize_any(Any)
    }
}

/// A file as it was read, and what says later that it is still the same one.
struct Whole {
    file: File,
    bytes: Vec<u8>,
    stat: Stat,
}

impl Whole {
    /// Whether `path` still leads to these bytes.
    fn stands(&self, ground: &Path, path: &Path) -> bool {
        let same = |now: Stat| {
            (now.st_dev, now.st_ino, now.st_size, now.st_nlink)
                == (self.stat.st_dev, self.stat.st_ino, self.stat.st_size, 1)
                && (now.st_mtime, now.st_mtime_nsec)
                    == (self.stat.st_mtime, self.stat.st_mtime_nsec)
                && (now.st_ctime, now.st_ctime_nsec)
                    == (self.stat.st_ctime, self.stat.st_ctime_nsec)
        };
        fstat(&self.file).is_ok_and(same)
            && at(ground, path)
                .and_then(|there| Ok(fstat(&there)?))
                .is_ok_and(same)
    }
}

/// Why KOVAN does not start the program that the list names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lack {
    NotThere,
    /// Another program than the one that was added: each update of a module, and also what somebody else may have put there.
    Changed,
    /// Others can write into a folder on the way.
    OpenFolder,
    /// Not a file of this person alone, or a link on the way.
    NotPrivate,
    /// Not of the form that a module has, `…/active/NAME.pyz`. The list is written by hand.
    WrongPath,
    /// It is the person's own file, and reading it went wrong, or it is far too long.
    Unreadable,
}

#[derive(Debug)]
struct Refusal(Lack, PathBuf, String);

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.2)
    }
}

impl std::error::Error for Refusal {}

fn refuse(lack: Lack, place: &Path, text: String) -> io::Error {
    io::Error::other(Refusal(lack, place.to_owned(), text))
}

/// Which of them it is, and the place: the folder or the file that somebody has to look at.
fn lack_of(error: &io::Error, path: &Path) -> (Lack, PathBuf) {
    match error.get_ref().and_then(|e| e.downcast_ref::<Refusal>()) {
        Some(Refusal(lack, place, _)) => (*lack, place.clone()),
        None if error.kind() == io::ErrorKind::NotFound => (Lack::NotThere, path.to_owned()),
        None => (Lack::Unreadable, path.to_owned()),
    }
}

/// Opens `path` step by step. No step follows a link, and nobody but this user and root may write into a folder on the way: with
/// that nobody else can put another file there. An access list grants no more than the bits of the group show, so these say it all.
fn at(ground: &Path, path: &Path) -> io::Result<OwnedFd> {
    let below = path.strip_prefix(ground).map_err(io::Error::other)?;
    let me = rustix::process::geteuid().as_raw();
    let way = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut dir = open(ground, way | OFlags::DIRECTORY, Mode::empty())?;
    let mut here = ground.to_owned();
    let step = |here: &Path, part: &std::ffi::OsStr, error: rustix::io::Errno| {
        let place = here.join(part);
        match error {
            rustix::io::Errno::LOOP | rustix::io::Errno::NOTDIR => refuse(
                Lack::NotPrivate,
                &place,
                format!("{} is a link, and KOVAN follows none here", place.display()),
            ),
            rustix::io::Errno::NOENT => refuse(
                Lack::NotThere,
                &place,
                format!("{} is not there", place.display()),
            ),
            other => refuse(
                Lack::Unreadable,
                &place,
                format!("{}: {}", place.display(), io::Error::from(other)),
            ),
        }
    };
    let mut parts = below.components().peekable();
    while let Some(Component::Normal(part)) = parts.next() {
        let info = fstat(&dir)?;
        if ![0, me].contains(&info.st_uid) || info.st_mode & 0o022 != 0 {
            return Err(refuse(
                Lack::OpenFolder,
                &here,
                format!("others can write into {}", here.display()),
            ));
        }
        if parts.peek().is_none() {
            // A pipe under that name must not hold us up.
            return openat(&dir, part, way | OFlags::NONBLOCK, Mode::empty())
                .map_err(|e| step(&here, part, e));
        }
        dir = openat(&dir, part, way | OFlags::DIRECTORY, Mode::empty())
            .map_err(|e| step(&here, part, e))?;
        here.push(part);
    }
    Err(io::Error::other("not the name of a file"))
}

/// A file of this user that nobody else can read or write, with one name, and at most `most` bytes long.
fn whole(ground: &Path, path: &Path, most: usize) -> io::Result<Whole> {
    let file = at(ground, path)?;
    let stat = fstat(&file)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_uid != rustix::process::geteuid().as_raw()
        || stat.st_mode & 0o077 != 0
        || stat.st_nlink != 1
    {
        return Err(refuse(
            Lack::NotPrivate,
            path,
            format!(
                "{} has to be a file with one name that you alone can read and write",
                path.display()
            ),
        ));
    }
    let file = File::from(file);
    let mut bytes = vec![];
    (&file).take(most as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > most {
        return Err(io::Error::other("it is too long"));
    }
    Ok(Whole { file, bytes, stat })
}

/// What came of one module. `state`, `why` and `action` go together, so only one of them is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ready,
    Disabled,
    /// The program was started, or should have been, and no whole answer came.
    Unavailable,
    /// It has ended well and said something, and KOVAN can make nothing of it. Asking again would not help.
    NotUnderstood,
    /// No program here could run it: none at all, or one that is too old for this module.
    NoRuntime,
    /// It is not where the list says, or not the one that the list means.
    Missing(Lack),
    ModuleTooOld,
    HostTooOld,
    DependencyMissing,
}

impl State {
    fn words(self) -> [&'static str; 3] {
        match self {
            State::Ready => ["ready", "ok", "disable"],
            State::Disabled => ["disabled", "disabled", "enable"],
            State::Unavailable => ["unavailable", "no-answer", "retry"],
            State::NoRuntime => ["unavailable", "no-runtime", "install_runtime"],
            State::Missing(Lack::NotThere) => ["missing", "not-there", "repair"],
            State::Missing(Lack::Changed) => ["missing", "changed", "repair"],
            State::Missing(Lack::OpenFolder) => ["missing", "open-folder", "repair"],
            State::Missing(Lack::NotPrivate) => ["missing", "not-private", "repair"],
            State::Missing(Lack::WrongPath) => ["missing", "wrong-path", "repair"],
            State::Missing(Lack::Unreadable) => ["missing", "not-readable", "repair"],
            State::NotUnderstood => ["unavailable", "not-understood", "update_module"],
            State::ModuleTooOld => ["module_too_old", "update-module", "update_module"],
            State::HostTooOld => ["host_too_old", "update-host", "update_host"],
            State::DependencyMissing => ["dependency_missing", "needs", "install_dependency"],
        }
    }
}

#[derive(Debug)]
struct Asked {
    name: String,
    state: State,
    major: Option<u64>,
    version: Option<String>,
    needs: Vec<String>,
    leaves: Option<Vec<String>>,
    /// Which of the numbers known here it offers.
    counts: Vec<&'static str>,
    /// What it has said of them: allowed, or that it wants a plan.
    said: Vec<(&'static str, Access)>,
    words: Option<Value>,
    note: Option<String>,
    place: Option<PathBuf>,
    /// When the answer was whole.
    heard: Option<Instant>,
}

#[derive(Debug, Serialize)]
struct Row {
    schema: &'static str,
    fixture: bool,
    observation: Option<()>,
    name: String,
    profile: &'static str,
    identity: &'static str,
    host_major: u64,
    module_major: Option<u64>,
    version: Option<String>,
    state: &'static str,
    why: &'static str,
    action: &'static str,
    usable: bool,
    /// What `why` is about, for `missing`: the folder that is open to others, the link, or the program.
    place: Option<String>,
    /// The same as `why`, with the place, for a person.
    #[serde(skip)]
    note: Option<String>,
    /// Whether the module holds nothing. KOVAN has asked for its name and not for its content, so it does not know.
    empty: Option<bool>,
    needs: Vec<String>,
    /// Whose settings hold an entry of the module now; None when it was not asked or gave no whole answer. To switch the module
    /// off in the list does not take that entry out.
    leaves: Option<Vec<String>>,
    capabilities: Vec<String>,
    /// `unread`: `kovan modules count` can ask it. The others: `kovan modules` with that very word can. Nothing is counted for this list.
    counts: Vec<&'static str>,
    /// Each operation that KOVAN can ask for, and what the module says of it.
    access: BTreeMap<&'static str, Access>,
    pane_input: bool,
    view: bool,
    reaches: Option<&'static str>,
    age_ms: Option<u64>,
    display: Option<Value>,
}

impl Asked {
    /// Only a module that is ready now and offers the operation can say something of it.
    fn access(&self, word: &str) -> Access {
        let ready = self.state == State::Ready && self.counts.contains(&word);
        self.said
            .iter()
            .find(|(one, _)| ready && *one == word)
            .map_or(Access::Unknown, |(_, access)| *access)
    }

    fn row(self) -> Row {
        let access = operations().map(|word| (word, self.access(word))).collect();
        let [state, why, action] = self.state.words();
        let usable = self.state == State::Ready;
        let offered = offers(&self.name).filter(|_| usable).map(str::to_owned);
        Row {
            schema: SCHEMA,
            fixture: false,
            observation: None,
            profile: "personal-local",
            identity: "label",
            host_major: MAJOR,
            module_major: self.major,
            version: self.version.filter(|_| usable),
            state,
            why,
            action,
            usable,
            empty: None,
            needs: self.needs,
            leaves: self.leaves,
            capabilities: offered.into_iter().collect(),
            counts: if usable { self.counts } else { vec![] },
            access,
            pane_input: false,
            view: false,
            reaches: usable.then_some("this-computer"),
            age_ms: self.heard.filter(|_| usable).map(millis),
            display: self.words,
            note: self.note,
            place: self.place.map(|place| place.display().to_string()),
            name: self.name,
        }
    }
}

fn ask(ground: &Path, home: &Path, name: &str, entry: &Entry, around: Option<PathBuf>) -> Asked {
    let mut asked = Asked {
        name: name.to_owned(),
        state: if entry.enabled {
            State::Missing(Lack::NotThere)
        } else {
            State::Disabled
        },
        major: None,
        version: None,
        needs: vec![],
        leaves: None,
        counts: vec![],
        said: vec![],
        words: None,
        note: None,
        place: None,
        heard: None,
    };
    let lacks = |mut asked: Asked, (lack, place): (Lack, PathBuf), note: String| {
        if entry.enabled {
            asked.state = State::Missing(lack);
            asked.note = Some(note);
            asked.place = Some(place);
        }
        asked.words = None;
        asked
    };
    let changed = format!(
        "{} is not the program that you added",
        Path::new(&entry.path).display()
    );
    let path = Path::new(&entry.path);
    let here = |lack| (lack, path.to_owned());
    let Some(folder) = folder_of(home, name, entry).and(path.parent()) else {
        let wanted =
            format!("the list has to name a file active/{name}.pyz in a folder of its own");
        return lacks(asked, here(Lack::WrongPath), wanted);
    };
    if let Some(other) = around {
        let wanted = "a module needs a folder of its own, and not one inside another module's";
        return lacks(asked, (Lack::WrongPath, other), wanted.into());
    }
    let program = match whole(ground, path, PROGRAM) {
        Ok(program) => program,
        Err(e) => return lacks(asked, lack_of(&e, path), e.to_string()),
    };
    if format!("{:x}", Sha256::digest(&program.bytes)) != entry.sha256 {
        return lacks(asked, here(Lack::Changed), changed);
    }
    asked.words = words(&program.bytes);
    if !entry.enabled {
        return asked;
    }
    if !program.stands(ground, path) {
        return lacks(asked, here(Lack::Changed), changed);
    }
    asked.state = State::Unavailable;
    let data = folder.with_file_name("data");
    match told(Path::new(RUNTIME), home, folder, path, &["hello"]) {
        Ok((Some(0), line)) if !line.is_empty() => {
            asked.state = State::NotUnderstood;
            read(&mut asked, &line, &data);
        }
        // It cannot read what a newer one has written.
        Ok((Some(5), _)) => asked.state = State::ModuleTooOld,
        Ok((Some(4), _)) => asked.state = State::NoRuntime,
        Err(e) if e.kind() == io::ErrorKind::NotFound => asked.state = State::NoRuntime,
        _ => {}
    }
    asked.heard = Some(Instant::now());
    asked
}

/// The exit status and what it has written. An error when it did not end in time, or wrote too much.
fn told(
    runtime: &Path,
    home: &Path,
    folder: &Path,
    program: &Path,
    words: &[&str],
) -> io::Result<(Option<i32>, Vec<u8>)> {
    let begun = Instant::now();
    let mut command = Command::new(runtime);
    command
        // By itself: no variable, no folder and no package of this person's Python changes what is run.
        .arg("-ISB")
        .arg(program)
        .args(words)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C.UTF-8")
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // With whatever it starts, so that all of it ends together.
        .process_group(0);
    bound_to_us(&mut command);
    let mut child = command.spawn()?;
    let mut from = child.stdout.take().expect("piped");
    let (tell, hear) = mpsc::channel();
    thread::spawn(move || {
        let mut text = vec![];
        let read = from.by_ref().take(LINE as u64 + 1).read_to_end(&mut text);
        let _ = tell.send(read.map(|_| text));
    });
    let text = hear.recv_timeout(HELLO);
    let ended = text.is_ok() && has_ended(&child, begun);
    // It is collected behind this: until then the number of the group is its own.
    if let Some(pid) = number(&child) {
        let _ = kill_process_group(pid, Signal::KILL);
    }
    let status = child.wait()?;
    match text {
        Ok(Ok(text)) if ended && text.len() <= LINE => Ok((status.code(), text)),
        Ok(Err(e)) => Err(e),
        _ => Err(io::ErrorKind::TimedOut.into()),
    }
}

fn number(child: &Child) -> Option<Pid> {
    i32::try_from(child.id()).ok().and_then(Pid::from_raw)
}

fn has_ended(child: &Child, begun: Instant) -> bool {
    let Some(pid) = number(child) else {
        return false;
    };
    loop {
        let look = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
        match waitid(WaitId::Pid(pid), look) {
            Ok(Some(_)) => return true,
            Ok(None) if begun.elapsed() < HELLO => thread::sleep(Duration::from_millis(5)),
            _ => return false,
        }
    }
}

/// What KOVAN itself has inherited, for example the lock of a script, stays with KOVAN. And when somebody ends KOVAN by force, as a
/// window does that is closed meanwhile, the module ends with the thread that waits for it.
#[cfg(target_os = "linux")]
fn bound_to_us(command: &mut Command) {
    use rustix::process::{getpid, getppid, set_parent_process_death_signal};
    let us = getpid();
    const AT_EXEC: libc::c_uint = 4; // CLOSE_RANGE_CLOEXEC
                                     // SAFETY: three system calls that take numbers, between fork and exec; they take no lock and no memory.
    unsafe {
        command.pre_exec(move || {
            set_parent_process_death_signal(Some(Signal::KILL))?;
            // We may have gone before that was said.
            if getppid() != Some(us) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if libc::syscall(
                libc::SYS_close_range,
                3 as libc::c_uint,
                libc::c_uint::MAX,
                AT_EXEC,
            ) != 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
fn bound_to_us(_: &mut Command) {}

/// What the module says of itself. A field that this KOVAN does not know is passed over; one that it knows has to be right.
fn read(asked: &mut Asked, line: &[u8], data: &Path) {
    let Some(Value::Object(said)) = one_line(line) else {
        return;
    };
    let text = |field: &str| said.get(field).and_then(Value::as_str);
    if text("name") != Some(&asked.name) {
        return;
    }
    let major = text("contract")
        .and_then(|contract| contract.strip_prefix("mesh.module/"))
        .filter(|number| *number == "0" || !number.starts_with(['0', '+']))
        .and_then(|number| number.parse::<u64>().ok());
    match major {
        Some(MAJOR) => {}
        // Another major can mean another thing with every field, so none of them is read.
        Some(other) => {
            asked.major = Some(other);
            asked.state = if other > MAJOR {
                State::HostTooOld
            } else {
                State::ModuleTooOld
            };
            return;
        }
        None => return,
    }
    let no = |field: &str| said.get(field) == Some(&Value::Bool(false));
    if text("data").map(Path::new) != Some(data)
        || text("profile") != Some("personal-local")
        || text("identity") != Some("label")
        || text("reaches") != Some("this-computer")
        || !["requires_core", "pane_input", "view"].into_iter().all(no)
        || said
            .get("uses")
            .and_then(Value::as_array)
            .is_none_or(|all| !all.is_empty())
    {
        return;
    }
    let Some(version) = text("version").filter(|version| is_version(version)) else {
        return;
    };
    let Some(schema) = said.get("data_schema").and_then(Value::as_u64) else {
        return;
    };
    let Some(needs) = names(said.get("needs"), |one| {
        one.split_once('/').is_some_and(|(name, major)| {
            is_name(name)
                && major.len() <= 4
                && major.bytes().all(|b| b.is_ascii_digit())
                && !major.is_empty()
                && (major == "0" || !major.starts_with('0'))
        })
    }) else {
        return;
    };
    let Some(leaves) = names(said.get("leaves"), is_word) else {
        return;
    };
    let Some(can) = names(said.get("capabilities"), is_word) else {
        return;
    };
    if !can
        .iter()
        .any(|one| Some(one.as_str()) == offers(&asked.name))
    {
        return;
    }
    // A module of before says nothing of it. Whoever says something has to say it rightly; a word that is new here is passed over.
    let counts = match said.get("counts") {
        None => vec![],
        list => match names(list, is_word) {
            Some(counts) => counts,
            None => return,
        },
    };
    if schema != 1 {
        asked.state = State::HostTooOld;
        return;
    }
    asked.major = major;
    asked.version = Some(version.to_owned());
    asked.state = if needs.is_empty() {
        State::Ready
    } else {
        State::DependencyMissing
    };
    asked.needs = needs;
    asked.leaves = Some(leaves);
    asked.counts = operations()
        .filter(|known| counts.iter().any(|one| one == known))
        .collect();
    // Unlike the fields above, a slip here does not take the module away: what it has not said plainly is not known, and that opens nothing.
    asked.said = operations()
        .filter_map(
            |word| match said.get("access")?.as_object()?.get(word)?.as_str()? {
                "allowed" => Some((word, Access::Allowed)),
                "plan_required" => Some((word, Access::PlanRequired)),
                _ => None,
            },
        )
        .collect();
}

/// One line with its end, and nothing behind it.
fn one_line(line: &[u8]) -> Option<Value> {
    let body = line.strip_suffix(b"\n")?;
    if body.contains(&b'\n') {
        return None;
    }
    serde_json::from_slice::<Once>(body).ok().map(|once| once.0)
}

/// A list of words of one kind, each once.
fn names(list: Option<&Value>, right: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let mut all: Vec<String> = vec![];
    for one in list?.as_array()? {
        let one = one.as_str().filter(|one| right(one))?;
        if all.len() == MOST || all.iter().any(|had| had == one) {
            return None;
        }
        all.push(one.to_owned());
    }
    Some(all)
}

/// `1.2.3`, and behind a hyphen what a trial version is called.
fn is_version(version: &str) -> bool {
    let (numbers, trial) = version.split_once('-').unwrap_or((version, "0"));
    let parts: Vec<_> = numbers.split('.').collect();
    version.len() <= 64
        && parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        && !trial.is_empty()
        && trial
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.'))
}

/// Title and sentence in both languages, out of `display.json` inside the program whose sum was right. All of it is as it has to
/// be, or the page shows the bare name.
fn words(program: &[u8]) -> Option<Value> {
    let said = serde_json::from_slice::<Once>(member(program, b"display.json")?)
        .ok()?
        .0;
    let languages = said.as_object()?;
    let right = |one: &Value, most: usize| {
        one.as_str()
            .is_some_and(|text| text.len() <= most && !text.trim().is_empty() && is_harmless(text))
    };
    let whole = languages.len() == 2
        && ["en", "tr"].iter().all(|language| {
            languages
                .get(*language)
                .and_then(Value::as_object)
                .is_some_and(|one| {
                    one.len() == 2
                        && one.get("title").is_some_and(|title| right(title, 48))
                        && one
                            .get("summary")
                            .is_some_and(|summary| right(summary, 180))
                })
        });
    whole.then_some(said)
}

/// No control, no sign that turns or hides text, no blank but the plain one, and nothing that a page could take for markup.
fn is_harmless(text: &str) -> bool {
    static NOT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"[\p{C}\p{Zl}\p{Zp}<>&]|[\p{Zs}--\x20]").expect("a fixed pattern")
    });
    !NOT.is_match(text)
}

/// A small file that lies in the archive as it is, not packed. Anything out of the ordinary is None.
fn member<'a>(archive: &'a [u8], wanted: &[u8]) -> Option<&'a [u8]> {
    optional_member(archive, wanted).flatten()
}

// A valid archive with no optional description is distinct from an unreadable one.
fn optional_member<'a>(archive: &'a [u8], wanted: &[u8]) -> Option<Option<&'a [u8]>> {
    let two = |at: usize| {
        Some(usize::from(u16::from_le_bytes(
            archive.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let four = |at: usize| {
        usize::try_from(u32::from_le_bytes(
            archive.get(at..at + 4)?.try_into().ok()?,
        ))
        .ok()
    };
    let sign = |at: usize, kind: &[u8; 2]| {
        archive
            .get(at..at + 4)?
            .strip_prefix(b"PK")?
            .eq(kind)
            .then_some(())
    };
    // Where the list of the archive lies stands in its last 22 bytes when nobody has put a remark behind it.
    let last = archive.len().checked_sub(22)?;
    sign(last, b"\x05\x06")?;
    let count = two(last + 10)?;
    let mut at = four(last + 16)?;
    if at.checked_add(four(last + 12)?)? != last || two(last + 20)? != 0 {
        return None;
    }
    let mut found = None;
    for _ in 0..count {
        sign(at, b"\x01\x02")?;
        let long = two(at + 28)?;
        if archive.get(at + 46..at + 46 + long)? == wanted {
            let plain_file = matches!(four(at + 38)? >> 28, 0 | 8);
            let size = four(at + 24)?;
            if found.is_some()
                || !plain_file
                || two(at + 10)? != 0
                || size != four(at + 20)?
                || size > WORDS
            {
                return None;
            }
            let own = four(at + 42)?;
            sign(own, b"\x03\x04")?;
            let name = own + 30;
            let body = name + two(own + 26)? + two(own + 28)?;
            if two(own + 8)? != 0 || archive.get(name..name + two(own + 26)?)? != wanted {
                return None;
            }
            found = Some(archive.get(body..body + size)?);
        }
        at += 46 + long + two(at + 30)? + two(at + 32)?;
    }
    (at == last).then_some(found)
}

#[cfg(test)]
#[path = "modules_tests.rs"]
mod tests;
