//! `kovan snapshot … --follow`: one program for each server that stays and answers, in the place of one for each reading.
//!
//! It never speaks first. The other side writes `now N` or `wait N` and gets one document with that number in it, so the age
//! of a reading still counts from its request: an answer that lay in a pipe while a computer slept is an old one by itself.
use super::{host_id, look, read, Snapshot};
use crate::detect::{classify_with_progress, osc_progress};
use crate::mux::{cache::forget, machines::Operator, screens::Wanted, Mux};
use std::{
    env,
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::fs::MetadataExt,
    process::{Child, Command, Stdio},
    sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::{Duration, Instant},
};

/// A `wait` is answered when a state has changed, and read after this time at the latest. Whoever asks adds it to the time that a reading may take: the window
/// of KOVAN gives a `wait` this second and two more.
const HOLD: Duration = Duration::from_secs(1);
/// While agents print, a `wait` asks tmux so often whether anything has moved.
const LOOK: Duration = Duration::from_millis(100);
/// And so often while nothing prints, for what a pane does not print: a name, a window that comes, a report.
const CLOCK: Duration = Duration::from_millis(500);
/// The exit code for another server in the place of the first. Every failure has 1.
const OTHER_SERVER: i32 = 3;
/// Whoever has not asked for so long has forgotten us.
const ALONE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Request {
    number: u64,
    /// `now`: the proof behind a terminal hangs on it, so it is read at once and whole.
    now: bool,
}

impl Request {
    // EOF cancels a wait. A complete now request is already due.
    fn pending(&self, heard: &Receiver<Heard>, left: Duration, closed: &mut bool) -> Option<Heard> {
        match heard.recv_timeout(if self.now { Duration::ZERO } else { left }) {
            Ok(Heard::Gone) | Err(RecvTimeoutError::Disconnected) => {
                *closed = self.now;
                (!self.now).then_some(Heard::Gone)
            }
            Err(RecvTimeoutError::Timeout) => None,
            Ok(event) => Some(event),
        }
    }

    fn parse(line: &str) -> Option<Self> {
        let (word, number) = line.split_once(' ')?;
        let now = match word {
            "now" => true,
            "wait" => false,
            _ => return None,
        };
        // One spelling for each number: no sign, no zero in front.
        let plain = number.bytes().all(|b| b.is_ascii_digit()) && !number.starts_with('0');
        let number = number.parse().ok().filter(|_| plain)?;
        Some(Self { number, now })
    }
}

enum Heard {
    Asked(io::Result<Request>),
    /// Nobody asks any more.
    Gone,
    /// tmux waits for the next output of any pane, and from here on none is missed.
    Set,
    /// Something was printed, or nobody waits any more.
    Rang,
}

/// A tmux client that ends at the next output of any pane. It changes nothing in the server, takes no time while it waits, and goes with us.
struct Bell {
    client: Option<Child>,
    set: bool,
    /// A tmux before 3.8 knows no such wait. Then it is the clock alone, and this is when it is tried again.
    not_before: Instant,
}

impl Bell {
    const WORD: &'static str = "set";

    fn set(&mut self, mux: &Mux, to: &SyncSender<Heard>) {
        if self.client.is_some() || Instant::now() < self.not_before {
            return;
        }
        // Both in one turn of the server: what is printed behind the word ends the wait.
        let args = [
            "-N",
            "display-message",
            "-p",
            Self::WORD,
            ";",
            "wait-for",
            "-E",
            "pane-activity",
        ];
        let mut client = mux.client(&args);
        goes_with_us(&mut client);
        client
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let Ok(mut client) = client.spawn() else {
            self.not_before = Instant::now() + ALONE;
            return;
        };
        if let Some(says) = client.stdout.take() {
            let to = to.clone();
            thread::spawn(move || {
                for line in BufReader::new(says).lines().map_while(Result::ok) {
                    if line == Self::WORD && to.send(Heard::Set).is_err() {
                        return;
                    }
                }
                let _ = to.send(Heard::Rang);
            });
        }
        self.client = Some(client);
    }

    fn rang(&mut self) {
        if !self.set {
            self.not_before = Instant::now() + ALONE;
        }
        self.end();
    }

    fn end(&mut self) {
        self.set = false;
        if let Some(mut client) = self.client.take() {
            let _ = client.kill();
            let _ = client.wait();
        }
    }
}

impl Drop for Bell {
    fn drop(&mut self) {
        self.end();
    }
}

/// Whoever ends this program by a signal has not asked for a client that waits on alone. Elsewhere than on Linux it ends with the next
/// output of any pane.
pub(in crate::mux) fn goes_with_us(client: &mut Command) {
    #[cfg(target_os = "linux")]
    {
        use rustix::process::{getppid, set_parent_process_death_signal, Signal};
        use std::os::unix::process::CommandExt;
        let us = rustix::process::getpid();
        // SAFETY: between fork and exec these are two system calls, and nothing is allocated.
        unsafe {
            client.pre_exec(move || {
                set_parent_process_death_signal(Some(Signal::TERM))?;
                // We may have gone before that was said.
                if getppid() == Some(us) {
                    Ok(())
                } else {
                    Err(io::ErrorKind::NotFound.into())
                }
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = client;
}

/// Lines from `from` until its end. What is no request ends the program, and so does a number that does not grow.
fn listen(from: impl Read, to: &SyncSender<Heard>) {
    let (mut line, mut last) = (Vec::new(), 0);
    for byte in BufReader::with_capacity(64, from).bytes() {
        let read = match byte {
            Ok(b'\n') => {
                let request = std::str::from_utf8(&line).ok().and_then(Request::parse);
                line.clear();
                request.filter(|request| request.number > last)
            }
            Ok(byte) if line.len() < 32 => {
                line.push(byte);
                continue;
            }
            _ => None,
        };
        let good = read.map(|request| last = request.number).is_some();
        let said = read.ok_or_else(|| {
            io::Error::other("expected `now N` or `wait N`, each N greater than the last")
        });
        if to.send(Heard::Asked(said)).is_err() || !good {
            return;
        }
    }
}

/// This program on the disk. After an update it is another one, and an old reader must not live on behind it.
fn program() -> Option<(u64, u64, i64, i64)> {
    let file = crate::companion::program()
        .and_then(|path| path.metadata())
        .ok()?;
    Some((file.dev(), file.ino(), file.mtime(), file.mtime_nsec()))
}

fn alone() -> Duration {
    // Only a debug build knows a word for the tests.
    if cfg!(debug_assertions) {
        let word = env::var(concat!("KOVAN_TEST", "_ALONE_MS"));
        if let Some(ms) = word.ok().and_then(|ms| ms.parse().ok()) {
            return Duration::from_millis(ms);
        }
    }
    ALONE
}

/// After work of this length so long a rest, that it stays at one part in `share`: many panes that print all the time, or a tmux that
/// has to be asked by a program, make the looks rarer and not the computer slower.
fn rest(work: Duration, share: u32) -> Duration {
    LOOK.max(work * (share - 1)).min(HOLD)
}

/// The panes whose screen can say whether a state has moved between two looks. None: only a whole reading can, for a pane has come or
/// gone, or something else of it has changed than what an agent prints.
fn printed<'a>(before: &str, now: &'a str, last: &'a Snapshot) -> Option<Vec<Printed<'a>>> {
    let mut found = Vec::new();
    if before.lines().count() != now.lines().count() {
        return None;
    }
    for (old, new) in before.lines().zip(now.lines()) {
        if old == new {
            continue;
        }
        let split = |line: &'a str| line.splitn(5, '\t').collect::<Vec<_>>();
        let &[place, _, progress, title, rest] = split(new).as_slice() else {
            return None;
        };
        let was: Vec<_> = old.splitn(5, '\t').collect();
        if was.len() != 5 || was[0] != place || was[4] != rest {
            return None;
        }
        let number = place.rsplit('%').next()?.parse::<u32>().ok()?;
        // Not in the answer, so not granted, and nothing of it is read. Or without an agent: what a shell prints is no state.
        let Some(row) = last.panes.iter().find(|row| row.pin.pane == number) else {
            continue;
        };
        if let Some(agent) = row.agent.as_deref() {
            found.push(Printed {
                place,
                agent,
                title,
                progress,
                state: &row.pane_state,
            });
        }
    }
    Some(found)
}

struct Printed<'a> {
    place: &'a str,
    agent: &'a str,
    title: &'a str,
    progress: &'a str,
    /// What its screen said in the last answer.
    state: &'a str,
}

/// Whether one of these screens says another state than before. A screen that cannot be read counts as moved.
fn moved(mux: &Mux, panes: &[Printed]) -> bool {
    let wanted = |one: &Printed| Wanted {
        target: one.place.to_owned(),
        styled: one.agent == "claude",
    };
    let wanted: Vec<_> = panes.iter().map(wanted).collect();
    if wanted.is_empty() {
        return false;
    }
    let Some(screens) = mux.screens_at_once(&wanted, HOLD) else {
        return true;
    };
    panes.iter().zip(screens).any(|(one, screen)| {
        let says = |screen: String| {
            let progress = osc_progress(one.progress);
            classify_with_progress(one.agent, &screen, one.title, &progress).0
        };
        screen.is_none_or(|screen| says(screen) != one.state)
    })
}

/// What a person sees of it: without the times, which move with every letter that an agent prints.
fn shown(document: &Snapshot) -> Vec<String> {
    let row = |row: &super::Row| {
        let who = (&row.pin, row.process, &row.names, &row.agent, row.kind);
        let jobs = row.jobs.as_ref().map(|jobs| jobs.job_count);
        let what = (&row.state, row.work_mode, &row.pane_state, jobs);
        let why = (row.state_source, &row.state_reason, row.draft);
        format!("{:?}", (who, what, why, row.active, row.synchronized))
    };
    document.panes.iter().map(row).collect()
}

pub(super) fn run(mux: &Mux, [names, clients, views, operator]: [bool; 4]) -> io::Result<()> {
    let (own, host, alone) = (program(), host_id(), alone());
    let (to, heard) = sync_channel(8);
    let asks = to.clone();
    thread::spawn(move || {
        listen(io::stdin().lock(), &asks);
        let _ = asks.send(Heard::Gone);
    });
    let mut server = None;
    let (mut seen, mut said) = (String::new(), Vec::new());
    let mut last: Option<Snapshot> = None;
    // Whether the names are cleaned in a look, since one of them has broken its lines.
    let mut clean = false;
    let mut bell = Bell {
        client: None,
        set: false,
        not_before: Instant::now(),
    };
    // No look before the first of them, and one at the second in any case.
    let (mut rested, mut next) = (Instant::now(), Instant::now());
    loop {
        let forgotten = Instant::now() + alone;
        let mut request = loop {
            match heard.recv_timeout(forgotten.saturating_duration_since(Instant::now())) {
                Ok(Heard::Asked(request)) => break request?,
                Ok(Heard::Gone) | Err(_) => return Ok(()),
                Ok(Heard::Set) => bell.set = true,
                Ok(Heard::Rang) => bell.rang(),
            }
            next = rested;
        };
        let until = Instant::now() + HOLD;
        let mut closed = false;
        // One answer, for the newest request. The one before it has been given up by whoever asked.
        let mut document = loop {
            let left = until.min(next).saturating_duration_since(Instant::now());
            match request.pending(&heard, left, &mut closed) {
                Some(Heard::Asked(newer)) => {
                    request = newer?;
                    continue;
                }
                // What was printed before it was set has rung nothing, so it is looked at as well.
                Some(Heard::Set) => {
                    bell.set = true;
                    next = rested;
                    continue;
                }
                Some(Heard::Rang) => {
                    bell.rang();
                    next = rested;
                    continue;
                }
                Some(Heard::Gone) => return Ok(()),
                None => {}
            }
            if own.is_none() || program() != own {
                return Ok(());
            }
            let begun = Instant::now();
            // What moves without a sign in tmux, a report that ages out for one, is seen when the time is up.
            let due = request.now || begun >= until;
            // Before the reading: what changes behind it is seen by the next look. While the bell is set nothing has printed since the
            // last one, and what else has changed is in the reading that comes now.
            let looked = if due && bell.set {
                Some(seen.clone())
            } else {
                look(mux, clean)
                    .or_else(|_| {
                        clean = !clean;
                        look(mux, clean)
                    })
                    .ok()
            };
            // A look that cannot be read is no end: it only saves the whole reading, and that one comes when the second is over.
            if looked.is_none() && !due {
                next = until;
                continue;
            }
            let quiet = looked.as_ref() == Some(&seen);
            let looked = looked.unwrap_or_default();
            if quiet {
                bell.set(mux, &to);
            }
            if !due && quiet {
                rested = Instant::now() + rest(begun.elapsed(), 100);
                next = Instant::now() + CLOCK;
                continue;
            }
            // An agent at work prints all the time, and its state is the same. Its screen alone says so, without the other panes.
            let same = last
                .as_ref()
                .filter(|_| !due)
                .and_then(|last| printed(&seen, &looked, last))
                .is_some_and(|panes| !moved(mux, &panes));
            if same {
                seen = looked;
                rested = Instant::now() + rest(begun.elapsed(), 10);
                next = rested;
                continue;
            }
            if request.now {
                // Nothing of an earlier reading, not even a classification that is still young.
                forget();
            }
            // Read anew each time: a grant that is taken back ends with the next answer.
            let grant = operator.then(Operator::load_labels).transpose()?;
            let document = read(mux, host.clone(), names, clients, views, grant.as_ref())?;
            if let Some(row) = document.panes.first() {
                let this = (row.pin.server, row.pin.started);
                if *server.get_or_insert(this) != this {
                    // No fault of anybody: whoever asks begins the next reader at once.
                    eprintln!("kovan: this is another server than before");
                    bell.end();
                    std::process::exit(OTHER_SERVER);
                }
            }
            seen = looked;
            // A whole reading comes when a state has moved or a second is over, so it needs no long rest: that would be time without a look.
            rested = Instant::now() + rest(begun.elapsed(), 3);
            next = if quiet {
                Instant::now() + CLOCK
            } else {
                rested
            };
            let shows = shown(&document);
            // An agent that only prints on wakes nobody.
            if due || shows != said {
                said = shows;
                break document;
            }
            last = Some(document);
        };
        document.request = Some(request.number);
        // Whole before its first byte, as without `--follow`.
        let mut text = serde_json::to_vec(&document)?;
        last = Some(document);
        text.push(b'\n');
        let mut out = io::stdout().lock();
        out.write_all(&text)?;
        out.flush()?;
        if closed {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(text: &str) -> Vec<Option<(bool, u64)>> {
        let (to, from) = sync_channel(64);
        listen(text.as_bytes(), &to);
        drop(to);
        from.iter()
            .map(|heard| match heard {
                Heard::Asked(said) => said.ok().map(|r| (r.now, r.number)),
                _ => unreachable!(),
            })
            .collect()
    }

    #[test]
    fn eof_after_a_complete_request_still_answers_it() {
        for input in ["now 1\n", "wait 1\n"] {
            let (to, from) = sync_channel(2);
            listen(input.as_bytes(), &to);
            to.send(Heard::Gone).unwrap();
            let Heard::Asked(Ok(request)) = from.recv().unwrap() else {
                panic!()
            };
            let mut closed = false;
            let event = request.pending(&from, HOLD, &mut closed);
            assert_eq!(matches!(event, Some(Heard::Gone)), !request.now);
            assert_eq!(closed, request.now);
            assert_eq!(request.number, 1);
        }
    }

    #[test]
    fn a_request_is_a_word_and_a_number_that_grows() {
        assert_eq!(
            heard("wait 1\nnow 2\nwait 10\n"),
            [Some((false, 1)), Some((true, 2)), Some((false, 10))]
        );
        // The first wrong one is the last that is heard.
        for wrong in [
            "now",
            "now ",
            "now 0",
            "now 01",
            "now +3",
            "now 3 ",
            " now 3",
            "now  3",
            "Now 3",
            "later 3",
            "",
            "now 1",
            "now 18446744073709551616",
            "now \u{663}",
            "now 1111111111111111111111111111111111111",
        ] {
            assert_eq!(
                heard(&format!("wait 1\n{wrong}\nnow 5\n")),
                [Some((false, 1)), None],
                "{wrong:?}"
            );
        }
        // What has no end is no line.
        assert_eq!(heard("wait 1\nnow 2"), [Some((false, 1))]);
    }
}
