//! Reuse only a classification, never screen text. The worker owns the cache.
use super::{Entry, Mux, ReadStatus};
use std::{
    cell::RefCell,
    collections::HashMap,
    time::{Duration, Instant},
};

/// The state, the rule that says so, and whether a line that nobody has sent is all that speaks against rest.
type Reading = (String, String, bool);
#[derive(Eq, PartialEq, Hash)]
struct Key {
    socket: Vec<String>,
    session: String,
    window: String,
    pane: String,
    pid: u32,
    agent: String,
}
struct Value {
    token: String,
    title: String,
    progress: String,
    at: Instant,
    reading: Reading,
}
thread_local! {
    static CACHE:RefCell<HashMap<Key,Value>>=RefCell::new(HashMap::new());
}

/// For a reading that has to be new from end to end.
pub(super) fn forget() {
    CACHE.with(|cache| cache.borrow_mut().clear());
}

/// What stands for this pane, and what of it has to be the same for that to count.
fn asked(mux: &Mux, row: &Entry<'_>, agent: &str) -> (Key, String, bool) {
    let key = Key {
        socket: mux.socket.clone(),
        session: row.session.into(),
        window: row.window.into(),
        pane: row.id.into(),
        pid: row.pid,
        agent: agent.into(),
    };
    // Compare what the classifier is given, not tmux's raw text: the percent of an
    // indeterminate bar, or of a hidden one, changes nothing in the reading.
    let progress = crate::detect::osc_progress(row.progress);
    let valid = row.pid != 0
        && row
            .generation
            .split_once(':')
            .is_some_and(|(n, _)| n.parse::<u64>().is_ok());
    (key, progress, valid)
}

fn kept(key: &Key, row: &Entry<'_>, progress: &str) -> Option<Reading> {
    CACHE.with(|cache| {
        let cache = cache.borrow();
        let value = cache.get(key).filter(|v| {
            v.at.elapsed() < Duration::from_millis(800)
                && v.token == row.generation
                && v.title == row.title
                && v.progress == progress
        });
        value.map(|v| v.reading.clone())
    })
}

/// Its screen need not be asked for: `detect` has the answer. When that has got too old in between, `detect` asks by itself.
pub(super) fn has(mux: &Mux, row: &Entry<'_>, agent: &str) -> bool {
    let (key, progress, valid) = asked(mux, row, agent);
    valid && kept(&key, row, &progress).is_some()
}

pub(super) fn detect(
    mux: &Mux,
    row: &Entry<'_>,
    agent: &str,
    read: impl FnOnce() -> Option<String>,
) -> (Reading, ReadStatus) {
    let (key, progress, valid) = asked(mux, row, agent);
    if let Some(reading) = valid.then(|| kept(&key, row, &progress)).flatten() {
        return (reading, ReadStatus::Ok);
    }
    let Some(screen) = read() else {
        CACHE.with(|cache| cache.borrow_mut().remove(&key));
        // The status carries the failure. The detail is display text only (#65).
        let nothing = ("unknown".into(), "snapshot unavailable".into(), false);
        return (nothing, ReadStatus::Unavailable);
    };
    let (state, detail) =
        crate::detect::classify_with_progress(agent, &screen, row.title, &progress);
    let draft = detail == "composer_has_text"
        && crate::detect::rests_with_draft(agent, &screen, row.title, &progress);
    let reading = (state, detail, draft);
    if valid {
        CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= 512 {
                cache.clear();
            }
            cache.insert(
                key,
                Value {
                    token: row.generation.into(),
                    title: row.title.into(),
                    progress,
                    at: Instant::now(),
                    reading: reading.clone(),
                },
            );
        });
    }
    (reading, ReadStatus::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Without the line that nobody has sent, which has its own test.
    fn detect(
        mux: &Mux,
        row: &Entry<'_>,
        agent: &str,
        read: impl FnOnce() -> Option<String>,
    ) -> (String, String, ReadStatus) {
        let ((state, detail, _), status) = super::detect(mux, row, agent, read);
        (state, detail, status)
    }

    #[test]
    fn a_line_that_nobody_has_sent_is_kept_with_its_reading() {
        let mux = Mux {
            socket: vec!["-L".into(), "a line".into()],
            anchor: None,
        };
        let rule = "─".repeat(40);
        let screen =
            |field: &str| format!("⏺ Done.\n\n{rule}\n❯{field}\n{rule}\n  ? for shortcuts\n");
        let read = |generation: &str, screen: Option<String>| {
            let raw = format!(
                "$1 @1 %8 9 {generation} 1 1 0 0 0 1 work claude - 0 0 - - - - host test test :"
            )
            .split(' ')
            .map(|field| if field == "-" { "" } else { field })
            .collect::<Vec<_>>()
            .join("\t");
            let entry = crate::mux::parse_inventory(&raw).unwrap().remove(0);
            super::detect(&mux, &entry, "claude", || screen).0
        };
        let draft = ("unknown".into(), "composer_has_text".into(), true);
        assert_eq!(read("1:84:30", Some(screen(" half a line"))), draft);
        assert_eq!(read("1:84:30", None), draft);
        let like_an_answer = ("unknown".into(), "composer_has_text".into(), false);
        assert_eq!(read("2:84:30", Some(screen(" 1. This"))), like_an_answer);
        assert_eq!(read("3:84:30", Some(screen(""))).0, "idle");
        assert!(!read("3:84:30", None).2);
    }

    #[test]
    fn stable_output_hits_cache_and_title_output_and_pid_invalidate() {
        let mux = Mux {
            socket: vec![],
            anchor: None,
        };
        let mut e = Entry {
            session_name: "test",
            socket_path: "test",
            session: "$1",
            window: "@1",
            id: "%1",
            pid: 3,
            active: true,
            dead: false,
            in_mode: false,
            index: "1",
            window_name: "work",
            unique_window_name: true,
            command: "codex",
            label: "",
            title: "Action Required",
            report: "",
            sample: false,
            task: "",
            lane: "",
            progress: "hidden:0",
            generation: "1:84:30",
        };
        assert_eq!(
            detect(&mux, &e, "codex", || Some(String::new())).0,
            "blocked"
        );
        assert_eq!(
            detect(&mux, &e, "codex", || panic!(
                "unchanged output was read again"
            ))
            .0,
            "blocked"
        );
        e.title = "⠋ working";
        assert_eq!(
            detect(&mux, &e, "codex", || Some(String::new())).0,
            "working"
        );
        e.generation = "2:84:30";
        assert_eq!(detect(&mux, &e, "codex", || None).0, "unknown");
        let _ = detect(&mux, &e, "codex", || Some(String::new()));
        e.pid = 4;
        assert_eq!(detect(&mux, &e, "codex", || None).0, "unknown");
        e.generation = ":84:30";
        let _ = detect(&mux, &e, "codex", || Some(String::new()));
        assert_eq!(detect(&mux, &e, "codex", || None).0, "unknown");
        // #65: a failed read, a fresh read and a cache hit each report a typed status.
        e.generation = "3:84:30";
        assert_eq!(
            detect(&mux, &e, "codex", || None).2,
            ReadStatus::Unavailable
        );
        assert_eq!(
            detect(&mux, &e, "codex", || Some(String::new())).2,
            ReadStatus::Ok
        );
        assert_eq!(
            detect(&mux, &e, "codex", || panic!(
                "unchanged output was read again"
            ))
            .2,
            ReadStatus::Ok
        );
    }

    #[test]
    fn a_changed_progress_bar_invalidates_the_cached_reading() {
        let mux = Mux {
            socket: vec![],
            anchor: None,
        };
        let raw = |bar: &str| {
            format!("$1 @1 %7 9 1:84:30 1 1 0 0 0 1 work kiro - 0 0 - - - - host test test {bar}")
                .split(' ')
                .map(|field| if field == "-" { "" } else { field })
                .collect::<Vec<_>>()
                .join("\t")
        };
        let read = |bar: &str, screen: Option<&str>| {
            let raw = raw(bar);
            let entry = crate::mux::parse_inventory(&raw).unwrap().remove(0);
            detect(&mux, &entry, "kiro", || screen.map(str::to_owned))
        };
        assert_eq!(read("hidden:0", Some("")).0, "unknown");
        // Same output generation and title: only the bar changed.
        assert_eq!(
            read("indeterminate:0", Some("")),
            (
                "working".into(),
                "osc_progress_working".into(),
                crate::mux::ReadStatus::Ok
            )
        );
        assert_eq!(
            read("indeterminate:0", None),
            (
                "working".into(),
                "osc_progress_working".into(),
                crate::mux::ReadStatus::Ok
            )
        );
        // The cache holds the normalized payload. A raw value that maps to the same
        // payload is not a change: no recapture, and a failed capture cannot be reached.
        assert_eq!(
            read("indeterminate:40", None),
            (
                "working".into(),
                "osc_progress_working".into(),
                crate::mux::ReadStatus::Ok
            )
        );
        assert_eq!(read("hidden:0", Some("")).0, "unknown");
        assert_eq!(
            read("hidden:40", None),
            (
                "unknown".into(),
                "no_match".into(),
                crate::mux::ReadStatus::Ok
            )
        );
        assert_eq!(
            read("normal:101", None),
            (
                "unknown".into(),
                "no_match".into(),
                crate::mux::ReadStatus::Ok
            )
        );
        assert_eq!(
            read(":", None),
            (
                "unknown".into(),
                "no_match".into(),
                crate::mux::ReadStatus::Ok
            )
        );
        // A different payload is a change and needs a fresh capture.
        assert_eq!(read("indeterminate:0", None).1, "snapshot unavailable");
        assert_eq!(
            read("indeterminate:0", None).2,
            crate::mux::ReadStatus::Unavailable
        );
    }
}
