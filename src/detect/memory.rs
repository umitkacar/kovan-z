//! How full the context of a Claude Code is, out of the record that it keeps of its own conversation. Two numbers are read and no
//! word: how much the last answer had before it, and at how much this very conversation was shortened by itself the last time. No
//! table of models stands here: the same model is shortened at another place when a person has set it so.
use super::conversation;
use regex::bytes::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::File,
    os::unix::fs::{FileExt, MetadataExt},
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

/// The last answer stands near the end; pictures and long outputs can lie behind it.
const NEAR: u64 = 2 * 1024 * 1024;
/// A shortening further back than this is not looked for.
const FAR: u64 = 32 * 1024 * 1024;
const STEP: u64 = 1024 * 1024;
/// The longest line that tells of a shortening.
const LINE: u64 = 256 * 1024;
const MARK: &str = "\"compactMetadata\":{";

/// Megabytes are looked through at the first look at a conversation, so not letter by letter.
fn marks() -> &'static Regex {
    static MARKS: OnceLock<Regex> = OnceLock::new();
    MARKS.get_or_init(|| Regex::new(&regex::escape(MARK)).expect("a fixed word"))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct Memory {
    /// What the last answer had before it, in tokens.
    pub tokens: u64,
    /// Where this conversation was shortened by itself the last time. Absent when it never was, or too long ago.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortened_at: Option<u64>,
}

impl Memory {
    /// How much of the way to the next shortening is gone. None when that place is not known. Whoever stands well behind the old one
    /// has another one now.
    pub fn percent(self) -> Option<u8> {
        let at = self.shortened_at.filter(|at| *at > 0)?;
        (self.tokens <= at + at / 20).then(|| (self.tokens * 100 / at).min(100) as u8)
    }

    /// The sign in a list: `82%`, or `365k` where nobody knows of how much.
    pub fn sign(self, turkish: bool) -> String {
        match self.percent() {
            Some(part) if turkish => format!("%{part}"),
            Some(part) => format!("{part}%"),
            None if self.tokens < 1000 => "<1k".into(),
            None => format!("{}k", self.tokens / 1000),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    is_sidechain: bool,
    message: Option<Message>,
    compact_metadata: Option<Shortened>,
}

#[derive(Deserialize)]
struct Message {
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shortened {
    #[serde(default)]
    trigger: String,
    #[serde(default)]
    pre_tokens: u64,
    #[serde(default)]
    post_tokens: u64,
}

#[derive(Clone, Copy, Default)]
struct Seen {
    len: u64,
    tokens: Option<u64>,
    shortened_at: Option<u64>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Stamp {
    identity: (u64, u64),
    len: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

fn stamp(file: &File) -> Option<Stamp> {
    let m = file.metadata().ok()?;
    Some(Stamp {
        identity: (m.dev(), m.ino()),
        len: m.len(),
        modified: (m.mtime(), m.mtime_nsec()),
        changed: (m.ctime(), m.ctime_nsec()),
    })
}

// A fast rewrite can preserve timestamps, and truncate followed by growth can
// look like an append. Keep only a digest of the old end, never the text.
fn boundary(file: &File, len: u64) -> Option<[u8; 32]> {
    Some(Sha256::digest(part(file, len.saturating_sub(4096), len)?).into())
}

#[derive(Clone, Copy)]
struct Cached {
    stamp: Stamp,
    boundary: [u8; 32],
    seen: Seen,
}

static SEEN: Mutex<Option<HashMap<PathBuf, Cached>>> = Mutex::new(None);

/// Of the Claude Code in this pane. None for every other program, and whenever anything does not fit.
pub(crate) fn of(pane_pid: u32) -> Option<Memory> {
    let (path, file) = conversation::record(pane_pid)?;
    cached(path, file)
}

fn cached(path: PathBuf, file: File) -> Option<Memory> {
    let current = stamp(&file)?;
    let before = {
        let seen = SEEN.lock().ok()?;
        seen.as_ref().and_then(|seen| seen.get(&path).copied())
    };
    let end = boundary(&file, current.len)?;
    if let Some(hit) = before.filter(|old| old.stamp == current && old.boundary == end) {
        return hit.seen.memory();
    }
    let previous = before.filter(|old| {
        old.stamp.identity == current.identity
            && old.stamp.len < current.len
            && boundary(&file, old.stamp.len) == Some(old.boundary)
    });
    let now = Cached {
        stamp: current,
        boundary: end,
        seen: read(
            &file,
            current.len,
            previous.map(|old| old.seen).unwrap_or_default(),
        ),
    };
    // Do not cache a reading assembled across two revisions. An agent at work writes all the time: what was known of this very record
    // stands until the next look, so that the sign does not go and come.
    // Where the record has only grown meanwhile, what was read up to the old end is whole and holds.
    let after = stamp(&file)?;
    let grown = after.identity == current.identity
        && after.len >= current.len
        && boundary(&file, current.len) == Some(end);
    if after != current && !grown {
        return previous.and_then(|old| old.seen.memory());
    }
    let mut seen = SEEN.lock().ok()?;
    let seen = seen.get_or_insert_with(HashMap::new);
    if seen.len() >= 256 && !seen.contains_key(&path) {
        seen.clear();
    }
    seen.insert(path, now);
    now.seen.memory()
}

impl Seen {
    fn memory(self) -> Option<Memory> {
        Some(Memory {
            tokens: self.tokens?,
            shortened_at: self.shortened_at,
        })
    }
}

fn read(file: &File, len: u64, before: Seen) -> Seen {
    // Never use offsets beyond the end of a shortened record.
    let before = if len < before.len {
        Seen::default()
    } else {
        before
    };
    // The end of the last look can have cut a line.
    let from = before.len.saturating_sub(LINE).max(len.saturating_sub(FAR));
    Seen {
        len,
        tokens: tokens(file, len).or(before.tokens),
        shortened_at: shortened(file, from, len).or(before.shortened_at),
    }
}

fn part(file: &File, from: u64, to: u64) -> Option<Vec<u8>> {
    let mut data = vec![0; usize::try_from(to.checked_sub(from)?).ok()?];
    file.read_exact_at(&mut data, from).ok()?;
    Some(data)
}

/// Of the newest line that says it: an answer, or a shortening behind the last answer. A line that is not whole yet is passed over.
fn tokens(file: &File, len: u64) -> Option<u64> {
    let near = |back: u64| {
        let from = len.saturating_sub(back);
        let data = part(file, from, len)?;
        let mut lines = data.split(|b| *b == b'\n');
        if from > 0 {
            lines.next();
        }
        lines.rev().find_map(|line| {
            let tells = |word: &[u8]| line.windows(word.len()).any(|at| at == word);
            if !tells(b"\"usage\":{") && !tells(MARK.as_bytes()) {
                return None;
            }
            let line: Line = serde_json::from_slice(line).ok()?;
            match (line.kind.as_str(), line.message, line.compact_metadata) {
                ("system", _, Some(cut)) => Some(cut.post_tokens),
                ("assistant", Some(Message { usage: Some(use_) }), _) if !line.is_sidechain => {
                    Some(
                        use_.input_tokens
                            .saturating_add(use_.cache_creation_input_tokens)
                            .saturating_add(use_.cache_read_input_tokens),
                    )
                }
                _ => None,
            }
            .filter(|n| *n > 0)
        })
    };
    near(64 * 1024).or_else(|| near(NEAR))
}

/// The newest shortening that came by itself, between the two places. One that a person asked for says nothing about the limit.
fn shortened(file: &File, from: u64, to: u64) -> Option<u64> {
    let mut end = to;
    while end > from {
        let start = end.saturating_sub(STEP).max(from);
        // A mark that lies across the border belongs to the part before it.
        let data = part(file, start, (end + MARK.len() as u64 - 1).min(to))?;
        let found: Vec<_> = marks().find_iter(&data).map(|mark| mark.start()).collect();
        let newest = |at: usize| told(file, start + at as u64, to);
        if let Some(tokens) = found.into_iter().rev().find_map(newest) {
            return Some(tokens);
        }
        end = start;
    }
    None
}

/// The whole line around a mark, when it tells of such a shortening. In the words of a person the mark stands behind a backslash.
fn told(file: &File, mark: u64, to: u64) -> Option<u64> {
    let start = mark.saturating_sub(LINE);
    let data = part(file, start, (mark + LINE).min(to))?;
    let at = usize::try_from(mark - start).ok()?;
    let head = data[..at]
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |n| n + 1);
    let tail = at + data[at..].iter().position(|b| *b == b'\n')?;
    let line: Line = serde_json::from_slice(&data[head..tail]).ok()?;
    let cut = line.compact_metadata?;
    (line.kind == "system" && cut.trigger == "auto" && cut.pre_tokens > 0).then_some(cut.pre_tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn answer(tokens: u64) -> String {
        format!(
            r#"{{"type":"assistant","isSidechain":false,"message":{{"model":"m","usage":{{"input_tokens":2,"cache_creation_input_tokens":8,"cache_read_input_tokens":{},"output_tokens":900,"server_tool_use":{{"x":1}}}}}}}}"#,
            tokens - 10
        )
    }
    fn cut(trigger: &str, before: u64, after: u64) -> String {
        format!(
            r#"{{"type":"system","subtype":"compact_boundary","content":"x","compactMetadata":{{"trigger":"{trigger}","preTokens":{before},"postTokens":{after}}}}}"#
        )
    }
    fn words(n: usize) -> String {
        format!(
            r#"{{"type":"user","message":{{"role":"user","content":"{}"}}}}"#,
            "w ".repeat(n / 2)
        )
    }

    struct Record(PathBuf, File);
    impl Record {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("kovan-memory-{name}-{}", std::process::id()));
            let _ = std::fs::remove_file(&path);
            let file = File::options()
                .read(true)
                .append(true)
                .create_new(true)
                .open(&path)
                .unwrap();
            Self(path, file)
        }
        fn add(&mut self, line: &str) {
            writeln!(self.1, "{line}").unwrap();
        }
        fn read(&self, before: Seen) -> Seen {
            read(&self.1, self.1.metadata().unwrap().len(), before)
        }
        fn refresh(&self) -> Option<Memory> {
            cached(self.0.clone(), File::open(&self.0).unwrap())
        }
    }
    impl Drop for Record {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    fn two(seen: Seen) -> (Option<u64>, Option<u64>) {
        (seen.tokens, seen.shortened_at)
    }

    #[test]
    fn the_last_answer_and_the_last_shortening_that_came_by_itself() {
        let mut record = Record::new("last");
        record.add(&words(40));
        assert_eq!(two(record.read(Seen::default())), (None, None));
        record.add(&answer(5_000));
        assert_eq!(two(record.read(Seen::default())), (Some(5_000), None));
        record.add(&answer(960_000));
        record.add(&cut("auto", 967_000, 44_000));
        // Nobody has answered since: it is as small as it was made.
        assert_eq!(
            two(record.read(Seen::default())),
            (Some(44_000), Some(967_000))
        );
        record.add(&answer(300_000));
        // By hand: no word about the limit. A sub-agent has a memory of its own. A line of a person that quotes all that.
        record.add(&cut("manual", 310_000, 20_000));
        record.add(&answer(50_000));
        record.add(&answer(9_000).replace("\"isSidechain\":false", "\"isSidechain\":true"));
        record.add(&serde_json::json!({"type": "user", "message": {"content": cut("auto", 7, 7) + &answer(77)}}).to_string());
        assert_eq!(
            two(record.read(Seen::default())),
            (Some(50_000), Some(967_000))
        );
        // Half a line: whoever writes it has not finished.
        write!(record.1, "{}", &answer(60_000)[..80]).unwrap();
        assert_eq!(
            two(record.read(Seen::default())),
            (Some(50_000), Some(967_000))
        );
    }

    #[test]
    fn it_is_found_across_every_border_and_not_beyond_the_far_one() {
        // The mark is laid on each side of the border of a step, seen from the end.
        for gap in [
            STEP - 400,
            STEP - 230,
            STEP - 120,
            STEP - 100,
            STEP - 60,
            STEP,
            3 * STEP + 7,
        ] {
            let mut record = Record::new(&format!("border-{gap}"));
            record.add(&cut("auto", 571_000, 9));
            record.add(&words(gap as usize));
            record.add(&answer(100_000));
            assert_eq!(
                two(record.read(Seen::default())),
                (Some(100_000), Some(571_000)),
                "{gap}"
            );
        }
        let mut record = Record::new("far");
        record.add(&cut("auto", 571_000, 9));
        for _ in 0..33 {
            record.add(&words(STEP as usize));
        }
        record.add(&answer(100_000));
        assert_eq!(two(record.read(Seen::default())), (Some(100_000), None));
    }

    #[test]
    fn refresh_after_an_equal_length_rewrite() {
        let mut record = Record::new("rewrite");
        record.add(&answer(120_000));
        record.1.set_modified(std::time::UNIX_EPOCH).unwrap();
        let len = record.1.metadata().unwrap().len();
        assert_eq!(record.refresh().unwrap().tokens, 120_000);
        record.1.set_len(0).unwrap();
        record.add(&answer(340_000));
        assert_eq!(record.1.metadata().unwrap().len(), len);
        assert_eq!(record.refresh().unwrap().tokens, 340_000);
    }

    #[test]
    fn refresh_after_a_replacement_with_the_same_size_and_mtime() {
        let mut record = Record::new("original");
        record.add(&answer(120_000));
        let mut replacement = Record::new("restored");
        replacement.add(&answer(340_000));
        for file in [&record.1, &replacement.1] {
            file.set_modified(std::time::UNIX_EPOCH).unwrap();
        }
        assert_eq!(record.refresh().unwrap().tokens, 120_000);
        std::fs::rename(&replacement.0, &record.0).unwrap();
        assert_eq!(record.refresh().unwrap().tokens, 340_000);
    }

    #[test]
    fn refresh_after_a_larger_replacement_forgets_the_old_limit() {
        let mut record = Record::new("limit");
        record.add(&cut("auto", 571_000, 9));
        record.add(&answer(120_000));
        assert_eq!(record.refresh().unwrap().shortened_at, Some(571_000));
        let mut replacement = Record::new("larger");
        replacement.add(&words(1000));
        replacement.add(&answer(340_000));
        std::fs::rename(&replacement.0, &record.0).unwrap();
        assert_eq!(record.refresh().unwrap().sign(false), "340k");
    }

    #[test]
    fn refresh_after_a_longer_rewrite_forgets_the_old_answer() {
        let mut record = Record::new("regrown");
        record.add(&answer(120_000));
        assert_eq!(record.refresh().unwrap().tokens, 120_000);
        record.1.set_len(0).unwrap();
        record.add(&words(1000));
        assert_eq!(record.refresh(), None);
    }

    #[test]
    fn what_is_known_stays_while_the_record_grows_and_goes_with_it() {
        let mut record = Record::new("grows");
        record.add(&cut("auto", 571_000, 9));
        record.add(&answer(100_000));
        let first = record.read(Seen::default());
        let warm = record.refresh().unwrap();
        for _ in 0..40 {
            record.add(&words(STEP as usize));
        }
        // No answer in the near end and the shortening far away: both are still known.
        assert_eq!(two(record.read(first)), (Some(100_000), Some(571_000)));
        assert_eq!(record.refresh(), Some(warm));
        record.add(&cut("auto", 967_000, 44_000));
        assert_eq!(two(record.read(first)), (Some(44_000), Some(967_000)));
        // Another record under the same name.
        let other = Seen {
            len: u64::MAX,
            ..first
        };
        let mut small = Record::new("small");
        small.add(&words(10));
        assert_eq!(two(small.read(other)), (None, None));
    }

    #[test]
    fn a_part_is_told_only_of_a_place_that_is_known() {
        let sign = |tokens, shortened_at| {
            let memory = Memory {
                tokens,
                shortened_at,
            };
            (memory.sign(false), memory.sign(true))
        };
        let both = |en: &str, tr: &str| (en.to_owned(), tr.to_owned());
        assert_eq!(sign(365_400, None), both("365k", "365k"));
        assert_eq!(sign(400, None), both("<1k", "<1k"));
        assert_eq!(sign(793_000, Some(967_000)), both("82%", "%82"));
        // The place moves by a little from time to time. Far behind it the old one does not hold any more.
        assert_eq!(sign(970_000, Some(967_000)), both("100%", "%100"));
        assert_eq!(sign(700_000, Some(571_000)), both("700k", "700k"));
        assert_eq!(sign(5_000, Some(0)), both("5k", "5k"));
    }
}
