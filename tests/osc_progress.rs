//! Real tmux regression: an OSC 9;4 progress bar reaches the classifier (#57).
#![cfg(unix)]

use std::{
    env, fs,
    io::ErrorKind,
    os::unix::fs::{DirBuilderExt, FileTypeExt},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const KOVAN: &str = env!("CARGO_BIN_EXE_kovan");
const SESSION: &str = "progress";

/// A private directory that is removed when the value goes out of scope:
/// on success, on a skip and on a failed assertion alike.
struct TempDir(PathBuf);

/// Parallel tests in one process can read the same clock value (macOS gives
/// microseconds), so a per-process counter keeps their directory names apart.
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

impl TempDir {
    fn new() -> Self {
        let mut base = env::temp_dir();
        if !base.is_absolute() || base.as_os_str().len() > 55 {
            base = PathBuf::from("/tmp");
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("kp-{}-{stamp:x}-{n}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // An exiting tmux server may unlink its socket at the same moment.
        let mut result = Ok(());
        for _ in 0..50 {
            result = fs::remove_dir_all(&self.0);
            if result.is_ok() || !self.0.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        if !thread::panicking() {
            panic!("{} was not removed: {result:?}", self.0.display());
        }
    }
}

// Field order matters: `Drop for Server` ends the session, then `dir` is removed.
struct Server {
    socket: PathBuf,
    dir: TempDir,
}

fn checked(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim_end().into()
}

impl Server {
    fn start() -> Option<Self> {
        let dir = TempDir::new();
        let server = Self {
            socket: dir.0.join("sock"),
            dir,
        };
        let version = server.command("tmux").arg("-V").output();
        if matches!(&version, Err(e) if e.kind() == ErrorKind::NotFound) {
            eprintln!("SKIP progress integration: tmux unavailable");
            return None;
        }
        checked(version.unwrap());
        Some(server)
    }

    fn command(&self, exe: &str) -> Command {
        let dir = &self.dir.0;
        let core = Path::new(KOVAN)
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("core");
        let path = env::var_os("PATH").unwrap_or_default();
        let search = env::join_paths(std::iter::once(core).chain(env::split_paths(&path))).unwrap();
        let mut command = Command::new(exe);
        command
            .current_dir(dir)
            .stdin(Stdio::null())
            .env_remove("TMUX")
            .env_remove("TMUX_PANE")
            .env("HOME", dir)
            .env("XDG_CONFIG_HOME", dir)
            .env("TMPDIR", dir)
            .env("PATH", search)
            .arg("-S")
            .arg(&self.socket);
        command
    }

    fn tmux(&self, args: &[&str]) -> String {
        checked(self.command("tmux").args(args).output().unwrap())
    }

    /// A pane that emits `sequence` once and then only holds its terminal open.
    /// Several program arguments make tmux exec the program without a shell of its own.
    fn pane(&self, create: &[&str], sequence: &str) -> String {
        let script = format!("printf '{sequence}'; exec cat -u");
        let mut args = create.to_vec();
        args.extend(["-P", "-F", "#{pane_id}", "/bin/sh", "-c", &script]);
        let id = self.tmux(&args);
        self.tmux(&["set-option", "-p", "-t", &id, "@kovan-agent", "kiro"]);
        id
    }

    fn list(&self) -> serde_json::Value {
        let out = self
            .command(KOVAN)
            .args(["-t", SESSION, "list"])
            .output()
            .unwrap();
        serde_json::from_str(&checked(out)).unwrap()
    }

    fn snapshot(&self) -> serde_json::Value {
        let out = self.command(KOVAN).arg("snapshot").output().unwrap();
        let doc: serde_json::Value = serde_json::from_str(&checked(out)).unwrap();
        assert_eq!(doc["panes"].as_array().unwrap().len(), 1, "{doc}");
        doc["panes"][0].clone()
    }

    fn wait_for_row(&self, id: &str, marker: &str) {
        let end = Instant::now() + Duration::from_secs(5);
        while !self
            .tmux(&["capture-pane", "-p", "-t", id])
            .contains(marker)
        {
            assert!(Instant::now() < end, "pane did not show {marker}");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if !fs::symlink_metadata(&self.socket).is_ok_and(|m| m.file_type().is_socket()) {
            return;
        }
        let result = self
            .command("tmux")
            .args(["kill-session", "-t", &format!("={SESSION}")])
            .output();
        if !thread::panicking() {
            assert!(
                result.is_ok_and(|o| o.status.success()),
                "private test session teardown failed"
            );
        }
    }
}

/// False when the tmux in use has no progress-bar formats, so there is nothing to test.
fn progress_reaches_the_classifier(server: &Server) -> bool {
    // A pane that never set a bar gives no progress evidence at all.
    let quiet = server.pane(
        &[
            "-f",
            "/dev/null",
            "new-session",
            "-d",
            "-s",
            SESSION,
            "-x",
            "80",
            "-y",
            "24",
        ],
        "",
    );
    // Probe before waiting for a bar: a tmux that knows the format answers "hidden" for
    // this pane, and one that does not expands the unknown name to nothing.
    let probe = server.tmux(&["display-message", "-p", "-t", &quiet, "#{pane_pb_state}"]);
    if !supports_progress(&probe) {
        return false;
    }
    assert_eq!(probe, "hidden", "a pane without a bar");
    // Kiro's manifest reads an indeterminate bar (OSC 9;4;3) as working.
    let busy = server.pane(
        &["new-window", "-d", "-t", &format!("{SESSION}:")],
        r"\033]9;4;3\033\\",
    );

    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let state = server.tmux(&["display-message", "-p", "-t", &busy, "#{pane_pb_state}"]);
        if state == "indeterminate" {
            break;
        }
        assert!(Instant::now() < end, "tmux never saw the bar: {state:?}");
        thread::sleep(Duration::from_millis(40));
    }

    let rows = server.list();
    let row = |id: &str| {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id)
            .unwrap_or_else(|| panic!("{id} missing in {rows}"))
    };
    let pair = |id: &str| {
        (
            row(id)["state"].as_str().unwrap().to_owned(),
            row(id)["detail"].as_str().unwrap().to_owned(),
        )
    };
    assert_eq!(row(&busy)["agent"], "kiro");
    assert_eq!(
        pair(&busy),
        ("working".into(), "osc_progress_working".into()),
        "{rows}"
    );
    assert_eq!(
        pair(&quiet),
        ("unknown".into(), "no_match".into()),
        "{rows}"
    );
    true
}

/// tmux expands a format name it does not know to an empty string.
fn supports_progress(pane_pb_state: &str) -> bool {
    !pane_pb_state.is_empty()
}

#[test]
fn a_progress_bar_set_by_the_pane_reaches_the_classifier() {
    let Some(server) = Server::start() else {
        return;
    };
    let dir = server.dir.0.clone();
    let ran = progress_reaches_the_classifier(&server);
    drop(server);
    assert!(!dir.exists(), "{} was left behind", dir.display());
    if !ran {
        eprintln!("SKIP progress integration: this tmux has no #{{pane_pb_state}}");
    }
}

#[test]
fn an_older_tmux_is_skipped_not_failed() {
    assert!(!supports_progress(""));
    for state in ["hidden", "indeterminate", "normal", "error", "paused"] {
        assert!(supports_progress(state), "{state}");
    }
}

#[test]
fn the_private_directory_is_removed_on_every_path() {
    // Normal return, which is also the skip path of the test above.
    let dir = TempDir::new();
    let path = dir.0.clone();
    fs::write(path.join("sock"), "").unwrap();
    fs::create_dir(path.join("nested")).unwrap();
    assert!(path.is_dir());
    drop(dir);
    assert!(!path.exists());

    // A failed assertion unwinds through the same Drop.
    let seen = std::sync::Mutex::new(PathBuf::new());
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let dir = TempDir::new();
        *seen.lock().unwrap() = dir.0.clone();
        fs::write(dir.0.join("left"), "").unwrap();
        panic!("expected failure inside the test");
    }));
    assert!(failed.is_err());
    let path = seen.into_inner().unwrap();
    assert!(path.is_absolute() && !path.exists(), "{}", path.display());
}

#[test]
fn claude_live_shell_summary_survives_status_rows() {
    let Some(server) = Server::start() else {
        return;
    };
    let sequence = concat!(
        "✻ Finished · 2 shells still running\\n",
        "※ Recap: the build finished and the sample\\n  report is ready.\\n",
        "● How is Claude doing this session? (optional)\\n  1: Bad   2: Fine   3: Good   0: Dismiss\\n",
        "                    ◎ /goal active (2h)\\n",
        "                                        new task? /clear to save 648.9k tokens\\n",
        "──────────────\\n❯ \\n──────────────\\n",
        "  project\\n  ⏵⏵ accept edits on · 2 shells · ↓ to manage\\n"
    );
    let id = server.pane(
        &[
            "-f",
            "/dev/null",
            "new-session",
            "-d",
            "-s",
            SESSION,
            "-x",
            "100",
            "-y",
            "24",
        ],
        sequence,
    );
    server.tmux(&["set-option", "-p", "-t", &id, "@kovan-agent", "claude"]);
    let rows = server.list();
    let row = &rows[0];
    assert_eq!(row["id"], id);
    assert_eq!(row["detail"], "background_footer_working", "{row}");
    assert_eq!(row["state"], "working");
    assert_eq!(row["work_mode"], "background");
    assert_no_jobs(&server.snapshot());
}

fn assert_no_jobs(row: &serde_json::Value) {
    for key in ["job_count", "job_scope", "job_source", "job_observed_ms"] {
        assert!(row.get(key).is_none(), "{row}");
    }
}

#[test]
fn a_title_from_another_process_cannot_date_the_old_status_row() {
    for (agent, frame) in [
        ("codex", "• Working (52s • esc to interrupt) · 7 background terminals running · ↓ to view\n──────────\n› Ask Codex to do anything\n──────────\nGPT-6 · project\n← for agents · ? for shortcuts"),
        ("claude", "✻ Waiting for 3 background agents to finish\n──────────\n❯ \n──────────\n  ? for shortcuts"),
    ] {
        let Some(server) = Server::start() else { return };
        let program = server.dir.0.join(agent);
        checked(Command::new("/bin/bash")
            .args(["-c", r#"source tests/stand-in.sh; stand_in "$1""#, "agent"])
            .arg(&program).output().unwrap());
        // Different foreground jobs of the same kind under a single pane.
        // The replacement writes no cells, even after the old evidence expires.
        let script = r#"set -m
stty -echo
"$1" --norc -c 'printf "%s\n" "$1"; read -r line' original "$2"
"$1" --norc -c 'read -r line; printf "\033]2;title-only\007"; read -r line' replacement
exec sleep 30"#;
        let id = server.tmux(&["-f", "/dev/null", "new-session", "-d", "-s", SESSION,
            "-x", "120", "-P", "-F", "#{pane_id}", "/bin/bash", "--norc", "-c",
            script, "parent", program.to_str().unwrap(), frame]);
        server.tmux(&["set-option", "-pt", &id, "@kovan-agent", agent]);
        server.wait_for_row(&id, "? for shortcuts");
        let capture = || server.tmux(&["capture-pane", "-pt", &id]);
        let screen = capture();
        let first = server.snapshot();
        assert_eq!(first["state"], "working", "{first}");
        server.tmux(&["send-keys", "-t", &id, "Enter"]);
        thread::sleep(Duration::from_millis(6250));
        let silent = server.snapshot();
        assert_ne!(first["process"], silent["process"]);
        assert_eq!(first["pin"], silent["pin"]);
        assert_eq!(first["printed_ms"], silent["printed_ms"]);
        assert_no_jobs(&silent);
        server.tmux(&["send-keys", "-t", &id, "Enter"]);
        let until = Instant::now() + Duration::from_secs(5);
        while server.tmux(&["display-message", "-pt", &id, "#{pane_title}"]) != "title-only" {
            assert!(Instant::now() < until);
            thread::sleep(Duration::from_millis(20));
        }
        let title = server.snapshot();
        assert_eq!(title["process"], silent["process"]);
        assert_eq!(title["pin"], first["pin"]);
        assert_eq!(capture(), screen);
        assert!(title["printed_ms"].as_u64().unwrap() >= first["printed_ms"].as_u64().unwrap() + 6000);
        assert_eq!(title["state"], first["state"]);
        assert_no_jobs(&title);
    }
}

#[test]
fn snapshot_monitor_count_expires_without_a_state_change() {
    let Some(server) = Server::start() else {
        return;
    };
    // Run the real hook from the foreground process. Only the event is input.
    let script = r#"n=0
    while IFS= read -r event; do
        "$1" hook claude <<< "$event"
        n=$((n+1))
        printf '\033[H\033[2Jready %s\n──────────────\n❯ \n──────────────\n  ? for shortcuts\n' "$n"
    done"#;
    let id = server.tmux(&[
        "-f",
        "/dev/null",
        "new-session",
        "-d",
        "-s",
        SESSION,
        "-P",
        "-F",
        "#{pane_id}",
        "/bin/bash",
        "--norc",
        "-c",
        script,
        "agent",
        KOVAN,
    ]);
    server.tmux(&["set-option", "-p", "-t", &id, "@kovan-agent", "claude"]);
    let send = |event: &str, n| {
        server.tmux(&["send-keys", "-t", &id, "-l", event]);
        server.tmux(&["send-keys", "-t", &id, "Enter"]);
        let ready = format!("ready {n}");
        server.wait_for_row(&id, &ready);
        server.snapshot()
    };
    let stop =
        r#"{"hook_event_name":"Stop","background_tasks":[{"type":"monitor"},{"type":"monitor"}]}"#;
    let first = send(stop, 1);
    let monitor_time = |row: &serde_json::Value| {
        row["signals"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["signal"] == "monitoring")
            .unwrap()["at_ms"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(first["job_count"], 2, "{first}");
    assert_eq!(first["state"], "idle", "{first}");
    assert_eq!(first["job_scope"], "tasks");
    assert_eq!(first["job_source"], "hook");
    assert_eq!(first["job_observed_ms"], monitor_time(&first));
    let missing = send(r#"{"hook_event_name":"Stop"}"#, 2);
    assert_no_jobs(&missing);
    let empty = send(r#"{"hook_event_name":"Stop","background_tasks":[]}"#, 3);
    assert_no_jobs(&empty);
    let mixed = send(
        r#"{"hook_event_name":"Stop","background_tasks":[{"type":"monitor"},{"type":"subagent"}]}"#,
        4,
    );
    assert_eq!(mixed["job_count"], 2);
    assert_eq!(mixed["work_mode"], "waiting");
    // Compare the original boot-clock stamp across reads. Each pass
    // independently converts that instant to Unix milliseconds.
    let stamp = || server.tmux(&["show-options", "-pqv", "-t", &id, "@kovan-counted"]);
    let counted = stamp();
    assert!(counted.parse::<u64>().unwrap() > 0);
    assert_eq!(mixed["job_observed_ms"], monitor_time(&mixed));
    let permission = send(
        r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"one"}}"#,
        5,
    );
    assert_eq!(permission["state"], "blocked");
    assert_eq!(permission["job_count"], 2);
    assert_eq!(stamp(), counted);
    assert_eq!(permission["job_observed_ms"], monitor_time(&permission));
    assert!(
        permission["job_observed_ms"].as_u64().unwrap() < mixed["captured_ms"].as_u64().unwrap()
    );
    let turn = send(r#"{"hook_event_name":"UserPromptSubmit"}"#, 6);
    assert_no_jobs(&turn);
    let ended = send(
        r#"{"hook_event_name":"Stop","background_tasks":[{"type":"shell"}]}"#,
        7,
    );
    assert_no_jobs(&ended);
    let again = send(stop, 8);
    assert_eq!(again["job_count"], 2);
    thread::sleep(Duration::from_millis(6100));
    let later = server.snapshot();
    assert_eq!(later["state"], again["state"]);
    assert_eq!(later["process"], again["process"]);
    assert_no_jobs(&later);
    assert_eq!(send(stop, 9)["job_count"], 2);
    server.tmux(&[
        "respawn-pane",
        "-k",
        "-t",
        &id,
        "/bin/bash",
        "--norc",
        "-c",
        script,
        "agent",
        KOVAN,
    ]);
    let next = server.snapshot();
    assert_ne!(next["process"], first["process"]);
    assert_no_jobs(&next);
    let fresh = send(
        r#"{"hook_event_name":"Stop","background_tasks":[{"type":"monitor"},{"type":"monitor"},{"type":"monitor"},{"type":"monitor"},{"type":"monitor"}]}"#,
        1,
    );
    assert_eq!(fresh["job_count"], 5, "{fresh}");
    assert_eq!(fresh["job_source"], "hook");
    assert_eq!(fresh["job_observed_ms"], monitor_time(&fresh));
}

#[test]
fn claude_retry_hint_in_list_and_inbox() {
    // Claude writes newlines and indents the continuations itself.
    for (width, error) in [
        ("40", "∷ API Error: 500 This is a server-side\n  issue, usually temporary — try again\n  in a moment. Request ID: example."),
        ("80", "∷ API Error: 500 This is a server-side issue, usually temporary — try again\n  in a moment. Request ID: example."),
        ("96", "∷ API Error: 500 This is a server-side issue, usually temporary — try again in a moment.\n  Request ID: example."),
        ("200", "∷ API Error: 500 This is a server-side issue, usually temporary — try again in a moment. Request ID: example."),
    ] {
        check_retry_hint(width, error);
    }
}

fn check_retry_hint(width: &str, error: &str) {
    let Some(server) = Server::start() else {
        return;
    };
    let create = [
        "-f",
        "/dev/null",
        "new-session",
        "-d",
        "-s",
        SESSION,
        "-x",
        width,
    ];
    let mut expected = Vec::new();
    let failed = ("last_turn_failed", "turn failed");
    let draft = ("composer_has_text", "unsent input");
    for (body, (detail, item)) in [
        (r"\033[2mSend a message to try again\033[0m", failed),
        (
            r"\033[7mS\033[0;2mend a message to try again\033[0m",
            failed,
        ),
        ("Send a message to try again", draft),
        (r"my draft\n  Send a message to try again", draft),
        ("normal draft", draft),
        (r"\033[2mSend a message to try again later\033[0m", draft),
    ] {
        let id = server.pane(
            if expected.is_empty() {
                &create
            } else {
                &["new-window", "-d"]
            },
            &format!("{error}\\n──────────\\n❯ {body}\\n──────────\\n"),
        );
        server.tmux(&["set-option", "-p", "-t", &id, "@kovan-agent", "claude"]);
        assert_eq!(
            server.tmux(&["display-message", "-pt", &id, "#{pane_width}"]),
            width
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        let screen = loop {
            let text = server.tmux(&["capture-pane", "-p", "-t", &id]);
            if text.matches("──────────").count() == 2 {
                break text;
            }
            assert!(Instant::now() < deadline, "missing box at {width}: {text}");
            thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(screen.split_once("\n────").unwrap().0, error, "{screen}");
        expected.push((id, detail, item));
    }
    let rows = server.list();
    let inbox = checked(
        server
            .command(KOVAN)
            .args(["-t", SESSION, "inbox", "--json"])
            .output()
            .unwrap(),
    );
    let report: serde_json::Value = serde_json::from_str(&inbox).unwrap();
    let items = report["items"].as_array().unwrap();
    assert_eq!(items.len(), expected.len(), "{rows}");
    assert!(!inbox.contains("Send a message"), "{inbox}");
    // What another computer is told: the state as it is, and the failed turn beside it.
    let told = checked(
        server
            .command(KOVAN)
            .arg("machine-inventory")
            .output()
            .unwrap(),
    );
    assert!(!told.contains("Send a message"), "{told}");
    let told: serde_json::Value = serde_json::from_str(&told).unwrap();
    let told = told["panes"].as_array().unwrap();
    for (id, detail, item) in expected {
        let number: u64 = id[1..].parse().unwrap();
        let there = |r: &&serde_json::Value| r["pin"]["pane"] == number;
        let far = told.iter().find(there).unwrap();
        assert_eq!(far["state"], "unknown", "{far}");
        let mark = (detail == "last_turn_failed").then_some(&serde_json::Value::Bool(true));
        assert_eq!(far.get("turn_failed"), mark, "{far}");
        let find = |r: &&serde_json::Value| r["id"] == id;
        let row = rows.as_array().unwrap().iter().find(find).unwrap();
        assert_eq!(row["state"], "unknown", "{row}");
        assert_eq!(row["detail"], detail, "{row}");
        assert_eq!(items.iter().find(find).unwrap()["state"], item);
    }
}

#[test]
fn live_claude_suggestion_and_draft_have_distinct_attributes() {
    let Some(server) = Server::start() else {
        return;
    };
    let create = [
        "-f",
        "/dev/null",
        "new-session",
        "-d",
        "-s",
        SESSION,
        "-x",
        "100",
        "-y",
        "24",
    ];
    let mut expected = Vec::new();
    // The last one: nothing but the line speaks against rest. The state stays unknown for whoever sends there.
    let rests =
        |body: &str, footer: &str| !footer.contains("shells") && !body.contains("Suggested");
    for (body, footer, state, detail) in [
        ("plain draft", "shortcuts", "unknown", "composer_has_text"),
        (
            "plain draft",
            "⏵⏵ accept edits on · 3 shells · ↓ to manage",
            "unknown",
            "composer_has_text",
        ),
        (
            "\\033[2mHint\\033[0m draft",
            "shortcuts",
            "unknown",
            "composer_has_text",
        ),
        (
            "draft\\033[2m hint\\033[0m",
            "shortcuts",
            "unknown",
            "composer_has_text",
        ),
        (
            "\\033[38;2;2;100;100mcolored draft\\033[0m",
            "shortcuts",
            "unknown",
            "composer_has_text",
        ),
        (
            "\\033[2mSuggested next action\\033[0m",
            "shortcuts",
            "idle",
            "live_prompt_box",
        ),
        (
            "\\033[2mSuggested next action\\033[0m",
            "⏵⏵ accept edits on · 3 shells · ↓ to manage",
            "working",
            "background_footer_working",
        ),
    ] {
        let top = if footer.contains("shells") {
            " Project summary ─"
        } else {
            "──────────"
        };
        let sequence = format!(
            "✻ Finished · 3 shells still running\\n{top}\\n❯ {body}\\n──────────\\n{footer}\\n"
        );
        let id = server.pane(
            if expected.is_empty() {
                &create
            } else {
                &["new-window", "-d"]
            },
            &sequence,
        );
        server.tmux(&["set-option", "-p", "-t", &id, "@kovan-agent", "claude"]);
        expected.push((id, state, detail, rests(body, footer)));
    }
    let rows = server.list();
    for (id, state, detail, rests) in expected {
        let row = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap();
        assert_eq!(row["state"], state, "{row}");
        assert_eq!(row["detail"], detail, "{row}");
        assert_eq!(row.get("draft") == Some(&true.into()), rests, "{row}");
        assert_eq!(row.get("draft").is_some(), rests, "{row}");
        if state == "working" {
            assert_eq!(row["work_mode"], "background");
        }
    }
}
