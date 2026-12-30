//! `kovan question PIN`: what one agent asks, as it stands on its screen. It reads and never answers.
use super::{hook, join, lifecycle, machines::Pin, Known, Mux};
use crate::{
    detect::{
        self, launcher,
        question::{Kind, Question, Reading},
    },
    observe::hook::{Question as Asked, Record},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    time::Duration,
};

const VERSION: u8 = 1;
const IDENTITY: &str =
    "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}";

/// The last digit that KOVAN has given this pane: `HASH.GENERATION.WIDTH.HEIGHT.TIME`, the question, `Look::output` before the digit,
/// and milliseconds since the computer was started. It lies on the pane, for each view on this server has to know it.
pub(super) const ANSWERED: &str = "@kovan-answered";

/// So long behind a digit the same question has to stand there still, before it gets another one. A program may think for a while with
/// its old question on the screen and something that turns beside it.
const TWICE: u64 = 3_000;

#[derive(Serialize)]
struct Process {
    pid: u32,
    started: u64,
}

#[derive(Serialize)]
struct Answer {
    version: u8,
    captured_ms: u64,
    pin: Pin,
    process: Process,
    question: Option<Box<Question>>,
}

/// No evidence is not "no question".
fn seen(reading: Reading) -> io::Result<Option<Box<Question>>> {
    match reading {
        Reading::Asked(question) => Ok(Some(question)),
        Reading::Nothing => Ok(None),
        Reading::Hidden => Err(io::Error::other(
            "the agent shows an older part of its screen; a question can wait behind it",
        )),
    }
}

/// Only when the record holds one open question, and one that fits: which of several is on the screen, nobody can tell.
fn since(record: &Record, kind: Kind) -> Option<u64> {
    let [asked] = record.questions.as_slice() else {
        return None;
    };
    // A plan is a choice on the screen and an approval for the hook.
    match (kind, asked.kind) {
        (Kind::Permission | Kind::Choice, Asked::Approval) | (Kind::Choice, Asked::Input) => {
            Some(asked.at)
        }
        _ => None,
    }
}

/// One look at the screen of an agent.
pub(super) struct Look {
    captured_ms: u64,
    process: (u32, u64),
    pub question: Option<Box<Question>>,
    /// `pane_output_generation:pane_width:pane_height`, read before the screen. The server adds one to the first for each piece of
    /// output of the pane, before that is on the screen. So while these three are the same, the screen is the one of this look.
    pub output: String,
    /// `ANSWERED`, read before the screen as well. What does not belong into it is an `x`.
    pub answered: String,
}

/// Keys have gone, and tmux has not said to the end what the generation was. So it is the one of the next look: later than the truth, and
/// a digit waits for one more output at most.
pub(super) const UNKNOWN: u64 = u64::MAX;

/// The line that tmux gives behind keys: the generation, and a dot when it is whole.
pub(super) fn behind_keys(line: &str) -> u64 {
    let number = line.trim_end().strip_suffix('.');
    number
        .and_then(|number| numbers(std::iter::once(number)))
        .map_or(UNKNOWN, |[number]| number)
}

impl Look {
    pub(super) fn generation(&self) -> Option<u64> {
        numbers(self.output.split(':')).map(|[generation, _, _]| generation)
    }

    /// What `ANSWERED` says behind a digit for the question of this look. None: it gets no digit now, from nobody.
    ///
    /// Two digits for one question: the first one is on its way, and the program still shows what it asked. The second would meet what
    /// comes behind it. So it goes only when the program has written something, and for the same question only after a while. When the
    /// pane has another size, tmux folds the rows anew, and the same question has another hash.
    ///
    /// `typed`: the generation behind the last keys of a hand in this view. They can be an answer, too. Nobody knows for which question,
    /// so they wait for the program alone.
    pub(super) fn after_a_digit(&self, hash: &str, typed: Option<u64>, now: u64) -> Option<String> {
        // An older tmux says nothing in the place of the first.
        let [generation, width, height] = numbers(self.output.split(':'))?;
        if typed == Some(generation) {
            return None;
        }
        if !self.answered.is_empty() {
            // Only a value of our own shape goes back to tmux in a condition. With another one the door stays shut.
            let (before, rest) = self.answered.split_once('.')?;
            let [then, wide, high, at] = numbers(rest.split('.'))?;
            let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
            if before.len() != 64 || !before.bytes().all(hex) {
                return None;
            }
            let same = before == hash || (wide, high) != (width, height);
            if then == generation || (same && now.saturating_sub(at) < TWICE) {
                return None;
            }
        }
        Some(format!("{hash}.{generation}.{width}.{height}.{now}"))
    }
}

/// As many numbers as are asked for, and nothing else.
fn numbers<'a, const N: usize>(parts: impl Iterator<Item = &'a str>) -> Option<[u64; N]> {
    let number = |part: &str| {
        let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| part.parse().ok()).flatten()
    };
    let all: Option<Vec<u64>> = parts.map(number).collect();
    all?.try_into().ok()
}

pub(super) fn look(mux: &Mux, pin: &Pin) -> io::Result<Look> {
    let gone = || io::Error::other("target moved, closed or unavailable");
    let look = |format: &str| {
        mux.query(&["-N", "display-message", "-p", "-t", &pin.dest(), format])
            .map_err(|_| gone())
    };
    let captured_ms = lifecycle::now();
    let first = look(&format!(
        "{IDENTITY} #{{s/[^0-9a-f.]/x/:{ANSWERED}}} #{{s/[\x01-\x1f\x7f]/ /:{}}}\t{}",
        hook::OPTION,
        super::PANE_FORMAT
    ))?;
    let reading = join::Reading {
        captured_ms,
        wall_ms: lifecycle::now(),
        boot_ms: hook::since_boot(),
    };
    let parsed = super::parse_rows(&first, true)?;
    let [(prefix, entry)] = parsed.as_slice() else {
        return Err(gone());
    };
    let (identity, rest) = prefix.split_once(' ').ok_or_else(gone)?;
    let (answered, record) = rest.split_once(' ').ok_or_else(gone)?;
    if identity != pin.encode() || entry.dead {
        return Err(gone());
    }
    let process = launcher::subject(pin.pid)
        .ok_or_else(|| io::Error::other("cannot tell the process of this pane"))?;
    let agent = Known::of(entry, captured_ms)
        .agent
        .ok_or_else(|| io::Error::other("no agent that KOVAN knows runs in this pane"))?;
    let hidden = || io::Error::other("the pane is in copy mode; its present screen is not visible");
    if entry.in_mode {
        return Err(hidden());
    }
    let styled: &[&str] = if agent == "claude" { &["-e"] } else { &[] };
    let dest = pin.dest();
    let ask = [&["-N", "capture-pane", "-p"], styled, &["-t", &dest]].concat();
    let screen = mux
        .query_with_timeout(&ask, Duration::from_secs(2))
        .map_err(|_| io::Error::other("the screen of this pane could not be read"))?;
    // The words of a pane that was replaced meanwhile belong to nobody who was asked for.
    let after = look(&format!(
        "{IDENTITY} #{{pane_dead}} #{{pane_in_mode}}\t#{{pane_output_generation}}:#{{pane_width}}:#{{pane_height}}\t#{{s/[\x01-\x1f\x7f]/ /:{}}}",
        hook::OPTION
    ))?;
    let (status, rest) = after.split_once('\t').ok_or_else(gone)?;
    let (output, latest) = rest.split_once('\t').ok_or_else(gone)?;
    let (identity, flags) = status.split_once(' ').ok_or_else(gone)?;
    if identity != pin.encode()
        || !flags.starts_with("0 ")
        || launcher::subject(pin.pid) != Some(process)
    {
        return Err(gone());
    }
    if flags != "0 0" {
        return Err(hidden());
    }
    let progress = detect::osc_progress(entry.progress);
    let mut question = seen(detect::question::read(
        agent,
        &screen,
        entry.title,
        &progress,
    ))?;
    // Two permissions can follow one another in the same process.
    // A changing record or screen cannot date the captured question.
    if let Some(question) = question
        .as_mut()
        .filter(|_| latest == record && output == entry.generation)
    {
        question.since_ms = Record::parse(record)
            .filter(|r| r.process == process && reading.accepts(r))
            .and_then(|r| since(&r, question.kind))
            .map(|at| reading.wall(at));
    }
    Ok(Look {
        captured_ms,
        process,
        question,
        output: entry.generation.to_owned(),
        answered: answered.to_owned(),
    })
}

pub(super) fn run(mux: &Mux, args: &[&str]) -> io::Result<()> {
    let pin = match args {
        [pin] | [pin, "--json"] => Pin::parse(pin)?,
        _ => return Err(io::Error::other("use kovan question PIN [--json]")),
    };
    print(&read(mux, pin)?)
}

/// What the desk needs of an answer, its own or that of another computer.
#[derive(Deserialize)]
struct Heard {
    question: Option<Words>,
}
#[derive(Deserialize)]
struct Words {
    kind: String,
    title: String,
    detail: String,
    command: String,
}

/// One sentence out of a question, for a place that has room for one. None: nothing is asked, or its words could not be read.
fn sentence(words: &Words) -> Option<String> {
    let rows = |text: &str| -> Vec<String> {
        let row = |line: &str| line.split_whitespace().collect::<Vec<_>>().join(" ");
        text.lines().map(row).collect()
    };
    let title = rows(&words.title).join(" ");
    let detail = rows(&words.detail);
    let first = detail.iter().find(|line| !line.is_empty());
    let last = detail.iter().rfind(|line| !line.is_empty());
    // Spaces inside a command can be part of a quoted filename.
    let mut command = words
        .command
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let text = if let Some(line) = command.next() {
        // A command of several rows must not look like the first of them.
        let more = command.next().is_some();
        format!("{line}{}", if more { " …" } else { "" })
    } else if (words.kind == "choice" && !title.ends_with('?') && last.is_some())
        || (words.kind == "permission"
            && last.is_some_and(|line| line.ends_with('?') && line != "Do you want to proceed?"))
    {
        // When the opening ends exactly at the margin, the dialog can
        // be a choice. Do not include the preceding edit in its question.
        let end = detail.iter().rposition(|row| !row.is_empty())? + 1;
        let block = detail[..end]
            .iter()
            .rposition(String::is_empty)
            .map_or(0, |i| i + 1);
        let fallback = if words.kind == "choice" {
            block
        } else {
            end - 1
        };
        let begin = (block.max(end.saturating_sub(4))..end)
            .rev()
            .find(|&i| {
                ["Do you want to", "Would you like to"]
                    .iter()
                    .any(|prefix| {
                        detail[i]
                            .strip_prefix(prefix)
                            .is_some_and(|s| s.is_empty() || s.starts_with(' '))
                    })
            })
            .unwrap_or(fallback);
        detail[begin..end].join(" ")
    } else if words.kind == "choice" {
        title
    } else {
        let parts = [Some(&title), first];
        let parts: Vec<_> = parts
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect();
        parts
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(" · ")
    };
    let text: String = super::clean(text.trim()).chars().take(200).collect();
    (!text.is_empty()).then_some(text)
}

/// The sentence out of the answer of `kovan question PIN --json`.
pub(super) fn heard(answer: &[u8]) -> Option<String> {
    let heard: Heard = serde_json::from_slice(answer).ok()?;
    sentence(&heard.question?)
}

/// The sentence for a pane on this server, by its session and pane.
pub(super) fn of_pane(mux: &Mux, session: &str, pane: &str) -> Option<String> {
    if !super::valid_id(session, '$') || !super::valid_id(pane, '%') {
        return None;
    }
    // A bare pane selects an arbitrary link and can follow a move.
    // Resolve its window within the session the desk actually saw.
    let ask = [
        "-N",
        "list-panes",
        "-s",
        "-t",
        &format!("{session}:"),
        "-F",
        IDENTITY,
    ];
    let pin = mux
        .query(&ask)
        .ok()?
        .lines()
        .filter_map(|row| Pin::parse(row).ok())
        .find(|pin| {
            let (sid, id) = pin.desk_row();
            sid == session && id == pane
        })?;
    heard(&serde_json::to_vec(&read(mux, pin).ok()?).ok()?)
}

fn read(mux: &Mux, pin: Pin) -> io::Result<Answer> {
    let look = look(mux, &pin)?;
    Ok(Answer {
        version: VERSION,
        captured_ms: look.captured_ms,
        pin,
        process: Process {
            pid: look.process.0,
            started: look.process.1,
        },
        question: look.question,
    })
}

/// What a view says to an answer that it was asked to give.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Verdict {
    Go,
    /// Another question stands there, or none.
    Changed,
    /// It is the one, and a digit is no answer to it, or it is not to be seen whole.
    Refused,
}

/// Whether `n` answers the question with this hash. A window that offers the choices knows more of them, for example that one is a field
/// for text, and offers none of those.
pub(super) fn verdict(question: Option<&Question>, hash: &str, n: u32) -> Verdict {
    let Some(question) = question.filter(|question| question.hash == hash) else {
        return Verdict::Changed;
    };
    let whole = !question.truncated && !question.altered;
    let kind = matches!(question.kind, Kind::Permission | Kind::Choice);
    let same = question.choices.iter().filter(|c| c.n == Some(n)).count();
    if whole && kind && (1..=9).contains(&n) && same == 1 {
        Verdict::Go
    } else {
        Verdict::Refused
    }
}

/// `kovan classify --agent NAME --question`: the same for a screen from the standard input.
pub(super) fn classify(agent: &str) -> io::Result<()> {
    print(&classify_input(agent, io::stdin().lock())?)
}

fn classify_input(agent: &str, input: impl Read) -> io::Result<Option<Box<Question>>> {
    let screen = super::read_screen(input)?;
    if detect::canonical_agent(agent).is_none() {
        return Err(io::Error::other("unknown agent"));
    }
    seen(detect::question::read(agent, &screen, "", ""))
}

fn print(document: &impl Serialize) -> io::Result<()> {
    let mut text = serde_json::to_vec(document)?;
    text.push(b'\n');
    io::stdout().lock().write_all(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_wrap_immediately_after_opening() {
        for opening in ["Do you want to", "Would you like to"] {
            let screen = include_str!("../../tests/questions/claude-edit.txt")
                .replace("Do you want to make", &format!("{opening}\n make"));
            let Reading::Asked(question) = detect::question::read("claude", &screen, "", "") else {
                panic!("missing permission");
            };
            let answer = serde_json::to_vec(&serde_json::json!({"question":question})).unwrap();
            assert_eq!(
                heard(&answer),
                Some(format!("{opening} make this edit to a.rs?"))
            );
        }
    }

    #[test]
    fn wrapped_permission_sentence_keeps_the_question() {
        let screen = include_str!("../../tests/questions/claude-edit.txt")
            .replace("to a.rs?", "to\n src/main.rs?");
        let Reading::Asked(question) = detect::question::read("claude", &screen, "", "") else {
            panic!("missing permission");
        };
        assert_eq!(question.kind, Kind::Permission);
        let answer = serde_json::to_vec(&serde_json::json!({"question":question})).unwrap();
        assert_eq!(
            heard(&answer).as_deref(),
            Some("Do you want to make this edit to src/main.rs?")
        );
    }

    #[test]
    fn command_sentence_preserves_quoted_spaces() {
        for (command, expected) in [
            ("touch 'a  b'", "touch 'a  b'"),
            ("touch 'a  b'\n printf 'next'", "touch 'a  b' …"),
        ] {
            let screen = include_str!("../../tests/questions/claude-command.txt")
                .replace("npm run clean -- --all", command);
            let Reading::Asked(question) = detect::question::read("claude", &screen, "", "") else {
                panic!("missing command");
            };
            assert!(question.command.contains("a  b"), "{question:?}");
            let answer = serde_json::to_vec(&serde_json::json!({"question":question})).unwrap();
            assert_eq!(heard(&answer).as_deref(), Some(expected));
        }
    }

    #[test]
    fn question_replaced_during_capture_does_not_inherit_since() {
        use crate::observe::hook::{apply, event};
        let server = QuestionServer::new("replace");
        let pin = server.pin();
        let process = launcher::subject(pin.pid).unwrap();
        let at = hook::since_boot();
        let record = |time| {
            let input =
                serde_json::json!({"hook_event_name":"PermissionRequest", "tool_name":"Edit"});
            apply(
                None,
                event("claude", &input).unwrap(),
                time,
                "claude",
                process,
            )
            .text()
        };
        let old = record(at - 10_000);
        let new = record(at);
        server.tmux(&["set-option", "-pt", "%0", hook::OPTION, &old]);
        let initial = look(&server.mux, &pin).unwrap().question.unwrap();
        assert!(initial.detail.contains("a.rs?"));
        assert!(initial.since_ms.is_some());
        // Switch both the record and the real display after the first
        // metadata sample. The terminal itself signals when it has drawn B.
        let change = format!("set-hook -gu after-display-message ; set-option -pt %0 {} '{new}' ; send-keys -t %0 Enter ; wait-for painted", hook::OPTION);
        server.tmux(&["set-hook", "-g", "after-display-message", &change]);
        let next = look(&server.mux, &pin).unwrap().question.unwrap();
        assert!(next.detail.contains("b.rs?"), "{next:?}");
        assert_eq!(
            server.tmux(&["show-options", "-pqv", "-t", "%0", hook::OPTION]),
            new
        );
        assert_eq!(next.since_ms, None);
        assert!(look(&server.mux, &pin)
            .unwrap()
            .question
            .unwrap()
            .since_ms
            .is_some());
    }

    struct QuestionServer {
        mux: Mux,
        root: std::path::PathBuf,
    }

    impl QuestionServer {
        fn new(tag: &str) -> Self {
            use std::os::unix::fs::DirBuilderExt;
            let root = std::env::temp_dir().join(format!("kv-q-{tag}-{}", std::process::id()));
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&root)
                .unwrap();
            let mux = Mux {
                socket: vec!["-S".into(), root.join("s").to_str().unwrap().into()],
                anchor: None,
            };
            let server = Self { mux, root };
            let frame = include_str!("../../tests/questions/claude-edit.txt");
            let script = r#"stty -echo
printf '%s' "$1"
read -r line
printf '\033[H\033[2J%s' "$2"
"$3" -S "$4" wait-for -S painted
read -r line"#;
            server.tmux(&[
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-s",
                "first",
                "-x",
                "110",
                "-y",
                "50",
                "/bin/bash",
                "--norc",
                "-c",
                script,
                "draw",
                frame,
                &frame.replace("a.rs", "b.rs"),
                server.core().to_str().unwrap(),
                &server.mux.socket[1],
            ]);
            server.tmux(&["set-option", "-pt", "%0", "@kovan-agent", "claude"]);
            let end = std::time::Instant::now() + Duration::from_secs(5);
            while !server
                .tmux(&["capture-pane", "-pt", "%0"])
                .contains("tab to amend")
            {
                assert!(std::time::Instant::now() < end);
                std::thread::sleep(Duration::from_millis(10));
            }
            server
        }

        fn core(&self) -> std::path::PathBuf {
            std::env::current_exe()
                .unwrap()
                .ancestors()
                .nth(3)
                .unwrap()
                .join("core/tmux")
        }

        fn command(&self) -> std::process::Command {
            let mut command = std::process::Command::new(self.core());
            command
                .env_remove("TMUX")
                .env_remove("TMUX_PANE")
                .env("HOME", &self.root)
                .arg("-u")
                .args(&self.mux.socket);
            command
        }

        fn tmux(&self, args: &[&str]) -> String {
            let reply = self.command().args(args).output().unwrap();
            assert!(
                reply.status.success(),
                "{}",
                String::from_utf8_lossy(&reply.stderr)
            );
            String::from_utf8(reply.stdout).unwrap().trim().to_owned()
        }

        fn pin(&self) -> Pin {
            Pin::parse(&self.tmux(&["display-message", "-pt", "%0", IDENTITY])).unwrap()
        }
    }

    impl Drop for QuestionServer {
        fn drop(&mut self) {
            for session in ["=first", "=second"] {
                let _ = self
                    .command()
                    .args(["kill-session", "-t", session])
                    .output();
            }
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn of_pane_rejects_a_pane_moved_to_another_session() {
        let server = QuestionServer::new("moved");
        let sentence = || Some("Do you want to make this edit to a.rs?".to_owned());
        assert_eq!(of_pane(&server.mux, "$0", "%0"), sentence());
        server.tmux(&["new-session", "-d", "-s", "second", "/bin/cat"]);
        server.tmux(&["link-window", "-d", "-s", "=first:0", "-t", "=second:1"]);
        assert_eq!(of_pane(&server.mux, "$0", "%0"), sentence());
        assert_eq!(of_pane(&server.mux, "$1", "%0"), sentence());
        server.tmux(&["unlink-window", "-t", "=second:1"]);
        server.tmux(&["new-window", "-d", "-t", "=first:1", "/bin/cat"]);
        server.tmux(&["move-window", "-d", "-s", "=first:0", "-t", "=second:1"]);
        assert_eq!(of_pane(&server.mux, "$1", "%0"), sentence());
        assert_eq!(of_pane(&server.mux, "$0", "%0"), None);
    }

    #[test]
    fn a_digit_answers_the_question_with_that_hash_and_no_other() {
        let choice = |n| detect::question::Choice {
            n,
            label: "Yes".into(),
            marked: false,
        };
        let asked = Question {
            hash: "ab".into(),
            kind: Kind::Permission,
            title: String::new(),
            detail: String::new(),
            command: String::new(),
            choices: vec![
                choice(Some(1)),
                choice(Some(2)),
                choice(Some(3)),
                choice(Some(3)),
                choice(None),
            ],
            since_ms: None,
            truncated: false,
            altered: false,
            source: "screen",
        };
        let says = |question: &Question, hash, n| verdict(Some(question), hash, n);
        assert_eq!(says(&asked, "ab", 1), Verdict::Go);
        assert_eq!(says(&asked, "ab", 2), Verdict::Go);
        assert_eq!(says(&asked, "abc", 1), Verdict::Changed);
        assert_eq!(verdict(None, "ab", 1), Verdict::Changed);
        for n in [0, 3, 4, 10] {
            assert_eq!(says(&asked, "ab", n), Verdict::Refused, "{n}");
        }
        for other in [
            Question {
                truncated: true,
                ..asked.clone()
            },
            Question {
                altered: true,
                ..asked.clone()
            },
            Question {
                kind: Kind::Start,
                ..asked.clone()
            },
            Question {
                kind: Kind::Unknown,
                ..asked.clone()
            },
        ] {
            assert_eq!(says(&other, "ab", 1), Verdict::Refused, "{other:?}");
        }
    }

    #[test]
    fn one_sentence_says_what_is_asked() {
        let of = |name: &str| {
            let path = format!("{}/tests/questions/{name}.json", env!("CARGO_MANIFEST_DIR"));
            let words = std::fs::read_to_string(path).unwrap();
            heard(format!("{{\"question\":{words}}}").as_bytes())
        };
        for (name, want) in [
            ("claude-command", Some("npm run clean -- --all")),
            ("codex-command-high", Some("touch out/part-1.txt …")),
            (
                "claude-edit",
                Some("Do you want to make this edit to a.rs?"),
            ),
            (
                "claude-fetch",
                Some("Do you want to allow Claude to fetch this content?"),
            ),
            ("claude-tool", Some("Tool use · lab — Measure Tool: (MCP)")),
            ("claude-choice", Some("Which store should the cache use?")),
            ("codex-choice", Some("Which store should the cache use?")),
            ("claude-plan", Some("Ready to code?")),
            (
                "claude-start-folder",
                Some("Trust this folder? · /home/someone/projects/2026/garden/w"),
            ),
            ("claude-none", None),
        ] {
            assert_eq!(of(name).as_deref(), want, "{name}");
        }
        // Without words nothing is made up, and a sign that moves the cursor is no part of a sentence.
        let bare = r#"{"question":{"kind":"unknown","title":"","detail":"","command":""}}"#;
        assert_eq!(heard(bare.as_bytes()), None);
        let odd =
            r#"{"question":{"kind":"choice","title":"a\u001b[2Jb?","detail":"","command":""}}"#;
        assert!(!heard(odd.as_bytes()).unwrap().contains('\u{1b}'));
        assert_eq!(heard(b"kovan: unknown command"), None);
    }

    #[test]
    fn a_time_needs_one_open_question_that_fits() {
        let record = |asked: &str| {
            Record::parse(&format!(
                "2/9/claude/executing/0/0/0/600.70/1/0/0/{asked}/-"
            ))
            .unwrap()
        };
        for (asked, kind, at) in [
            ("a.m.1.7", Kind::Permission, Some(7)),
            ("a.m.1.7", Kind::Choice, Some(7)),
            ("i.m.n.7", Kind::Choice, Some(7)),
            ("i.m.n.7", Kind::Permission, None),
            ("a.m.1.7", Kind::Start, None),
            ("a.m.1.7", Kind::Unknown, None),
            ("a.m.1.7+a.ab.1.8", Kind::Permission, None),
            ("-", Kind::Permission, None),
        ] {
            assert_eq!(since(&record(asked), kind), at, "{asked} {kind:?}");
        }
    }

    #[test]
    fn a_number_that_is_not_whole_is_none() {
        assert_eq!(behind_keys("12.\n"), 12);
        for cut in [
            "", "\n", ".\n", "12\n", "1", "x.\n", "12.3\n", "-1.\n", "1:2.\n",
        ] {
            assert_eq!(behind_keys(cut), UNKNOWN, "{cut:?}");
        }
    }

    #[test]
    fn a_hidden_screen_is_an_error() {
        assert!(seen(Reading::Hidden).is_err());
        assert!(seen(Reading::Nothing).unwrap().is_none());
    }

    #[test]
    fn question_size_precedes_decoding_a_cut_letter() {
        let mut text = "a".repeat(1 << 20);
        assert!(classify_input("claude", text.as_bytes()).is_ok());
        text.push('ş');
        assert_eq!(
            classify_input("claude", text.as_bytes())
                .unwrap_err()
                .to_string(),
            "screen exceeds 1 MiB"
        );
        assert_eq!(
            classify_input("claude", &[0xff][..]).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn behind_a_digit_the_next_one_waits_for_the_program() {
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let look = |output: &str, answered: String| Look {
            captured_ms: 0,
            process: (1, 1),
            question: None,
            output: output.into(),
            answered,
        };
        let after = |hash: &str, output: &str, answered: String| {
            look(output, answered).after_a_digit(hash, None, 10_000)
        };
        // Nobody has given one yet. An older tmux has no first number.
        let first = Some(format!("{a}.7.100.40.10000"));
        assert_eq!(after(&a, "7:100:40", String::new()), first);
        for output in ["", ":100:40", "7:100", "7:100:40:1", "7:x:40", "-7:100:40"] {
            assert_eq!(after(&a, output, String::new()), None, "{output}");
        }
        // Somebody has typed something, and the program has written nothing since; or it has.
        let typed = |typed| look("7:100:40", String::new()).after_a_digit(&a, typed, 10_000);
        assert_eq!(typed(Some(7)), None);
        assert_eq!(typed(Some(6)), first);
        // The question, the pane now, and what lies there: does it get a digit?
        for (hash, output, answered, goes) in [
            // The program has written nothing: nobody gets one, however long that is.
            (&a, "7:100:40", format!("{a}.7.100.40.0"), false),
            (&b, "7:100:40", format!("{a}.7.100.40.0"), false),
            (&b, "7:90:40", format!("{a}.7.100.40.0"), false),
            // It has, and another question stands there.
            (&b, "8:100:40", format!("{a}.7.100.40.9999"), true),
            // The same one, or perhaps the same one: the pane has another size.
            (&a, "8:100:40", format!("{a}.7.100.40.7001"), false),
            (&a, "8:100:40", format!("{a}.7.100.40.7000"), true),
            (&b, "8:90:40", format!("{a}.7.100.40.7001"), false),
            (&b, "8:100:41", format!("{a}.7.100.40.7001"), false),
            (&b, "8:90:40", format!("{a}.7.100.40.7000"), true),
            // A time that is still to come.
            (&a, "8:100:40", format!("{a}.7.100.40.10001"), false),
            // No word of ours.
            (&b, "8:100:40", "x".into(), false),
            (&b, "8:100:40", a.clone(), false),
            (&b, "8:100:40", format!("{a}.7.100.40"), false),
            (&b, "8:100:40", format!("{a}.7.100.40.0.0"), false),
            (&b, "8:100:40", format!("{a}.7.100.40."), false),
            (
                &b,
                "8:100:40",
                format!("{}.7.100.40.0", "g".repeat(64)),
                false,
            ),
            (
                &b,
                "8:100:40",
                format!("{}.7.100.40.0", "a".repeat(63)),
                false,
            ),
            (
                &b,
                "8:100:40",
                format!("{a}.7.100.40.99999999999999999999"),
                false,
            ),
        ] {
            let word = after(hash, output, answered.clone());
            assert_eq!(word.is_some(), goes, "{output} {answered}");
        }
    }
}
