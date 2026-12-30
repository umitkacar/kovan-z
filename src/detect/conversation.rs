//! Which conversation an agent has open. A Codex is asked in `records`; a Claude Code tells it in the small file that it keeps about itself: `sessions/PID.json` in its folder.
//! That file is no promised interface. Everything in it is held against what the system says of the process, and whatever does
//! not fit is no answer: then a person chooses from the program's own list, as without this file. No text of a conversation is read.
use super::{launcher, records};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

const LIMIT: u64 = 64 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Told {
    pid: u32,
    /// On Linux the clock ticks of `/proc/PID/stat`, on macOS the hour as `ps -o lstart=` has it in UTC,
    /// whatever the zone of the computer or of the shell is. Both as text.
    proc_start: String,
    session_id: String,
    cwd: PathBuf,
}

/// Only the form that both programs give them. The word goes into a line that a person types into a shell.
pub(crate) fn is_id(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(at, b)| match at {
            8 | 13 | 18 | 23 => b == b'-',
            _ => matches!(b, b'0'..=b'9' | b'a'..=b'f'),
        })
}

/// Where this person's Claude Code keeps its things. One that was begun with another folder is not found there.
fn home() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".claude")))
        .filter(|dir| dir.is_absolute())
}

/// The conversation of the agent in this pane, when it can be opened again there. That of a Claude Code belongs to its `folder`.
pub(crate) fn of(agent: &str, pane_pid: u32, folder: &Path) -> Option<String> {
    match agent {
        "claude" => of_claude(pane_pid, folder),
        "codex" => records::of(pane_pid),
        _ => None,
    }
}

fn of_claude(pane_pid: u32, folder: &Path) -> Option<String> {
    let (pid, started) = launcher::subject(pane_pid)?;
    told(&home()?, pid, started, folder)
}

/// Whether this conversation of an agent in this folder is still kept, where the agent of this person would look for it now.
pub(crate) fn is_kept(agent: &str, id: &str, folder: &Path) -> bool {
    let there = |home: PathBuf| {
        let path = home.join("projects").join(project(folder)?);
        plain(&path.join(format!("{id}.jsonl")))
    };
    match agent {
        "claude" => home().and_then(there).is_some_and(|(_, len)| len > 0),
        "codex" => records::is_kept(id),
        _ => false,
    }
}

/// How many living agents of this person have each conversation open now, in this server, in another one or in no tmux at all.
/// Two that go on with the same one would write into each other's words.
pub(crate) fn open() -> HashMap<String, usize> {
    let mut open = home().map_or_else(HashMap::new, |home| open_in(&home, launcher::began));
    records::open(&mut open);
    open
}

fn open_in(home: &Path, began: impl Fn(u32) -> Option<u64>) -> HashMap<String, usize> {
    let mut open = HashMap::new();
    let files = fs::read_dir(home.join("sessions")).into_iter().flatten();
    for file in files.flatten() {
        let name = file.file_name();
        let pid = name.to_str().and_then(|name| name.strip_suffix(".json"));
        let told = pid.and_then(|pid| {
            let pid = pid.parse().ok()?;
            says(home, pid, began(pid)?)
        });
        if let Some(told) = told {
            *open.entry(told.session_id).or_insert(0) += 1;
        }
    }
    open
}

/// The record of the conversation that the Claude Code in this pane has open.
pub(super) fn record(pane_pid: u32) -> Option<(PathBuf, File)> {
    let (pid, started) = launcher::subject(pane_pid)?;
    let home = home()?;
    let path = kept(&home, &says(&home, pid, started)?)?;
    let (file, _) = plain(&path)?;
    Some((path, file))
}

fn told(home: &Path, pid: u32, started: u64, folder: &Path) -> Option<String> {
    let told = says(home, pid, started).filter(|told| told.cwd == folder)?;
    // A conversation in which nobody has said a word is not kept, and nothing could be opened again.
    let there = plain(&kept(home, &told)?).is_some_and(|(_, len)| len > 0);
    there.then_some(told.session_id)
}

/// Where the record of its conversation belongs.
fn kept(home: &Path, told: &Told) -> Option<PathBuf> {
    let folder = home.join("projects").join(project(&told.cwd)?);
    Some(folder.join(format!("{}.jsonl", told.session_id)))
}

/// A file of this person, and no link or pipe in its place.
pub(super) fn plain(path: &Path) -> Option<(File, u64)> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    let ours = meta.is_file() && meta.uid() == rustix::process::geteuid().as_raw();
    ours.then_some((file, meta.len()))
}

/// What this very process says of itself.
fn says(home: &Path, pid: u32, started: u64) -> Option<Told> {
    let (file, len) = plain(&home.join(format!("sessions/{pid}.json")))?;
    if len > LIMIT {
        return None;
    }
    let mut data = vec![];
    file.take(LIMIT).read_to_end(&mut data).ok()?;
    let told: Told = serde_json::from_slice(&data).ok()?;
    // A number is given out again. The start says whether this file is about the process that runs now.
    let same = told.pid == pid && began(&told.proc_start, started);
    (same && is_id(&told.session_id)).then_some(told)
}

/// Whether the text means this start, which `launcher` has in clock ticks on Linux and in microseconds of the calendar on macOS.
fn began(text: &str, started: u64) -> bool {
    if cfg!(target_os = "macos") {
        // To the second.
        hour(started / 1_000_000).is_some_and(|hour| hour == text.trim())
    } else {
        text.parse() == Ok(started)
    }
}

/// `Thu Jan  1 00:00:00 1970`, in UTC.
fn hour(seconds: u64) -> Option<String> {
    let seconds = libc::time_t::try_from(seconds).ok()?;
    // SAFETY: all zeros is a value of this record of numbers, and its pointer to a name may be null.
    let mut parts: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both point to values that live across the call.
    if unsafe { libc::gmtime_r(&raw const seconds, &raw mut parts) }.is_null() {
        return None;
    }
    let of = |names: &str, at: libc::c_int| {
        let at = usize::try_from(at).ok()? * 3;
        names.get(at..at + 3).map(str::to_owned)
    };
    Some(format!(
        "{} {} {:>2} {:02}:{:02}:{:02} {}",
        of("SunMonTueWedThuFriSat", parts.tm_wday)?,
        of("JanFebMarAprMayJunJulAugSepOctNovDec", parts.tm_mon)?,
        parts.tm_mday,
        parts.tm_hour,
        parts.tm_min,
        parts.tm_sec,
        parts.tm_year + 1900
    ))
}

/// The folder below `projects` that belongs to a working folder.
fn project(folder: &Path) -> Option<String> {
    let name = folder.to_str()?;
    Some(
        name.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";

    /// A folder as Claude Code has it, with one session that says `text`.
    fn home_with(name: &str, text: &str) -> PathBuf {
        let home =
            std::env::temp_dir().join(format!("kovan-conversation-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("sessions")).unwrap();
        fs::create_dir_all(home.join("projects/-w-a-b")).unwrap();
        fs::write(home.join("sessions/77.json"), text).unwrap();
        fs::write(home.join(format!("projects/-w-a-b/{ID}.jsonl")), "{}\n").unwrap();
        home
    }
    /// A start as this system has it, and as Claude Code writes it here.
    fn start(n: u64) -> (u64, String) {
        if cfg!(target_os = "macos") {
            (n * 1_000_000, format!("\"{}\"", hour(n).unwrap()))
        } else {
            (n, format!("\"{n}\""))
        }
    }
    fn said(pid: &str, start: &str, id: &str, cwd: &str) -> String {
        format!(
            r#"{{"pid":{pid},"procStart":{start},"sessionId":"{id}","cwd":"{cwd}","status":"idle","later":[1]}}"#
        )
    }

    #[test]
    fn the_conversation_of_this_very_process_in_this_folder() {
        let folder = Path::new("/w/a_b");
        let (start, text) = start(4200);
        let right = said("77", &text, ID, "/w/a_b");
        let home = home_with("right", &right);
        assert_eq!(told(&home, 77, start, folder).as_deref(), Some(ID));
        // Another process, one that had the number before, and another folder.
        assert_eq!(told(&home, 78, start, folder), None);
        assert_eq!(told(&home, 77, start + 1_000_000, folder), None);
        assert_eq!(told(&home, 77, start, Path::new("/w/a-b")), None);
        // Nobody has said a word in it.
        fs::remove_file(home.join(format!("projects/-w-a-b/{ID}.jsonl"))).unwrap();
        assert_eq!(told(&home, 77, start, folder), None);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn whatever_does_not_fit_is_no_answer() {
        let folder = Path::new("/w/a_b");
        let (start, text) = start(4200);
        for (name, told_) in [
            ("empty", String::new()),
            ("half", "{\"pid\":77,".into()),
            ("pid", said("78", &text, ID, "/w/a_b")),
            ("number", said("77", "4200", ID, "/w/a_b")),
            (
                "date",
                said("77", "\"Wed Dec 30 17:00:00 2026\"", ID, "/w/a_b"),
            ),
            ("id", said("77", &text, "../../x", "/w/a_b")),
            (
                "long",
                said("77", &text, ID, "/w/a_b") + &" ".repeat(70_000),
            ),
        ] {
            let home = home_with(name, &told_);
            assert_eq!(told(&home, 77, start, folder), None, "{name}");
            fs::remove_dir_all(&home).unwrap();
        }
    }

    #[test]
    fn only_the_living_ones_count_and_each_once() {
        const OTHER: &str = "1b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";
        let home = home_with("open", &said("77", &start(4200).1, ID, "/w/a_b"));
        for (pid, at, id) in [("78", 5000, ID), ("79", 6000, OTHER), ("80", 7000, OTHER)] {
            let text = said(pid, &start(at).1, id, "/elsewhere");
            fs::write(home.join(format!("sessions/{pid}.json")), text).unwrap();
        }
        fs::write(home.join("sessions/notes.json"), "{}").unwrap();
        // 79 has ended, and its number belongs to another program now; 80 is there.
        let began = |pid| match pid {
            77 => Some(start(4200).0),
            78 => Some(start(5000).0),
            79 => Some(start(6001).0),
            80 => Some(start(7000).0),
            _ => None,
        };
        let open = open_in(&home, began);
        assert_eq!((open.len(), open[ID], open[OTHER]), (2, 2, 1));
        assert!(open_in(&home, |_| None).is_empty());
        assert!(open_in(Path::new("/nowhere"), began).is_empty());
        fs::remove_dir_all(&home).unwrap();
        // This very process lives, and nobody has the number 0.
        assert!(launcher::began(std::process::id()).is_some());
        assert_eq!(launcher::began(0), None);
    }

    #[test]
    fn a_zone_does_not_change_the_hour_of_a_start() {
        // What a true Claude Code wrote on a Mac about a start in this second, in Istanbul, in New York and in UTC alike.
        assert_eq!(
            hour(1_798_660_768).as_deref(),
            Some("Wed Dec 30 19:59:28 2026")
        );
        // The zone belongs to a whole process, so this row looks at itself again in a process of another zone.
        const AGAIN: &str = "KOVAN_TEST_ZONE_AGAIN";
        if std::env::var_os(AGAIN).is_some() {
            return;
        }
        let name = "detect::conversation::tests::a_zone_does_not_change_the_hour_of_a_start";
        for zone in ["<+03>-3", "<-05>5"] {
            let seen = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name])
                .env("TZ", zone)
                .env(AGAIN, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&seen.stdout);
            assert!(
                seen.status.success() && said.contains("1 passed"),
                "{zone}: {said}"
            );
        }
    }

    #[test]
    fn the_hour_of_a_start_is_written_as_ps_writes_it() {
        // Days of one digit and of two, in summer and in winter.
        for seconds in [
            1_796_083_205_u64,
            1_798_653_600,
            1_782_864_000,
            1_783_641_599,
        ] {
            let form = "+%a %b %e %H:%M:%S %Y";
            let at = if cfg!(target_os = "macos") {
                vec!["-r".to_owned(), seconds.to_string()]
            } else {
                vec!["-d".to_owned(), format!("@{seconds}")]
            };
            let said = std::process::Command::new("date")
                .env("LC_ALL", "C")
                .arg("-u")
                .args(at)
                .arg(form)
                .output()
                .unwrap();
            let said = String::from_utf8(said.stdout).unwrap();
            assert_eq!(hour(seconds).as_deref(), Some(said.trim_end()));
        }
    }

    #[test]
    fn an_id_is_one_word_of_a_shell() {
        assert!(is_id(ID));
        for odd in [
            "",
            "0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f",
            "0B1C2D3E-4F50-4617-8293-A4B5C6D7E8F9",
            "0b1c2d3e_4f50-4617-8293-a4b5c6d7e8f9",
            "0b1c2d3e-4f50-4617-8293-a4b5c6d7;rm ",
            "--dangerously-skip-permissions-x-y-z",
        ] {
            assert!(!is_id(odd), "{odd:?}");
        }
    }
}
