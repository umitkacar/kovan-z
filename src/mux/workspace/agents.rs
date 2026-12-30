//! Which agent sat in which pane, in a small file beside a layout checkpoint, and the offer to get it back after a recovery.
//! Two words can come out of the file, `claude` and `codex`, and the number of the conversation that it had open, in
//! the one form that such a number has. No command line and no text of a conversation goes in. The file names the bytes of the layout that it belongs to. When it is missing, unreadable or of another save, a
//! recovery is what it is without it: a comfort never costs a layout.
use super::made::Made;
use crate::detect::{self, conversation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

const LIMIT: u64 = 256 * 1024;

/// An agent in the pane at `pane` of the window with this index. Sidebars do not count.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub(super) struct Seat {
    pub window: u32,
    pub pane: usize,
    pub agent: String,
    /// No other pane of the whole server had an agent of this kind in this folder.
    pub alone: bool,
    /// What it had open, when that was certain. A KOVAN of before neither writes it nor minds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Sheet {
    layout: String,
    agents: Vec<Seat>,
    /// Where an automatic save was made. A KOVAN of before does not write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    made: Option<Made>,
    /// The session as it is called. The name of the file holds a long one only cut, with a number behind it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    /// What was said of the layout that stands there while a new one is written. An automatic save writes this file first: a
    /// server that ends between the two leaves the old layout with its own words, and never one that nobody can place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before: Option<Box<Sheet>>,
}

/// Where a recovered pane is now, and the folder that it had when it was saved.
pub(super) struct Place {
    pub id: String,
    pub window: String,
    pub folder: String,
    pub gone: bool,
}

/// The agent of a pane, found as `kovan list` finds it, when an offer can be made for it. A label stays on the pane when its
/// agent has ended: where a shell or a pager stands now and no agent is found behind it, nobody sits.
pub(super) fn kind(tag: &str, command: &str, pid: &str) -> Option<&'static str> {
    let found = detect::canonical_agent(command)
        .or_else(|| detect::launcher::identify(pid.parse().unwrap_or(0), command));
    // A tag can outlive the program. Even an agent without a supported
    // resume command must displace a previous occupant's tag.
    found
        .or_else(|| detect::canonical_agent(tag).filter(|_| !detect::terminal_command(command)))
        .and_then(known)
}

fn known(agent: &str) -> Option<&'static str> {
    ["claude", "codex"].into_iter().find(|name| *name == agent)
}

pub(super) fn beside(checkpoint: &Path) -> PathBuf {
    checkpoint.with_extension("agents")
}

/// Remove a checkpoint together with the file beside it.
pub(super) fn forget(checkpoint: &Path) -> io::Result<()> {
    let _ = fs::remove_file(beside(checkpoint));
    fs::remove_file(checkpoint)
}

fn mark(layout: &[u8]) -> String {
    format!("{:x}", Sha256::digest(layout))
}

/// Keep the file beside `checkpoint` equal to `seats` and `made`. With neither of them there is no file. `layout` stands at
/// `checkpoint` already, or comes next.
pub(super) fn write(
    checkpoint: &Path,
    layout: &[u8],
    seats: Vec<Seat>,
    made: Option<Made>,
    session: Option<&str>,
) -> io::Result<()> {
    let place = beside(checkpoint);
    if seats.is_empty() && made.is_none() {
        return match fs::remove_file(&place) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let mut sheet = Sheet {
        layout: mark(layout),
        agents: seats,
        made,
        session: session.map(str::to_owned),
        before: None,
    };
    let mut stale = false;
    if let Some(mut now) = open(&place) {
        let before = now.before.take();
        if now == sheet {
            return Ok(());
        }
        // What was kept of the layout before counts as well: this one can be that layout again.
        stale = now.layout == sheet.layout
            || before
                .as_ref()
                .is_some_and(|old| old.layout == sheet.layout);
        let there = fs::read(checkpoint).map(|bytes| mark(&bytes)).ok();
        sheet.before = [Some(Box::new(now)), before]
            .into_iter()
            .flatten()
            .find(|old| Some(&old.layout) == there.as_ref() && old.layout != sheet.layout);
    }
    let mut data = serde_json::to_vec(&sheet)?;
    if data.len() as u64 > LIMIT {
        sheet.before = None;
        data = serde_json::to_vec(&sheet)?;
    }
    let tmp = checkpoint.with_extension(format!("agents.{}.tmp", std::process::id()));
    let written = (|| {
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        output.write_all(&data)?;
        output.sync_all()?;
        fs::rename(&tmp, &place)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
        // The old file belongs to this very layout and says something else, for example the conversation of before as if it were
        // certain. Without it a recovery names nobody. A removal needs no room, so it goes on a full disk as well.
        if stale {
            fs::remove_file(&place)?;
        }
    }
    written
}

/// The agents that belong to exactly this layout, or none.
pub(super) fn read(checkpoint: &Path, layout: &[u8]) -> Vec<Seat> {
    sheet(checkpoint, layout).map_or(vec![], |sheet| sheet.agents)
}

/// Where exactly this layout was kept, when it says so.
pub(super) fn made(checkpoint: &Path, layout: &[u8]) -> Option<Made> {
    sheet(checkpoint, layout)?.made
}

/// What the session of exactly this layout is called, when the file says so.
pub(super) fn session(checkpoint: &Path, layout: &[u8]) -> Option<String> {
    sheet(checkpoint, layout)?.session
}

/// Missing or mismatched metadata cannot prove the destination saved the
/// same agents. Compare the sheets on disk, including the old pane positions.
pub(super) fn covers_move(
    (old, before, old_index): (&Path, &[u8], u32),
    (current, after, index): (&Path, &[u8], u32),
    session: &str,
) -> bool {
    let (Some(source), Some(destination)) = (sheet(old, before), sheet(current, after)) else {
        return false;
    };
    destination.session.as_deref() == Some(session)
        && source.agents.into_iter().all(|mut seat| {
            if seat.window != old_index {
                return false;
            }
            seat.window = index;
            // An agent can begin another conversation between the two saves. It sits there all the same.
            destination.agents.iter().any(|there| {
                (there.window, there.pane, &there.agent, there.alone)
                    == (seat.window, seat.pane, &seat.agent, seat.alone)
            })
        })
}

fn sheet(checkpoint: &Path, layout: &[u8]) -> Option<Sheet> {
    let mut sheet = open(&beside(checkpoint))?;
    let before = sheet.before.take().map(|before| *before);
    let mark = mark(layout);
    [Some(sheet), before]
        .into_iter()
        .flatten()
        .find(|sheet| sheet.layout == mark)
}

fn open(place: &Path) -> Option<Sheet> {
    let private = fs::symlink_metadata(place).is_ok_and(|meta| {
        meta.is_file() && meta.len() <= LIMIT && meta.permissions().mode() & 0o077 == 0
    });
    if !private {
        return None;
    }
    serde_json::from_slice(&fs::read(place).ok()?).ok()
}

const CHOOSE: &str = "check the folder, then choose from the list";
const MANY: &str = "more than one sat in this folder, choose from its list";
const THIS: &str = "the conversation that was open here";
// Codex keeps the ones open that a person has left inside it. What it wrote in last is certain, what stood on its screen is not.
const LAST: &str = "the last conversation that was written in here";
const GONE: &str = "its conversation is not there any more, choose from the list";

/// Where an agent sat, and the line that gets a conversation back in that pane. The line never holds a folder or a name: it is
/// typed in a pane that is in the folder already. All that can change in it is the number of a conversation. It is empty where
/// there is none.
pub(super) struct Offer {
    pub at: Place,
    pub agent: &'static str,
    pub line: String,
    pub why: &'static str,
}

impl std::fmt::Display for Offer {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Self {
            at,
            agent,
            line,
            why,
        } = self;
        let head = format!("{}  {}  {}", at.id, at.window, at.folder);
        let head = crate::mux::clean(&head);
        if line.is_empty() {
            write!(f, "  {head}\n      {agent} {why}")
        } else {
            write!(f, "  {head}\n      {line:<20} {why}")
        }
    }
}

/// The seats that count: one for each pane, and only the agents that KOVAN knows.
pub(super) fn known_seats(seats: &[Seat]) -> impl Iterator<Item = (&Seat, &'static str)> {
    let mut seen = HashSet::new();
    seats
        .iter()
        .filter(move |seat| seen.insert((seat.window, seat.pane)))
        .filter_map(|seat| Some((seat, known(&seat.agent)?)))
}

/// One entry for each agent that has a place.
pub(super) fn offers(
    seats: &[Seat],
    open: &HashMap<String, usize>,
    is_kept: impl Fn(&str, &str, &str) -> bool,
    place: impl Fn(u32, usize) -> Option<Place>,
) -> Vec<Offer> {
    // Older checkpoints may claim two agents are each alone in one folder.
    let places: Vec<_> = known_seats(seats)
        .filter_map(|(seat, agent)| Some((seat, agent, place(seat.window, seat.pane)?)))
        .collect();
    let mut unique = HashMap::new();
    for (_, agent, at) in &places {
        unique
            .entry((*agent, at.folder.clone()))
            .and_modify(|one| *one = false)
            .or_insert(true);
    }
    // One conversation can stand in two panes, or somebody has it open again already. Two agents that go on with the same one would
    // write into each other's words.
    let mut open = open.clone();
    for (seat, ..) in &places {
        if let Some(id) = seat.conversation.clone() {
            *open.entry(id).or_insert(0) += 1;
        }
    }
    places.into_iter()
        .map(|(seat, agent, at)| {
            let (line, why) = if at.gone {
                (
                    String::new(),
                    "sat here. This pane is not in its folder, and its conversations belong to that folder",
                )
            } else {
                let alone = seat.alone && unique[&(agent, at.folder.clone())];
                let known = seat
                    .conversation
                    .as_ref()
                    .filter(|id| conversation::is_id(id) && open[*id] == 1);
                // An editing read in a login script can look just like a
                // prompt. The directory can still change after our sample.
                // Never select a conversation based on that observation.
                // A number names one conversation whatever the folder is:
                // typed in another one, Claude Code says that it has none.
                let (picker, this) = match agent {
                    "claude" => ("claude --resume", THIS),
                    _ => ("codex resume", LAST),
                };
                match known {
                    Some(id) if !is_kept(agent, id, &at.folder) => (picker.to_owned(), GONE),
                    Some(id) => (format!("{picker} {id}"), this),
                    None => (picker.to_owned(), if alone { CHOOSE } else { MANY }),
                }
            };
            Offer {
                at,
                agent,
                line,
                why,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEPT: fn(&str, &str, &str) -> bool = |_, _, _| true;

    fn seat(window: u32, pane: usize, agent: &str) -> Seat {
        Seat {
            window,
            pane,
            agent: agent.into(),
            alone: true,
            conversation: None,
        }
    }
    fn with(id: &str, seat: Seat) -> Seat {
        Seat {
            conversation: Some(id.into()),
            ..seat
        }
    }
    fn one_of_many(agent: &str) -> Seat {
        Seat {
            alone: false,
            ..seat(0, 0, agent)
        }
    }
    fn at(folder: &str) -> Option<Place> {
        Some(Place {
            id: "%1".into(),
            window: "0:work".into(),
            folder: folder.into(),
            gone: folder.starts_with("/gone"),
        })
    }

    #[test]
    fn a_saved_pair_never_offers_the_same_last_conversation_twice() {
        let rows = offers(
            &[
                seat(0, 0, "codex"),
                seat(1, 0, "codex"),
                seat(2, 0, "claude"),
            ],
            &HashMap::new(),
            KEPT,
            |_, _| at("/project"),
        );
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].line, "codex resume");
        assert_eq!(rows[1].line, "codex resume");
        assert_eq!(rows[2].line, "claude --resume");
        assert_eq!(rows[0].why, MANY);
        assert_eq!(rows[1].why, MANY);
        assert_eq!(rows[2].why, CHOOSE);
    }

    #[test]
    fn each_agent_gets_its_own_fixed_line() {
        for (seat, folder, line) in [
            (
                seat(0, 0, "claude"),
                "/a",
                "claude --resume      check the folder",
            ),
            (
                one_of_many("claude"),
                "/a",
                "claude --resume      more than one ",
            ),
            (
                seat(0, 0, "codex"),
                "/a",
                "codex resume         check the folder",
            ),
            (
                one_of_many("codex"),
                "/a",
                "codex resume         more than one ",
            ),
            (
                seat(0, 0, "claude"),
                "/gone/x",
                "claude sat here. This pane is not in its folder",
            ),
            (
                one_of_many("codex"),
                "/gone/x",
                "codex sat here. This pane is not in its folder",
            ),
        ] {
            let rows = offers(&[seat], &HashMap::new(), KEPT, |_, _| at(folder));
            let row = rows[0].to_string();
            let row = row.lines().nth(1).unwrap().trim();
            assert!(row.starts_with(line), "{row:?}");
        }
    }

    #[test]
    fn a_known_conversation_is_named_and_never_twice() {
        const A: &str = "0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";
        const B: &str = "1b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";
        let lines = |seats: &[Seat], folder: &str| -> Vec<(String, &str)> {
            let rows = offers(seats, &HashMap::new(), KEPT, |_, _| at(folder));
            rows.into_iter().map(|row| (row.line, row.why)).collect()
        };
        let this = |id: &str| (format!("claude --resume {id}"), THIS);
        let list = |why| ("claude --resume".to_owned(), why);
        // Two in one folder, each with its own.
        let two = [with(A, seat(0, 0, "claude")), with(B, seat(1, 0, "claude"))];
        assert_eq!(lines(&two, "/a"), [this(A), this(B)]);
        // The same in two panes: a person chooses. The third is not touched by it.
        let same = [
            with(A, seat(0, 0, "claude")),
            with(A, seat(1, 0, "claude")),
            with(B, seat(2, 0, "claude")),
        ];
        assert_eq!(lines(&same, "/a"), [list(MANY), list(MANY), this(B)]);
        // It is open in a living agent: the list, and the other one is not touched by it.
        let open = HashMap::from([(A.to_owned(), 1)]);
        let rows = offers(&two, &open, KEPT, |_, _| at("/a"));
        let rows: Vec<_> = rows.into_iter().map(|row| (row.line, row.why)).collect();
        assert_eq!(rows, [list(MANY), this(B)]);
        // The record of the first one is gone: the list with a word about it, and the other one is not touched by it.
        let is_kept = |agent: &str, id: &str, folder: &str| {
            assert_eq!((agent, folder), ("claude", "/a"));
            id != A
        };
        let rows = offers(&two, &HashMap::new(), is_kept, |_, _| at("/a"));
        let rows: Vec<_> = rows.into_iter().map(|row| (row.line, row.why)).collect();
        assert_eq!(rows, [list(GONE), this(B)]);
        // One is known, the other not.
        let half = [with(A, seat(0, 0, "claude")), seat(1, 0, "claude")];
        assert_eq!(lines(&half, "/a"), [this(A), list(MANY)]);
        // A Codex beside a Claude Code, each with its own.
        let mixed = [with(A, seat(0, 0, "codex")), with(B, seat(1, 0, "claude"))];
        let codex = (format!("codex resume {A}"), LAST);
        assert_eq!(lines(&mixed, "/a"), [codex, this(B)]);
        // A number of another form, and a folder that is gone.
        for odd in [
            "",
            "x; touch y",
            "--continue",
            "0B1C2D3E-4F50-4617-8293-A4B5C6D7E8F9",
        ] {
            assert_eq!(
                lines(&[with(odd, seat(0, 0, "claude"))], "/a"),
                [list(CHOOSE)]
            );
        }
        let odd = lines(&[with("--last", seat(0, 0, "codex"))], "/a");
        assert_eq!(odd, [("codex resume".to_owned(), CHOOSE)]);
        assert_eq!(lines(&[with(A, seat(0, 0, "codex"))], "/gone/x")[0].0, "");
        assert_eq!(lines(&[with(A, seat(0, 0, "claude"))], "/gone/x")[0].0, "");
    }

    #[test]
    fn a_failed_write_takes_back_what_is_not_true_any_more() {
        const A: &str = "0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";
        const B: &str = "1b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";
        let root = std::env::temp_dir().join(format!("kovan-agents-full-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let checkpoint = root.join("workspace-v1-full.json");
        fs::write(&checkpoint, b"one").unwrap();
        let had = |id: &str| vec![with(id, seat(0, 0, "claude")), seat(1, 0, "codex")];
        let save = |seats| write(&checkpoint, b"one", seats, None, None);
        save(had(A)).unwrap();
        // The new file cannot be written, as on a full disk.
        let full = checkpoint.with_extension(format!("agents.{}.tmp", std::process::id()));
        fs::create_dir(&full).unwrap();
        // Nothing has changed: nothing has to be written, and what stands there is still so.
        save(had(A)).unwrap();
        assert_eq!(read(&checkpoint, b"one"), had(A));
        // Another conversation: the word of before is not true any more.
        assert!(save(had(B)).is_err());
        assert_eq!(read(&checkpoint, b"one"), []);
        // The layout itself stays, and the next save that succeeds has it all again.
        assert_eq!(fs::read(&checkpoint).unwrap(), b"one");
        fs::remove_dir(&full).unwrap();
        save(had(B)).unwrap();
        assert_eq!(read(&checkpoint, b"one"), had(B));
        // Another layout comes, and neither it nor its agents can be written: the old layout keeps its own words.
        fs::create_dir(&full).unwrap();
        assert!(write(&checkpoint, b"two", had(A), None, None).is_err());
        assert_eq!(read(&checkpoint, b"one"), had(B));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_label_alone_is_no_agent_when_a_shell_stands_there() {
        for (tag, command, agent) in [
            ("claude", "node", Some("claude")),
            ("claude", "claude", Some("claude")),
            ("claude", "codex", Some("codex")),
            ("codex", "claude", Some("claude")),
            ("claude", "gemini", None),
            ("", "codex", Some("codex")),
            ("claude", "bash", None),
            ("codex", "-zsh", None),
            ("claude", "less", None),
            ("pi", "node", None),
            ("", "node", None),
        ] {
            assert_eq!(kind(tag, command, ""), agent, "{tag:?} {command:?}");
        }
    }

    #[test]
    fn only_two_words_come_out_and_every_text_is_cleaned() {
        for odd in [
            "",
            "Claude",
            "claude ",
            "claude; touch x",
            "pi",
            "codex\u{1b}[2J",
        ] {
            assert!(
                offers(&[seat(0, 0, odd)], &HashMap::new(), KEPT, |_, _| at("/a")).is_empty(),
                "{odd:?}"
            );
        }
        // A pane that is not there, and one that is named twice.
        assert!(offers(&[seat(9, 9, "claude")], &HashMap::new(), KEPT, |_, _| None).is_empty());
        let twice = offers(
            &[seat(0, 0, "claude"), seat(0, 0, "codex")],
            &HashMap::new(),
            KEPT,
            |_, _| at("/a"),
        );
        assert_eq!(twice.len(), 1);
        let folder = "/a $(touch x)\u{1b}[2J\u{202e}\n;rm";
        let [row] = &offers(&[seat(0, 0, "claude")], &HashMap::new(), KEPT, |_, _| {
            at(folder)
        })[..] else {
            panic!()
        };
        let row = row.to_string();
        assert_eq!(row.lines().count(), 2, "{row:?}");
        assert!(!row.contains(['\u{1b}', '\u{202e}']), "{row:?}");
        assert!(!row.lines().nth(1).unwrap().contains("touch"), "{row:?}");
    }

    #[test]
    fn a_move_requires_the_agent_in_the_right_window_and_pane() {
        let dir = std::env::temp_dir().join(format!("kovan-move-agents-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let old = dir.join("source.json");
        let new = dir.join("destination.json");
        let covered = || covers_move((&old, b"before", 2), (&new, b"after", 7), "garden");
        write(
            &old,
            b"before",
            vec![seat(2, 1, "codex")],
            None,
            Some("source"),
        )
        .unwrap();
        assert!(!covered());
        for wrong in [
            seat(2, 1, "codex"),
            seat(7, 0, "codex"),
            seat(7, 1, "claude"),
        ] {
            write(&new, b"after", vec![wrong], None, Some("garden")).unwrap();
            assert!(!covered());
        }
        write(
            &new,
            b"after",
            vec![seat(7, 1, "codex")],
            None,
            Some("garden"),
        )
        .unwrap();
        assert!(covered());
        // It has begun another conversation meanwhile, or this save did not know it.
        const A: &str = "0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";
        let seats = vec![with(A, seat(2, 1, "codex"))];
        write(&old, b"before", seats, None, Some("source")).unwrap();
        assert!(covered());
    }

    #[test]
    fn a_server_that_ends_between_the_two_files_leaves_a_layout_with_its_own_words() {
        let dir = std::env::temp_dir().join(format!("kovan-between-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let checkpoint = dir.join("workspace-v1-a.json");
        let here = super::super::made::here;
        let keep = |layout: &[u8], agent: &str| {
            let seats = vec![seat(0, 0, agent)];
            write(&checkpoint, layout, seats, here(), Some("a")).unwrap();
        };
        let says = |layout: &[u8], agent: &str| {
            assert_eq!(read(&checkpoint, layout), [seat(0, 0, agent)]);
            assert_eq!(made(&checkpoint, layout), here());
            assert_eq!(session(&checkpoint, layout).as_deref(), Some("a"));
        };
        keep(b"one", "claude");
        fs::write(&checkpoint, b"one").unwrap();
        // The second save has begun. Its layout is not there yet, and after that it is.
        keep(b"two", "codex");
        says(b"one", "claude");
        says(b"two", "codex");
        // That one never came. The next save is of a third layout, and what stands there still keeps its words.
        keep(b"three", "codex");
        says(b"one", "claude");
        says(b"three", "codex");
        assert!(read(&checkpoint, b"two").is_empty());
        // It stands. Another agent in the same layout needs no word about an older one.
        fs::write(&checkpoint, b"three").unwrap();
        keep(b"three", "claude");
        says(b"three", "claude");
        assert!(read(&checkpoint, b"one").is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_of_another_save_or_with_open_rights_is_no_file() {
        let dir = std::env::temp_dir().join(format!("kovan-agents-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let checkpoint = dir.join("workspace-v1-a.json");
        fs::write(&checkpoint, b"one").unwrap();
        write(&checkpoint, b"one", vec![seat(2, 1, "codex")], None, None).unwrap();
        let place = beside(&checkpoint);
        assert_eq!(
            fs::metadata(&place).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(read(&checkpoint, b"one"), [seat(2, 1, "codex")]);
        assert!(read(&checkpoint, b"two").is_empty());
        fs::set_permissions(&place, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read(&checkpoint, b"one").is_empty());
        fs::set_permissions(&place, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&place, b"{\"layout\":").unwrap();
        assert!(read(&checkpoint, b"one").is_empty());
        // The last agent has left: no file, and that is no error the second time either.
        write(&checkpoint, b"one", vec![], None, None).unwrap();
        write(&checkpoint, b"one", vec![], None, None).unwrap();
        assert!(!place.exists());
        // An automatic save says where it was made, also without an agent. One of an older KOVAN does not.
        write(
            &checkpoint,
            b"one",
            vec![],
            super::super::made::here(),
            Some("one"),
        )
        .unwrap();
        assert_eq!(made(&checkpoint, b"one"), super::super::made::here());
        assert!(made(&checkpoint, b"two").is_none() && read(&checkpoint, b"one").is_empty());
        let old = format!("{{\"layout\":\"{}\",\"agents\":[]}}", mark(b"one"));
        fs::write(&place, old).unwrap();
        assert!(made(&checkpoint, b"one").is_none());
        write(&checkpoint, b"one", vec![seat(0, 0, "claude")], None, None).unwrap();
        forget(&checkpoint).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_layout_that_comes_back_does_not_bring_an_old_conversation() {
        const A: &str = "0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";
        const B: &str = "1b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";
        let root = std::env::temp_dir().join(format!("kovan-agents-back-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let checkpoint = root.join("workspace-v1-back.json");
        let had = |id: &str| {
            vec![Seat {
                window: 0,
                pane: 0,
                agent: "claude".into(),
                alone: true,
                conversation: Some(id.to_owned()),
            }]
        };
        // One window with A in it; then a second window: the agents first, then the layout, as the sidebar does it.
        write(&checkpoint, b"one", had(A), None, None).unwrap();
        fs::write(&checkpoint, b"one").unwrap();
        write(&checkpoint, b"two", had(A), None, None).unwrap();
        fs::write(&checkpoint, b"two").unwrap();
        // The second window is closed again and B is open now. The agents cannot be noted, the layout can.
        let full = checkpoint.with_extension(format!("agents.{}.tmp", std::process::id()));
        fs::create_dir(&full).unwrap();
        assert!(write(&checkpoint, b"one", had(B), None, None).is_err());
        fs::write(&checkpoint, b"one").unwrap();
        let read = read(&checkpoint, b"one");
        fs::remove_dir_all(&root).unwrap();
        assert!(read != had(A), "the conversation of before is named");
    }
}
