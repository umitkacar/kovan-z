//! `kovan say PIN`: one text into one agent, or not one byte.
//!
//! It types into an agent without a hand at its terminal. So each step names what stops it, and doubt stops it too.
//!
//! The agent rests in two looks. Then the caller hears `ready` and has to say `go` at once: nothing goes in that he has given up meanwhile. The text
//! is one paste, and the Enter goes only when just this text stands in the box. tmux takes each of the two only while the pane has written nothing
//! since the look that it was judged by. `not_sent` means that not one byte was typed. Behind the first byte there is no second try, and what cannot
//! be proven is `unknown`. `--look` stops before `ready` and types nothing at all.
use super::{
    home, hook,
    inbox::clean,
    lifecycle,
    machines::{tell, Operator, Pin},
    whole, Known, Mux,
};
use crate::detect::{
    self,
    field::{self, Field},
    launcher::{self, Front},
    question::Reading,
};
use serde::Serialize;
use std::{
    fs,
    io::{self, BufRead, Read, Write},
    sync::mpsc,
    thread,
    time::Duration,
};
use unicode_width::UnicodeWidthStr;

const IDENTITY: &str =
    "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}";

/// The program in the pane as tmux names it. The label that a person or KOVAN has given the pane is another word: under `claude` there can be `node`.
const COMMAND: &str = "#{s/[^A-Za-z0-9._-]/x/:pane_current_command}";

/// Right behind an Enter Codex looks for up to 1.3 s as if it rested. So an agent has to rest in two looks that lie this far apart.
const APART: Duration = Duration::from_millis(1_500);

/// So old a `go` may be, and the time that the caller has measured for the way there and back comes on top of it. All times here are those of
/// `since_boot`, in milliseconds. That clock goes on while the computer sleeps: a text must not go in when it wakes an hour later.
const GO: u64 = 1_000;
const JOURNEY: u64 = 2_000;
/// So long behind `go` the text may still go in: an agent that has drawn something gets another pair of looks.
const PASTE: u64 = 4_000;

/// So long the box may take to show the text, and to be empty again behind the Enter.
const SHOWN: u64 = 3_000;
/// So long the text has to stand there and the agent to draw nothing before the Enter. A question that the paste itself has opened is seen by then.
const STILL: u64 = 120;
/// So long the Enter is offered again while the agent draws.
const OFFERED: u64 = 1_000;
const SOON: Duration = Duration::from_millis(40);

/// Who sends into this pane now: `TOKEN.TIME`. It lies on the pane, so that two windows on two computers see each other.
const SAYING: &str = "@kovan-saying";
/// Whoever ends without a word leaves it behind. No sending takes this long.
const HOLD: u64 = 30_000;

/// Up to here both agents show a text as it is. A longer one gets a word in its place, and nobody could tell what stands there. Counted as
/// Claude Code counts, for which an emoji is two: that is never more than there is room for.
const LONGEST: usize = 800;

/// Why this text is not sent to anybody, as a word and for a person.
fn why_not(text: &str) -> Option<(Why, &'static str)> {
    let words = text.trim();
    // A blank behind it closes the list that such a word opens.
    let last = text.rsplit(char::is_whitespace).next().unwrap_or_default();
    // Behind a letter or a digit it opens nothing: `a@b`, `US$5`.
    let mut before = ' ';
    let opens = last.chars().any(|c| {
        let sign = matches!(c, '@' | '$') && !before.is_alphanumeric();
        before = c;
        sign
    });
    if words.is_empty() || words.width() == 0 {
        Some((
            Why::Nothing,
            "there is nothing to say: the text has no letter that can be seen",
        ))
    } else if text.contains(['\n', '\r']) {
        // When the agent ends in the middle of a paste, a shell stands there and runs each line that is whole.
        Some((Why::Lines, "one line only"))
    } else if clean(text) != text {
        Some((
            Why::Signs,
            "a text has no control characters and none that changes the direction of the line",
        ))
    } else if text.encode_utf16().count() > LONGEST {
        Some((Why::Long, "a text has at most 800 letters"))
    } else if words.starts_with(['/', '!', '#', '&', '?']) {
        Some((
            Why::Command,
            "a text cannot begin with /, !, #, & or ?: for some agents that is a command",
        ))
    } else if opens {
        // It opens a list, and Enter chooses from that.
        Some((
            Why::List,
            "a text cannot end in a word that begins with @ or $; add a blank behind it",
        ))
    } else if text.ends_with('\\') {
        Some((
            Why::Backslash,
            "a text cannot end in a backslash: the Enter behind it makes a new line for some agents; add a blank",
        ))
    } else {
        None
    }
}

/// Why nothing was typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Why {
    /// Another agent stands there now, or none.
    Gone,
    /// The grant of this computer does not let anybody type there.
    NotAllowed,
    /// Another text is on its way into this pane.
    OtherSend,
    /// Nobody said `go` in time.
    Late,
    /// Its terminal takes no keys now, or it shares them with others.
    Closed,
    /// Somebody looks back in it.
    Scrolled,
    Asks,
    /// It is at work, or nobody can tell that it rests.
    Works,
    /// A program that wants no paste marks takes each line end for an Enter. Or the box is not for words now.
    Mode,
    NoBox,
    /// Something stands in its box.
    Text,
    /// The box would show a part of the text only.
    NoRoom,
    // The text itself, whoever it is for.
    Nothing,
    Lines,
    Signs,
    Long,
    Command,
    List,
    Backslash,
}

/// An agent in one look.
struct Seen {
    input_off: bool,
    synchronized: bool,
    in_mode: bool,
    asks: bool,
    rests: bool,
    /// At rest but for a line in its box that nobody has sent.
    drafts: bool,
    /// It is in the middle of drawing, and the screen shows a half picture.
    half: bool,
    marks: bool,
    field: Field,
    /// Whether the cursor stands at the beginning of the box: a second witness that nothing is written there.
    at_beginning: bool,
    size: (usize, usize),
}

impl Seen {
    /// The first reason against it, in the order in which a person can do something about it.
    fn against(&self, text: &str) -> Option<Why> {
        if self.input_off || self.synchronized {
            return Some(Why::Closed);
        }
        if self.in_mode {
            return Some(Why::Scrolled);
        }
        if self.asks {
            return Some(Why::Asks);
        }
        match self.field {
            Field::Text(_) => return Some(Why::Text),
            Field::Mode => return Some(Why::Mode),
            Field::Empty | Field::Unknown => (),
        }
        if !self.rests || self.half {
            return Some(Why::Works);
        }
        if !self.marks {
            return Some(Why::Mode);
        }
        if self.field == Field::Unknown || !self.at_beginning {
            return Some(Why::NoBox);
        }
        (!room(text, self.size)).then_some(Why::NoRoom)
    }
}

/// Whether the box shows this text whole. It grows with the text, but not over the whole pane, and then it shows the last rows only.
fn room(text: &str, (width, height): (usize, usize)) -> bool {
    // The sign and a blank stand before each row, and a long word can leave a part of a row empty.
    let row = width.saturating_sub(4);
    let word = text.split_whitespace().map(UnicodeWidthStr::width).max();
    let sure = row.saturating_sub(word.unwrap_or(0).min(row / 2)).max(1);
    row >= 20 && text.width().div_ceil(sure) <= height / 3
}

/// The process of an agent, as `kovan snapshot` names it: `PID.STARTED`.
fn process(word: &str) -> Option<(u32, u64)> {
    let (pid, started) = word.split_once('.')?;
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let both = digits(pid) && digits(started);
    both.then(|| Some((pid.parse().ok()?, started.parse().ok()?)))?
}

/// What tmux compares before it takes anything: the pane as it was at a look.
struct Proof {
    /// `pane_output_generation:pane_width:pane_height`, read before the screen.
    output: String,
    /// `COMMAND`, not the label.
    command: String,
}

/// One look at the agent in this pane. `Err(Why)`: nobody who was meant stands there.
fn look(
    mux: &Mux,
    pin: &Pin,
    agent: (u32, u64),
    operator: bool,
) -> io::Result<Result<(Seen, Proof), Why>> {
    let ask = |words: &[&str]| mux.query_with_timeout(words, Duration::from_secs(2));
    let dest = pin.dest();
    let sampled = lifecycle::now();
    let head = format!(
        "{IDENTITY} #{{pane_input_off}} #{{?synchronize-panes,1,0}} #{{?bracket_paste_flag,1,0}} #{{cursor_x}} #{{cursor_y}} #{{?synchronized_output_flag,1,0}} {COMMAND}\t{}",
        super::PANE_FORMAT
    );
    let Ok(first) = ask(&["-N", "display-message", "-p", "-t", &dest, &head]) else {
        return Ok(Err(Why::Gone));
    };
    let rows = super::parse_rows(&first, true)?;
    let [(prefix, entry)] = rows.as_slice() else {
        return Ok(Err(Why::Gone));
    };
    let words: Vec<_> = prefix.split(' ').collect();
    let [identity, input_off, synchronized, marks, column, row, half, command] = words[..] else {
        return Ok(Err(Why::Gone));
    };
    if identity != pin.encode() || entry.dead || launcher::subject(pin.pid) != Some(agent) {
        return Ok(Err(Why::Gone));
    }
    // Under a label there can be a door, ssh for example. Its process lives on when the agent behind it has ended, and nobody finds that one here.
    match launcher::front(pin.pid) {
        Some(Front::Agent(_) | Front::Other) => (),
        Some(Front::Door) => return Ok(Err(Why::Gone)),
        None => return Ok(Err(Why::Works)),
    }
    if operator {
        // A grant that is gone or that cannot be read allows nothing, and whoever waits behind `go` has to hear so.
        let allowed = Operator::load()
            .inspect_err(|why| eprintln!("kovan: {why}"))
            .is_ok_and(|grant| grant.permits(entry.socket_path, entry.session_name));
        if !allowed {
            return Ok(Err(Why::NotAllowed));
        }
    } else if home::desk::managed(entry.socket_path) {
        return Ok(Err(Why::NotAllowed));
    }
    let Some(name) = Known::of(entry, sampled).agent else {
        return Ok(Err(Why::Gone));
    };
    let screen = ask(&["-N", "capture-pane", "-e", "-p", "-t", &dest])
        .map_err(|_| io::Error::other("the screen of this pane could not be read"))?;
    let plain = field::bare(&screen);
    let progress = detect::osc_progress(entry.progress);
    let state =
        |screen: &str| detect::classify_with_progress(name, screen, entry.title, &progress).0;
    let claude = detect::canonical_agent(name) == Some("claude");
    let shown = if claude { &screen } else { &plain };
    let asks = !matches!(
        detect::question::read(name, shown, entry.title, &progress),
        Reading::Nothing
    );
    let number = |word: &str| word.parse::<usize>().ok();
    let mut size = entry.generation.split(':').skip(1).map(number);
    let (Some(Some(width)), Some(Some(height)), Some(column), Some(row)) =
        (size.next(), size.next(), number(column), number(row))
    else {
        return Ok(Err(Why::NoBox));
    };
    let proof = Proof {
        output: entry.generation.into(),
        command: command.into(),
    };
    let seen = Seen {
        input_off: input_off != "0",
        synchronized: synchronized != "0",
        in_mode: entry.in_mode,
        asks,
        // "done" is a turn that has ended and that nobody has looked at yet.
        rests: matches!(state(shown).as_str(), "idle" | "done"),
        drafts: detect::rests_with_draft(name, shown, entry.title, &progress),
        half: half != "0",
        marks: marks == "1",
        field: field::field(name, &screen),
        at_beginning: field::at_beginning(name, &screen, (column, row)),
        size: (width, height),
    };
    Ok(Ok((seen, proof)))
}

#[derive(Debug, PartialEq, Eq)]
enum Took {
    Yes,
    /// Something differed, and nothing was done.
    No,
    /// The time for it is over, and nothing was done.
    Past,
}

/// Lets tmux do this only while the pane is the one that was meant and stands as it stood, and not later than `by`. A sender can have been stopped
/// or have slept, and the pane can stand there an hour later as it stood.
fn guarded(
    mux: &Mux,
    pin: &Pin,
    proof: Option<&Proof>,
    held: &str,
    by: u64,
    action: &str,
) -> io::Result<Took> {
    let dest = pin.dest();
    let mut fields = format!(
        "{IDENTITY}.#{{pane_dead}}.#{{pane_in_mode}}.#{{pane_input_off}}.#{{?synchronize-panes,1,0}}.#{{?bracket_paste_flag,1,0}}"
    );
    let mut expected = format!("{}.0.0.0.0.1", pin.encode());
    fields.push_str(&format!(".#{{s/[^0-9a-f.]/x/:{SAYING}}}"));
    expected.push_str(&format!(".{held}"));
    if let Some(proof) = proof {
        fields.push_str(&format!(
            ".#{{pane_output_generation}}:#{{pane_width}}:#{{pane_height}}.{COMMAND}"
        ));
        expected.push_str(&format!(".{}.{}", proof.output, proof.command));
    }
    let request = format!(
        "if-shell -F -t '{dest}' '#{{==:{fields},{expected}}}' {{ {action} ; display-message -p ok }} {{ \
         if-shell -F -t '{dest}' '#{{&&:#{{!=:{fields},{expected}}},#{{?pid,1,}}}}' \
         {{ display-message -p refused }} {{ display-message -p cut }} }}\n"
    );
    // "cut": tmux has not worked the condition out to its end, and has done neither.
    for _ in 0..whole::TRIES {
        if hook::since_boot() > by {
            return Ok(Took::Past);
        }
        match tell(mux, &request)?.as_slice() {
            b"ok\n" => return Ok(Took::Yes),
            b"refused\n" => return Ok(Took::No),
            b"cut\n" => thread::sleep(whole::PAUSE),
            _ => return Err(io::Error::other("unexpected answer from tmux")),
        }
    }
    Ok(Took::No)
}

/// The keys of a text, byte by byte, so that tmux reads none of them as the name of a key.
fn keys(pin: &Pin, bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut keys = format!("send-keys -t '{}' -H", pin.dest());
    for byte in bytes {
        write!(keys, " {byte:02x}").unwrap();
    }
    keys
}

/// Sixteen signs that nobody can guess.
fn chance() -> io::Result<String> {
    let mut random = [0; 8];
    fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    Ok(random.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// This pane is ours for one text. It is given back at the end, whatever that is.
struct Hold<'a> {
    mux: &'a Mux,
    pin: &'a Pin,
    word: String,
}

impl<'a> Hold<'a> {
    fn take(mux: &'a Mux, pin: &'a Pin) -> io::Result<Option<Self>> {
        let dest = pin.dest();
        let asked = ["-N", "show-options", "-pqv", "-t", &dest, SAYING];
        let Ok(before) = mux.query(&asked) else {
            return Ok(None);
        };
        let now = hook::since_boot();
        if !free(before.trim_end(), now) {
            return Ok(None);
        }
        let word = format!("{}.{now}", chance()?);
        let action = format!("set-option -p -t '{dest}' {SAYING} {word}");
        let taken = guarded(mux, pin, None, before.trim_end(), now + GO, &action)?;
        Ok((taken == Took::Yes).then_some(Self { mux, pin, word }))
    }
}

impl Drop for Hold<'_> {
    fn drop(&mut self) {
        // Only our own word: one that ran over its time gives the pane of the next one back to nobody.
        let dest = self.pin.dest();
        let request = format!(
            "if-shell -F -t '{dest}' '#{{==:#{{{SAYING}}},{}}}' {{ set-option -pu -t '{dest}' {SAYING} }}\n",
            self.word
        );
        let _ = tell(self.mux, &request);
    }
}

/// Whether nobody sends into the pane that has this value. One of another shape is not ours, and the door stays shut.
fn free(held: &str, now: u64) -> bool {
    let time = |held: &str| {
        let (token, at) = held.split_once('.')?;
        let hex = token.len() == 16
            && token
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let digits = !at.is_empty() && at.bytes().all(|b| b.is_ascii_digit());
        (hex && digits).then(|| at.parse::<u64>().ok())?
    };
    held.is_empty() || time(held).is_some_and(|at| now.saturating_sub(at) > HOLD || at > now)
}

/// What became of a text.
enum End {
    Sent,
    Not(Why),
    /// Something was typed, and this much of it: `text` or `all`.
    Unknown(&'static str),
}

/// `go WORD MS`: the word that came with this `ready`, so that nobody has said it before, and the time that the caller has measured for the way
/// there and back.
fn journey(line: &str, word: &str) -> Option<u64> {
    let ms = line
        .trim_end()
        .strip_prefix("go ")?
        .strip_prefix(word)?
        .strip_prefix(' ')?;
    let digits = !ms.is_empty() && ms.bytes().all(|b| b.is_ascii_digit());
    digits
        .then(|| ms.parse::<u64>().ok())?
        .map(|ms| ms.min(JOURNEY))
}

/// Says `ready` and waits for `go`. The clock is ours alone. None: nobody has said it in time.
fn waited_for_go() -> io::Result<Option<u64>> {
    let begun = hook::since_boot();
    let word = chance()?;
    let mut out = io::stdout();
    writeln!(out, r#"{{"said":"ready","go":"{word}"}}"#)?;
    out.flush()?;
    let (say, heard) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let read = io::stdin().lock().take(64).read_line(&mut line);
        let _ = say.send(read.map(|_| line));
    });
    let Ok(Ok(line)) = heard.recv_timeout(Duration::from_millis(GO + JOURNEY)) else {
        return Ok(None);
    };
    let now = hook::since_boot();
    Ok(journey(&line, &word)
        .filter(|journey| now.saturating_sub(begun) <= GO + journey)
        .map(|_| now))
}

/// The agent rests in two looks that lie apart, and has drawn nothing between them. Behind an Enter of somebody else a single look can show rest.
fn rested(
    text: &str,
    first: Proof,
    pairs: usize,
    look: &impl Fn() -> io::Result<Result<(Seen, Proof), Why>>,
) -> io::Result<Result<Proof, Why>> {
    let mut before = first;
    for _ in 0..pairs {
        thread::sleep(APART);
        match good(text, look)? {
            Ok(proof) if proof.output == before.output => return Ok(Ok(proof)),
            Ok(proof) => before = proof,
            Err(why) => return Ok(Err(why)),
        }
    }
    Ok(Err(Why::Works))
}

fn good(
    text: &str,
    look: &impl Fn() -> io::Result<Result<(Seen, Proof), Why>>,
) -> io::Result<Result<Proof, Why>> {
    Ok(look()?.and_then(|(seen, proof)| seen.against(text).map_or(Ok(proof), Err)))
}

/// Behind two good looks and a `go` at this time. Until the paste nothing is typed, and behind it nothing is tried twice.
fn send(
    hold: &Hold<'_>,
    text: &str,
    go: u64,
    before: &Proof,
    look: &impl Fn() -> io::Result<Result<(Seen, Proof), Why>>,
) -> io::Result<End> {
    let (mux, pin, held) = (hold.mux, hold.pin, hold.word.as_str());
    let mut proof = match good(text, look)? {
        Ok(proof) => proof,
        Err(why) => return Ok(End::Not(why)),
    };
    if proof.output != before.output {
        proof = match rested(text, proof, 2, look)? {
            Ok(proof) => proof,
            Err(why) => return Ok(End::Not(why)),
        };
    }
    let paste = [b"\x1b[200~", text.as_bytes(), b"\x1b[201~"].concat();
    match guarded(mux, pin, Some(&proof), held, go + PASTE, &keys(pin, &paste)) {
        Ok(Took::Yes) => (),
        Ok(Took::Past) => return Ok(End::Not(Why::Late)),
        // Nothing was typed, whatever the look behind it says or does not say.
        Ok(Took::No) => {
            let why = good(text, look).ok().and_then(Result::err);
            return Ok(End::Not(why.unwrap_or(Why::Works)));
        }
        // It may have gone in, and nobody can tell.
        Err(_) => return Ok(End::Unknown("text")),
    }
    let pasted = hook::since_boot();
    let (mut stood, mut still) = (None, (String::new(), 0));
    loop {
        let Ok(Ok((seen, proof))) = look() else {
            return Ok(End::Unknown("text"));
        };
        let now = hook::since_boot();
        let ours = seen.field.holds(text) && seen.drafts && !seen.asks && !seen.in_mode;
        if ours {
            let since = *stood.get_or_insert(now);
            if still.0 != proof.output || seen.half {
                still = (proof.output.clone(), now);
            }
            if now.saturating_sub(still.1) >= STILL {
                let by = pasted + SHOWN + OFFERED;
                match guarded(mux, pin, Some(&proof), held, by, &keys(pin, b"\r")) {
                    Ok(Took::Yes) => break,
                    Ok(Took::No) => (),
                    Ok(Took::Past) => return Ok(End::Unknown("text")),
                    Err(_) => return Ok(End::Unknown("all")),
                }
            }
            if now.saturating_sub(since) >= OFFERED {
                return Ok(End::Unknown("text"));
            }
        } else if stood.is_some() || seen.asks || now.saturating_sub(pasted) >= SHOWN {
            return Ok(End::Unknown("text"));
        }
        thread::sleep(SOON);
    }
    let entered = hook::since_boot();
    while hook::since_boot().saturating_sub(entered) < SHOWN {
        thread::sleep(SOON);
        let Ok(Ok((seen, _))) = look() else {
            break;
        };
        // A question can have taken the box away, and it may be the one that our Enter has met. That is for a person to see.
        if !seen.asks && seen.field == Field::Empty {
            return Ok(End::Sent);
        }
    }
    Ok(End::Unknown("all"))
}

#[derive(Default, Serialize)]
struct Answer {
    said: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    why: Option<Why>,
    /// For a person who has called this by hand. A window has words of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    words: Option<&'static str>,
    /// What stands there or has gone out when nobody can tell the end of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    typed: Option<&'static str>,
}

impl Answer {
    fn of(end: End) -> Self {
        match end {
            End::Sent => Self {
                said: "sent",
                ..Self::default()
            },
            End::Not(why) => Self {
                said: "not_sent",
                why: Some(why),
                ..Self::default()
            },
            End::Unknown(typed) => Self {
                said: "unknown",
                typed: Some(typed),
                ..Self::default()
            },
        }
    }
}

pub(super) fn run(mux: &Mux, args: &[&str]) -> io::Result<()> {
    let usage = || {
        io::Error::other(
            "use kovan say PIN --agent PID.STARTED --input BYTES [--look] [--operator]",
        )
    };
    let (args, operator) = match args {
        [rest @ .., "--operator"] => (rest, true),
        _ => (args, false),
    };
    let (args, only_look) = match args {
        [rest @ .., "--look"] => (rest, true),
        _ => (args, false),
    };
    let [pin, "--agent", agent, "--input", bytes] = args else {
        return Err(usage());
    };
    let pin = Pin::parse(pin)?;
    let agent = process(agent).ok_or_else(usage)?;
    let announced = bytes
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=4 * LONGEST).contains(n))
        .ok_or_else(usage)?;
    // The line `go` comes behind it on the same way.
    let mut text = vec![0; announced];
    io::stdin()
        .read_exact(&mut text)
        .map_err(|_| io::Error::other("the text did not arrive whole"))?;
    let text = String::from_utf8(text).map_err(|_| io::Error::other("a text is UTF-8"))?;
    let answer = |answer: Answer| -> io::Result<()> {
        println!("{}", serde_json::to_string(&answer)?);
        Ok(())
    };
    if let Some((why, words)) = why_not(&text) {
        return answer(Answer {
            words: Some(words),
            ..Answer::of(End::Not(why))
        });
    }
    let look = || look(mux, &pin, agent, operator);
    let not = |why| answer(Answer::of(End::Not(why)));
    let first = match good(&text, &look)? {
        Ok(proof) => proof,
        Err(why) => return not(why),
    };
    // Whoever may only look leaves no word on the pane.
    let hold = match only_look {
        true => None,
        false => match Hold::take(mux, &pin)? {
            None => return not(Why::OtherSend),
            hold => hold,
        },
    };
    let proof = match rested(&text, first, 4, &look)? {
        Ok(proof) => proof,
        Err(why) => return not(why),
    };
    let Some(hold) = hold else {
        return answer(Answer {
            said: "ready",
            ..Answer::default()
        });
    };
    let Some(go) = waited_for_go()? else {
        return not(Why::Late);
    };
    let end = send(&hold, &text, go, &proof, &look)?;
    drop(hold);
    answer(Answer::of(end))
}

#[cfg(test)]
mod tests {
    use super::{free, process, room, why_not, Seen, Why, HOLD};
    use crate::detect::field::Field;

    fn at_rest() -> Seen {
        Seen {
            input_off: false,
            synchronized: false,
            in_mode: false,
            asks: false,
            rests: true,
            drafts: false,
            half: false,
            marks: true,
            field: Field::Empty,
            at_beginning: true,
            size: (100, 40),
        }
    }

    #[test]
    fn a_sentence_goes_and_what_could_run_or_choose_does_not() {
        for text in [
            "bugün akşama kadar testleri bitirin 👩‍💻",
            "look at /help and @src first",
            "it costs $5 today",
            "a@b is no address of ours",
            "write to a@b",
            "it costs US$5",
            "3 tests are red",
            "read this file @src ",
            "why is it red?",
        ] {
            assert_eq!(why_not(text), None, "{text}");
        }
        for text in [
            "",
            "  ",
            "\u{200d}",
            "one\ntwo",
            "one\n",
            "a\rb",
            "a\tb",
            "a\x1b[201~b",
            "a\u{202e}b",
            "/quit",
            "  /quit",
            "!ls",
            " ! ls",
            "# note",
            "& more",
            "read this file @src",
            "use $sk",
            "use $",
            "? why is it red",
            "look there (@src",
            "the skill \"$sk",
            "src/@types",
        ] {
            assert!(why_not(text).is_some(), "{text:?}");
        }
        assert_eq!(why_not(&"ş".repeat(800)), None);
        assert!(why_not(&"ş".repeat(801)).is_some());
        assert_eq!(why_not(&"🐝".repeat(400)), None);
        assert!(why_not(&"🐝".repeat(401)).is_some());
    }

    #[test]
    fn each_text_that_is_refused_has_its_own_word() {
        for (text, why) in [
            (" ", Why::Nothing),
            ("one\ntwo", Why::Lines),
            ("a\x1b[201~b", Why::Signs),
            (&"x".repeat(801), Why::Long),
            ("/quit", Why::Command),
            ("use $sk", Why::List),
            ("the folder is C:\\", Why::Backslash),
        ] {
            assert_eq!(why_not(text).map(|(why, _)| why), Some(why), "{text:?}");
        }
    }

    #[test]
    fn only_an_agent_at_rest_with_an_empty_box_is_written_to() {
        let against = |change: fn(&mut Seen)| {
            let mut seen = at_rest();
            change(&mut seen);
            seen.against("a sentence")
        };
        assert_eq!(against(|_| ()), None);
        assert_eq!(against(|s| s.input_off = true), Some(Why::Closed));
        assert_eq!(against(|s| s.synchronized = true), Some(Why::Closed));
        assert_eq!(against(|s| s.in_mode = true), Some(Why::Scrolled));
        assert_eq!(against(|s| s.asks = true), Some(Why::Asks));
        assert_eq!(against(|s| s.rests = false), Some(Why::Works));
        assert_eq!(against(|s| s.half = true), Some(Why::Works));
        assert_eq!(against(|s| s.marks = false), Some(Why::Mode));
        assert_eq!(against(|s| s.field = Field::Mode), Some(Why::Mode));
        assert_eq!(against(|s| s.field = Field::Unknown), Some(Why::NoBox));
        assert_eq!(
            against(|s| s.field = Field::Text("half a line".into())),
            Some(Why::Text)
        );
        assert_eq!(against(|s| s.size = (100, 2)), Some(Why::NoRoom));
        assert_eq!(against(|s| s.at_beginning = false), Some(Why::NoBox));
        // A draft keeps an agent from being told as at rest. The person has to hear of the draft and not of work.
        let mut both = at_rest();
        (both.rests, both.field) = (false, Field::Text("half a line".into()));
        assert_eq!(both.against("a sentence"), Some(Why::Text));
        // A question takes the box away, and that is what the person has to hear.
        let mut asks = at_rest();
        (asks.asks, asks.rests, asks.field) = (true, false, Field::Unknown);
        assert_eq!(asks.against("a sentence"), Some(Why::Asks));
    }

    #[test]
    fn a_pane_is_free_without_a_word_or_behind_one_that_is_over() {
        let word = |at: u64| format!("0123456789abcdef.{at}");
        assert!(free("", 100_000));
        assert!(!free(&word(100_000), 100_000));
        assert!(!free(&word(100_000 - HOLD), 100_000));
        assert!(free(&word(100_000 - HOLD - 1), 100_000));
        // The computer was started anew meanwhile.
        assert!(free(&word(100_001), 100_000));
        for strange in [
            "x",
            "0123456789abcdef",
            "0123456789abcdef.",
            "0123456789abcdeg.5",
            "0123.5",
            "0123456789abcdef.5.6",
        ] {
            assert!(!free(strange, 100_000), "{strange}");
        }
    }

    #[test]
    fn go_names_its_journey() {
        let journey = |line| super::journey(line, "7f3a");
        assert_eq!(journey("go 7f3a 0\n"), Some(0));
        assert_eq!(journey("go 7f3a 740\n"), Some(740));
        assert_eq!(journey("go 7f3a 99999\n"), Some(2_000));
        for bad in [
            "",
            "go",
            "go\n",
            "go \n",
            "go -5\n",
            "go 0\n",
            "go 7f3a\n",
            "go 7f3a \n",
            "go 7f3a -5\n",
            "go 7f3b 5\n",
            "go 7f3a 5 6\n",
            "stop\n",
            "GO 5\n",
        ] {
            assert_eq!(journey(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_process_is_two_numbers() {
        assert_eq!(process("71.90012"), Some((71, 90012)));
        for bad in [
            "",
            "71",
            "71.",
            ".5",
            "71.5.6",
            "+71.5",
            "71.-5",
            "x.5",
            "99999999999.5",
        ] {
            assert_eq!(process(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_text_that_the_box_cuts_has_no_room() {
        let long = "word ".repeat(160);
        assert!(room("a sentence", (80, 12)));
        assert!(room(&long, (120, 40)));
        assert!(!room(&long, (120, 12)));
        assert!(!room(&long, (40, 40)));
        assert!(!room("a sentence", (12, 40)));
        assert!(!room(&"x".repeat(800), (80, 24)));
    }
}
