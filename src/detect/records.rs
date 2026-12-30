//! Which conversation a Codex wrote in last. Codex keeps the record of each conversation open for writing as long as it runs, so the
//! system itself says which ones are its own: `sessions/2026/12/30/rollout-…-NUMBER.jsonl` in its folder. A conversation that somebody
//! has left inside the program stays open beside the new one, and then the last one written in counts. Of a record only the first line
//! is read, in which Codex tells what it is; no word of a conversation is among it.
//! Where Codex runs with its service in the background, one process holds the conversations of all panes. The program in a pane holds
//! none then, and nobody can say here which one it shows: a person chooses from the program's own list.
use super::{
    conversation::{is_id, plain},
    launcher,
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

/// The first line holds the program's own instructions, too: some 20 KB today.
const LIMIT: u64 = 1024 * 1024;

#[derive(Deserialize)]
struct First {
    r#type: String,
    payload: About,
}

#[derive(Deserialize)]
struct About {
    id: String,
    /// One word for a conversation of a person, more than that for a helper which Codex itself has begun.
    source: Value,
    thread_source: Option<String>,
}

/// Where this person's Codex keeps its conversations. One that was begun with another folder is not found there.
fn sessions() -> Option<PathBuf> {
    let home = std::env::var_os("CODEX_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".codex")))?;
    // The system names a file by its true path.
    fs::canonicalize(home.join("sessions")).ok()
}

/// The conversation that the Codex in this pane wrote in last.
pub(super) fn of(pane_pid: u32) -> Option<String> {
    let (pid, started) = launcher::subject(pane_pid)?;
    let held = launcher::written_by(pid)?;
    // A number is given out again. These were the files of the process that was asked about.
    let same = launcher::began(pid) == Some(started);
    same.then(|| last(&sessions()?, &held)).flatten()
}

/// Whether the record of this conversation is still among the others. One that was put away or removed is not.
pub(super) fn is_kept(id: &str) -> bool {
    sessions().is_some_and(|sessions| find(&sessions, id, 3))
}

fn find(folder: &Path, id: &str, deeper: usize) -> bool {
    let end = format!("-{id}.jsonl");
    // Year, month and day; then the records.
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            if deeper > 0 {
                return entry.file_type().is_ok_and(|kind| kind.is_dir())
                    && find(&entry.path(), id, deeper - 1);
            }
            let name = entry.file_name();
            name.to_str().is_some_and(|name| name.ends_with(&end))
                && plain(&entry.path()).is_some_and(|(_, len)| len > 0)
        })
}

/// How many living Codexes of this person have each conversation open.
pub(super) fn open(into: &mut HashMap<String, usize>) {
    for pid in launcher::every("codex") {
        let held = launcher::written_by(pid).unwrap_or_default();
        let ids: HashSet<_> = held.iter().filter_map(|path| id(path)).collect();
        for id in ids {
            *into.entry(id.to_owned()).or_insert(0) += 1;
        }
    }
}

fn last(sessions: &Path, held: &[PathBuf]) -> Option<String> {
    let mut own: Vec<(SystemTime, &str)> = vec![];
    for path in held {
        let Some(id) = id(path) else {
            continue;
        };
        // One that was put away while it is open, or that cannot be read, may be the very one.
        if !in_its_place(sessions, path) {
            return None;
        }
        let (persons, written) = first(path, id)?;
        if persons && !own.iter().any(|(_, known)| *known == id) {
            own.push((written, id));
        }
    }
    let (newest, id) = *own.iter().max()?;
    let alone = own.iter().filter(|(at, _)| *at == newest).count() == 1;
    alone.then(|| id.to_owned())
}

/// Year, month, day and the record: from there Codex opens a conversation again.
fn in_its_place(sessions: &Path, path: &Path) -> bool {
    let inside = path.strip_prefix(sessions);
    inside.is_ok_and(|inside| inside.components().count() == 4)
        && fs::symlink_metadata(path).is_ok()
}

/// The number in the name of a record, wherever it lies.
fn id(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    // Linux says so of a file that has no name any more.
    let name = name.strip_suffix(" (deleted)").unwrap_or(name);
    let name = name.strip_prefix("rollout-")?.strip_suffix(".jsonl")?;
    let (_, id) = name.split_at_checked(name.len().checked_sub(36)?)?;
    is_id(id).then_some(id)
}

/// Whether this is the record of a conversation of a person, and when it was written in last. None when it does not say so itself.
fn first(path: &Path, id: &str) -> Option<(bool, SystemTime)> {
    let (file, _) = plain(path)?;
    let written = file.metadata().ok()?.modified().ok()?;
    let mut line = vec![];
    BufReader::new(file.take(LIMIT))
        .read_until(b'\n', &mut line)
        .ok()?;
    let first: First = serde_json::from_slice(&line).ok()?;
    let about = first.payload;
    if first.r#type != "session_meta" || about.id != id {
        return None;
    }
    let persons = about.source.is_string()
        && about
            .thread_source
            .is_none_or(|whose| whose.as_str() == "user");
    Some((persons, written))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs::{File, OpenOptions},
        io::Write,
        time::Duration,
    };

    const A: &str = "01a2c8e2-a371-75a0-9b6c-143f5c6d7e8f";
    const B: &str = "01a2c8e2-b371-75a0-9b6c-143f5c6d7e8f";
    const HELPER: &str = "01a2c8e2-c371-75a0-9b6c-143f5c6d7e8f";

    fn sessions(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("kovan-records-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join("2026/12/30")).unwrap();
        fs::canonicalize(root).unwrap()
    }

    /// A record as Codex 0.180.0 begins it, last written in at this second.
    fn record(sessions: &Path, id: &str, about: &str, second: u64) -> PathBuf {
        let path = sessions.join(format!("2026/12/30/rollout-2026-12-30T21-37-05-{id}.jsonl"));
        let mut file = File::create(&path).unwrap();
        writeln!(
            file,
            r#"{{"timestamp":"x","type":"session_meta","payload":{{"id":"{id}",{about}}}}}"#
        )
        .unwrap();
        writeln!(file, "no line of the conversation is read").unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(second))
            .unwrap();
        path
    }

    const PERSON: &str = r#""source":"cli","thread_source":"user","cwd":"/w""#;

    #[test]
    fn the_last_one_written_in_counts_and_a_helper_does_not() {
        let root = sessions("last");
        let a = record(&root, A, PERSON, 100);
        // An older Codex does not say whose it is.
        let b = record(&root, B, r#""source":"vscode""#, 200);
        let of = |held: &[&PathBuf]| {
            let held: Vec<_> = held.iter().map(|path| (*path).clone()).collect();
            last(&root, &held)
        };
        assert_eq!(of(&[]), None);
        assert_eq!(of(&[&a]).as_deref(), Some(A));
        assert_eq!(of(&[&a, &a]).as_deref(), Some(A));
        assert_eq!(of(&[&b, &a]).as_deref(), Some(B));
        // Somebody goes back to the first one and says a word in it.
        record(&root, A, PERSON, 300);
        assert_eq!(of(&[&b, &a]).as_deref(), Some(A));
        // Two in the very same moment.
        record(&root, B, PERSON, 300);
        assert_eq!(of(&[&b, &a]), None);
        // A helper writes last. Alone it is nobody's conversation.
        for about in [
            r#""source":{"subagent":"review"},"thread_source":"subagent""#,
            r#""source":{"subagent":{"thread_spawn":{"depth":1}}}"#,
            r#""source":"cli","thread_source":"subagent""#,
        ] {
            let helper = record(&root, HELPER, about, 900);
            record(&root, A, PERSON, 400);
            assert_eq!(of(&[&helper, &b, &a]).as_deref(), Some(A));
            assert_eq!(of(&[&helper]), None);
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_record_is_found_by_its_number_alone() {
        let root = sessions("found");
        let a = record(&root, A, PERSON, 100);
        assert!(find(&root, A, 3) && !find(&root, B, 3));
        assert!(!find(Path::new("/nowhere"), A, 3));
        fs::write(&a, "").unwrap();
        assert!(!find(&root, A, 3));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_record_that_does_not_say_what_it_is_leaves_the_choice_to_a_person() {
        let root = sessions("odd");
        let a = record(&root, A, PERSON, 100);
        let b = record(&root, B, PERSON, 50);
        let both = [a.clone(), b.clone()];
        assert_eq!(last(&root, &both).as_deref(), Some(A));
        for text in [
            "",
            "{}\n",
            "not a record\n",
            &format!(r#"{{"type":"session_meta","payload":{{"id":"{A}","source":"cli"}}}}"#),
        ] {
            fs::write(&b, text).unwrap();
            assert_eq!(last(&root, &both), None, "{text:?}");
        }
        // Another file of the same program is no record.
        let other = root.join("2026/12/30/notes.jsonl");
        assert_eq!(last(&root, &[a.clone(), other]).as_deref(), Some(A));
        // One that was put away or removed while it is open may be the very one: the older one is not named in its place.
        for away in [
            root.with_extension("archived")
                .join(format!("rollout-{B}.jsonl")),
            root.join(format!("2026/12/30/x/rollout-{B}.jsonl")),
            root.join(format!("2026/12/30/rollout-{HELPER}.jsonl")),
            root.join(format!("2026/12/30/rollout-{B}.jsonl (deleted)")),
        ] {
            assert_eq!(last(&root, &[a.clone(), away.clone()]), None, "{away:?}");
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_system_names_what_a_process_has_open_for_writing() {
        let root = sessions("held");
        let a = record(&root, A, PERSON, 100);
        let b = record(&root, B, PERSON, 200);
        let me = std::process::id();
        let mine = || {
            let mut held = launcher::written_by(me).unwrap();
            held.retain(|path| path.starts_with(&root));
            held
        };
        assert!(mine().is_empty());
        let _read = File::open(&b).unwrap();
        let written = OpenOptions::new().append(true).open(&a).unwrap();
        assert_eq!(mine(), [a]);
        drop(written);
        assert!(mine().is_empty());
        assert_eq!(launcher::written_by(0), None);
        fs::remove_dir_all(&root).unwrap();
    }
}
