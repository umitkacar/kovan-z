//! `--fresh-input`: a key that comes late does not answer another question of an agent.
//!
//! The window around a view says of each picture that it has arrived. A key goes by the last picture that was seen when it was typed:
//! it is refused when that is too long ago, or when an agent asks something else by now. A shell asks nothing, and nothing is refused
//! there.
use super::super::paint::Frame;
use crate::detect::field::{field, has_row, Field};
use crate::detect::question::{read, Kind, Question, Reading};
use std::{cell::RefCell, collections::VecDeque, io, rc::Rc};

/// Who is in front in the pane.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Stands {
    /// A shell, or a program that is no agent. What an agent has asked can still stand above the prompt when that agent has ended.
    Nobody,
    /// Nobody was found, but the program in front shows another terminal: ssh, or tmux.
    Behind,
    Agent(&'static str),
    /// It could not be found out. That counts as an agent.
    Doubt,
}

/// What a picture asks.
#[derive(Clone, Debug)]
pub(super) enum Target {
    /// Nothing: the box of an agent, its work, or a shell.
    Ordinary,
    Asked(Rc<Question>),
    /// Something that no reader understands. Only this very picture can be answered.
    Exact,
}

impl Target {
    /// Only the reader of the agent that stands there is asked: the one for Codex takes a `[y/n]` in an answer of Claude Code for a
    /// question. Where nobody is found both are, for an agent can stand behind ssh, but then only a question that one of them knows
    /// counts. A script that has once asked `[y/N]` is no agent. In doubt neither of the two may understand it.
    pub(super) fn read(stands: Stands, text: &str) -> Self {
        let readers: &[&str] = match &stands {
            Stands::Agent(agent) => std::slice::from_ref(agent),
            _ => &["claude", "codex"],
        };
        let mut unclear = 0;
        for agent in readers {
            match read(agent, text, "", "") {
                Reading::Asked(q) if q.kind != Kind::Unknown => return Self::Asked(Rc::new(*q)),
                Reading::Nothing => (),
                Reading::Hidden | Reading::Asked(_) => unclear += 1,
            }
        }
        let found = !matches!(stands, Stands::Nobody | Stands::Behind);
        if found && unclear == readers.len() {
            Self::Exact
        } else {
            Self::Ordinary
        }
    }

    /// Whether the box for words of the agent that stands there is seen whole, with the cursor in it. A question of the agent takes its
    /// place, so none stands there then, whatever else the picture cuts off.
    pub(super) fn boxed(stands: Stands, frame: &Frame) -> bool {
        let text = frame.captured_text();
        let agents: &[&str] = match &stands {
            Stands::Agent(agent) => std::slice::from_ref(agent),
            _ => &["claude", "codex"],
        };
        agents.iter().any(|agent| {
            matches!(field(agent, text), Field::Empty | Field::Text(_))
                && has_row(agent, text, frame.cursor_row())
        })
    }

    pub(super) fn is_question(&self) -> bool {
        matches!(self, Self::Asked(_))
    }

    /// Whether `now` asks something that this one did not. Words that somebody types into an answer change its label, so the labels do not
    /// count. For a view that keeps no receipts and does not know what it has sent.
    pub(super) fn is_followed_by(&self, now: &Self) -> bool {
        let words = |q: &Question| {
            let (title, detail) = (q.title.clone(), q.detail.clone());
            (q.kind, title, detail, q.command.clone())
        };
        match (self, now) {
            (_, Self::Ordinary) | (Self::Exact, Self::Exact) => false,
            (Self::Asked(a), Self::Asked(b)) => words(a) != words(b),
            _ => true,
        }
    }

    /// Whether `now` asks what this one did. `sent` is what has gone to the program since, and `next` what would go now.
    fn holds(&self, now: &Self, sent: Option<&[u8]>, next: &[u8]) -> bool {
        match (self, now) {
            // The question has gone, and what was typed behind the answer is for the box.
            (Self::Ordinary | Self::Asked(_), Self::Ordinary) => true,
            // One that is cut off can be another one with the same end. An arrow answers neither.
            (Self::Asked(a), Self::Asked(b)) if a.truncated && b.truncated => arrows(next),
            (Self::Asked(a), Self::Asked(b)) if a.truncated || b.truncated => false,
            (Self::Exact, Self::Exact) => arrows(next),
            (Self::Asked(a), Self::Asked(b)) => a.hash == b.hash || worded(a, b, sent, next),
            _ => false,
        }
    }
}

/// Some answers take words, and those stand where the label of the answer was: "Type something" becomes "a", and "Yes" becomes
/// "Yes, use". Each letter makes another text of it. It is the same question while everything else is the same to the letter, and
/// the label is one of the states through which the keys that were sent lead the old one. "Yes" and then "Yes, and don't ask again"
/// are two questions, whatever was typed between them.
fn worded(a: &Question, b: &Question, sent: Option<&[u8]>, next: &[u8]) -> bool {
    let several = a.kind == Kind::Choice;
    let rest = |q: &Question| {
        let choices: Vec<_> = q
            .choices
            .iter()
            .map(|c| (c.n, unticked(&c.label, several).0))
            .collect();
        (
            q.kind,
            q.title.clone(),
            q.detail.clone(),
            q.command.clone(),
            choices,
        )
    };
    if a.truncated || b.truncated || rest(a) != rest(b) {
        return false;
    }
    let label = |label| unticked(label, several).1;
    let mut other = a
        .choices
        .iter()
        .zip(&b.choices)
        .filter(|(x, y)| label(&x.label) != label(&y.label));
    let (x, y) = match (other.next(), other.next()) {
        // Only ticks have come or gone, and those are the person's own.
        (None, _) => return true,
        (Some(pair), None) => pair,
        _ => return false,
    };
    let there = x.marked && y.marked;
    let Some(sent) = sent else {
        return there && (harmless(next) || arrows(next));
    };
    let permission = a.kind == Kind::Permission;
    let made = |keys: &[u8]| fit(label(&x.label), label(&y.label), keys, permission);
    let answers = |keys: &&[u8]| !keys.iter().any(|b| matches!(b, b'\r' | b'\n'));
    let walk = stretches(sent);
    // Somebody goes to an answer and writes, or writes and goes on, before a picture of it has come back.
    if walk.len() > 1
        && walk
            .iter()
            .take_while(|k| answers(k))
            .any(|k| made(k) == Fit::Yes)
    {
        return true;
    }
    if !there {
        return false;
    }
    match made(sent) {
        Fit::Yes => true,
        Fit::Perhaps => harmless(next) || arrows(next),
        Fit::No => false,
    }
}

/// Where several answers can be taken each has a box, `[ ] Tests`, and one sign in it is a tick and no word. Whether there is one,
/// and the words behind it.
fn unticked(label: &str, several: bool) -> (bool, &str) {
    let words = || {
        let mut rest = label.strip_prefix('[')?.chars();
        rest.next()?;
        rest.as_str().strip_prefix("] ")
    };
    match words().filter(|_| several) {
        Some(words) => (true, words),
        None => (false, label),
    }
}

/// Nothing but arrows. They go about among the answers and give none.
fn arrows(next: &[u8]) -> bool {
    !next.is_empty()
        && next
            .chunks(3)
            .all(|key| matches!(key, [0x1b, b'[' | b'O', b'A'..=b'D']))
}

/// What was sent between the arrows that go from one answer to another: the words of one answer stand in one such part.
fn stretches(sent: &[u8]) -> Vec<&[u8]> {
    let (mut parts, mut from, mut at) = (Vec::new(), 0, 0);
    while at < sent.len() {
        if matches!(sent[at..], [0x1b, b'[' | b'O', b'A' | b'B', ..]) {
            parts.push(&sent[from..at]);
            at += 3;
            from = at;
        } else {
            at += 1;
        }
    }
    parts.push(&sent[from..]);
    parts
}

/// Letters without a digit, and Backspace. Enter and a digit are what answers.
fn harmless(next: &[u8]) -> bool {
    !next.is_empty()
        && std::str::from_utf8(next).is_ok_and(|text| {
            text.chars()
                .all(|c| matches!(c, '\u{8}' | '\u{7f}') || !c.is_control() && !c.is_numeric())
        })
}

#[derive(Debug, PartialEq)]
enum Fit {
    Yes,
    /// A key was sent whose work on the words nobody here knows, or none of them is left.
    Perhaps,
    No,
}

/// Claude Code puts the words behind the label and this: "Yes" and then "Yes, use the other".
const PLACE: &str = ",";

/// Whether `sent`, typed at an answer with the label `old`, can have made `new` of it. The program can be some keys behind, so each
/// step on the way counts. Blanks do not, for a narrow window folds a label.
fn fit(old: &str, new: &str, sent: &[u8], permission: bool) -> Fit {
    let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let now = bare(new);
    // A row of the program can stand below the words and belong to the label. It says what the answer does, so it has to stay.
    let rows: Vec<&str> = old.split('\n').collect();
    let mut fields = Vec::new();
    for n in 1..=rows.len() {
        let (front, below) = (bare(&rows[..n].concat()), bare(&rows[n..].concat()));
        // As they stand there, for a Backspace takes a blank as well.
        let long: usize = rows[..n].iter().map(|row| row.chars().count()).sum();
        fields.extend(now.strip_suffix(&below).map(|words| (front, words, long)));
    }
    // `added` stands where a field begins, less the letters that Backspace took from what was there.
    let made = |added: &str, cut: usize| {
        let added = bare(added);
        fields.iter().any(|&(ref front, words, _)| {
            let mut begins = vec![front.clone()];
            if !added.is_empty() || cut > 0 {
                begins.push(format!("{front}{PLACE}"));
                // "Yes, and tell Claude what to do next" stands for words that nobody has written yet.
                begins.extend(front.find(PLACE).map(|at| front[..=at].to_owned()));
                if !permission {
                    begins.push(String::new());
                }
            }
            words.strip_suffix(&added).is_some_and(|before| {
                // The window can have folded the person's own words, so `cut` may reach through the row below them too.
                begins.iter().any(|b| {
                    b.strip_prefix(before)
                        .is_some_and(|gone| gone.chars().count() <= cut)
                })
            })
        })
    };
    let Ok(text) = std::str::from_utf8(sent) else {
        return Fit::Perhaps;
    };
    let (mut added, mut cut, mut otherwise) = (String::new(), 0, Fit::No);
    let mut rest = text;
    if made("", 0) {
        return Fit::Yes;
    }
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            // That question has its answer.
            '\r' | '\n' => return Fit::No,
            '\u{8}' | '\u{7f}' if added.pop().is_none() => cut += 1,
            '\u{8}' | '\u{7f}' => (),
            // It opens the field, with a hint in it that the program makes.
            '\t' if now.starts_with(&bare(rows[0])) => otherwise = Fit::Perhaps,
            '\t' => (),
            c if c.is_control() => return Fit::Perhaps,
            c => added.push(c),
        }
        if made(&added, cut) {
            return Fit::Yes;
        }
        // All the words are taken back. The program shows a hint of its own then, and nobody here knows that one.
        if !permission && fields.iter().any(|&(_, _, long)| cut >= long.max(1)) {
            otherwise = Fit::Perhaps;
        }
    }
    otherwise
}

/// What has gone to the program, as far back as a receipt can live. It is only compared, and it leaves this process for the pane alone.
#[derive(Default)]
pub(super) struct Sent {
    end: u64,
    bytes: VecDeque<u8>,
    /// Where each write began, and when.
    writes: VecDeque<(u64, u64)>,
}

impl Sent {
    const KEPT: usize = 1024;
    /// So long a program can take to show a key, in milliseconds, and so much a hand sends meanwhile.
    const DRAWN: u64 = 500;
    const HAND: u64 = 32;
    /// Each way costs a walk through all that was sent since. A hand sends no more than this until a picture comes back.
    const SHORT: u64 = 64;

    pub(super) fn push(&mut self, bytes: &[u8], now: u64) {
        self.writes.push_back((self.end, now));
        while self.writes.len() > Self::HAND as usize {
            self.writes.pop_front();
        }
        self.end += bytes.len() as u64;
        self.bytes.extend(bytes);
        let over = self.bytes.len().saturating_sub(Self::KEPT);
        self.bytes.drain(..over);
    }

    pub(super) fn end(&self) -> u64 {
        self.end
    }

    fn since(&self, at: u64) -> Option<Vec<u8>> {
        let len = usize::try_from(self.end.checked_sub(at)?).ok()?;
        let from = self.bytes.len().checked_sub(len)?;
        Some(self.bytes.range(from..).copied().collect())
    }

    /// What can have changed a picture that was taken at `at` and at the time `when`: all that was sent since, and in front of it the
    /// last keys, one more each time, for the program may not have shown them yet.
    fn behind(&self, at: u64, when: u64) -> Vec<Option<Vec<u8>>> {
        let late = |&&(from, sent): &&(u64, u64)| {
            from < at && from + Self::HAND >= at && sent + Self::DRAWN > when
        };
        let short = self.end.saturating_sub(at) <= Self::SHORT;
        let first = self.writes.iter().filter(|_| short).find(late);
        let first = first.map_or(at, |w| w.0);
        let Some(all) = self.since(first) else {
            return vec![self.since(at)];
        };
        // A key is never cut in two.
        let begins = |&n: &usize| {
            std::str::from_utf8(&all[n..]).is_ok()
                && !all[..n].ends_with(b"\x1b")
                && !all[..n].ends_with(b"\x1b[")
                && !all[..n].ends_with(b"\x1bO")
        };
        let known = (at - first) as usize;
        let starts = (0..known).rev().filter(begins);
        std::iter::once(known)
            .chain(starts)
            .map(|n| Some(all[n..].to_vec()))
            .collect()
    }
}

/// All times belong to the receiver. Acknowledgment never resets the clock.
#[derive(Clone, Debug)]
pub(super) struct InputReceipt {
    pub(super) generation: u64,
    pub(super) size: (usize, usize),
    issued: u64,
    lifetime: u64,
    timing: Timing,
    target: Target,
    /// Where `Sent` ended when this picture was taken.
    sent: u64,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Timing {
    Live,
    // Only a short suffix already read with the closing paste delimiter.
    Suffix(u64),
    /// It came at this time and lay in our own line until now.
    Laid(u64),
    // Admitted at the opening delimiter, with the same question throughout.
    PasteContinuation,
}

pub(super) fn stale() -> io::Error {
    io::Error::other("input withheld: the picture changed or expired; reopen the view")
}

impl InputReceipt {
    /// So long a key can lie in our line, in milliseconds, and still go by the picture that was seen when it came.
    const LAIN: u64 = 2_000;

    pub(super) fn with(mut self, timing: Timing) -> Self {
        self.timing = timing;
        self
    }

    pub(super) fn check_age(self, now: u64) -> io::Result<Self> {
        if self.is_young(now) {
            Ok(self)
        } else {
            Err(stale())
        }
    }

    pub(super) fn is_young(&self, now: u64) -> bool {
        let at = match self.timing {
            Timing::Live => now,
            Timing::Suffix(at) | Timing::Laid(at) => at,
            Timing::PasteContinuation => return true,
        };
        let most = match self.timing {
            Timing::Laid(_) => Self::LAIN,
            _ => 10_000,
        };
        self.issued > 0
            && now.checked_sub(at).is_some_and(|age| age < most)
            && at
                .checked_sub(self.issued)
                .is_some_and(|ms| ms < self.lifetime)
    }

    pub(super) fn is_calm(&self) -> bool {
        matches!(self.target, Target::Ordinary)
    }

    /// A smaller picture can cut off the question that has come meanwhile.
    fn cut_by(&self, frame: &Frame) -> bool {
        let size = frame.size();
        size.0 < self.size.0 || size.1 < self.size.1
    }

    /// Whether a moment can still show that nothing is asked at a smaller picture: an agent draws its box anew for it, and until then
    /// that can be cut off. At a question nothing is waited for.
    pub(super) fn waits_for(
        &self,
        frame: &Frame,
        asks: impl Fn(&Frame) -> Target,
        boxed: impl Fn(&Frame) -> bool,
    ) -> bool {
        self.cut_by(frame)
            && matches!(self.target, Target::Ordinary)
            && !asks(frame).is_question()
            && !boxed(frame)
    }

    /// This receipt at the output of `frame`, for `next`: only where what was asked, or nothing, stands there still.
    pub(super) fn moved_to(
        mut self,
        frame: &Frame,
        asks: impl Fn(&Frame) -> Target,
        boxed: impl Fn(&Frame) -> bool,
        sent: &RefCell<Sent>,
        next: &[u8],
    ) -> Option<Self> {
        let generation = frame.generation?;
        let size = frame.size();
        let calm = || matches!(self.target, Target::Ordinary) && boxed(frame);
        if frame.half || self.cut_by(frame) && !calm() {
            return None;
        }
        // The terminal grows when a line above it goes, also in the middle of a paste. All that was seen is still seen then.
        if generation != self.generation || size != self.size {
            let now = asks(frame);
            let ways = sent.borrow().behind(self.sent, self.issued);
            let holds = |keys: &Option<Vec<u8>>| self.target.holds(&now, keys.as_deref(), next);
            if !ways.iter().any(holds) {
                return None;
            }
            (self.generation, self.size) = (generation, size);
            (self.target, self.sent) = (now, frame.sent);
        }
        Some(self)
    }
}

#[derive(Default)]
pub(super) struct InputReceipts {
    number: u64,
    sent: Option<InputReceipt>,
    seen: Option<InputReceipt>,
    pending: VecDeque<(u64, InputReceipt)>,
    last_ack: Option<u64>,
    journey: Option<u64>,
    prior_sample: Option<(u64, u64)>,
    pub(super) locked: bool,
    /// Behind a refusal: the picture that was seen until then, where it asked nothing. For a stop key alone.
    before: Option<InputReceipt>,
}

impl InputReceipts {
    pub(super) fn invalidate(&mut self) {
        self.last_ack = None;
        self.seen = None;
        self.sent = None;
        self.before = None;
        self.pending.clear();
    }

    /// Something was refused. Nothing goes on by itself until the person has looked, but for a stop key that lies here already.
    pub(super) fn lock(&mut self) {
        let before = match self.seen.take() {
            Some(seen) => Some(seen).filter(InputReceipt::is_calm),
            // The next letter of the same line, refused behind the first one.
            None => self.before.take().filter(|_| self.locked),
        };
        self.invalidate();
        (self.locked, self.before) = (true, before);
    }

    /// The receipt for Ctrl+C, Ctrl+\ or Ctrl+Z behind letters that were refused. Somebody has typed them to stop the program, and that is
    /// one which leaves no moment for a letter. They answer nothing, and they go by the clock of `typed`: in time when they came, and not
    /// too long in our line. Whoever sends still looks whether something is asked by now. A question that was seen since the refusal can be
    /// what the key was meant for, and when that has gone it must not stop the work behind it.
    pub(super) fn stopping(&self, came: Option<u64>, now: u64) -> io::Result<InputReceipt> {
        let calm = self.seen.as_ref().is_none_or(InputReceipt::is_calm);
        let before = self.before.clone().filter(|_| self.locked && calm);
        let (before, came) = before.zip(came).ok_or_else(stale)?;
        before.with(Timing::Laid(came)).check_age(now)
    }

    /// The number for a picture, when it needs one. `asks` is not called for a picture that has one.
    pub(super) fn issue(
        &mut self,
        frame: &Frame,
        painted: bool,
        now: u64,
        asks: impl Fn(&Frame) -> Target,
    ) -> io::Result<Option<u64>> {
        let generation = frame.generation.ok_or_else(stale)?;
        let size = frame.size();
        let rests = self.sent.as_ref().is_some_and(|r| {
            (r.generation, r.size) == (generation, size)
                && now.checked_sub(r.issued).is_some_and(|ms| ms < 300)
        });
        if rests && !painted {
            return Ok(None);
        }
        self.number = self.number.checked_add(1).ok_or_else(stale)?;
        let receipt = InputReceipt {
            generation,
            size,
            issued: now,
            // The receipt in flight must never enlarge its own budget.
            lifetime: self.lifetime(),
            timing: Timing::Live,
            target: asks(frame),
            sent: frame.sent,
        };
        self.sent = Some(receipt.clone());
        if self.pending.len() == 32 {
            self.pending.pop_front();
        }
        self.pending.push_back((self.number, receipt));
        Ok(Some(self.number))
    }

    fn lifetime(&self) -> u64 {
        1000 + self.journey.unwrap_or(0).min(2000)
    }

    pub(super) fn accept(&mut self, n: u64, now: u64) {
        let Some(i) = self.pending.iter().position(|(id, _)| *id == n) else {
            return;
        };
        let mut receipt = self.pending[i].1.clone();
        // Train the next decision even when the very first trip is long.
        // This ACK may use a prior measurement, never its own delay. A
        // burst of old ACKs after a stall cannot teach a slower link.
        let settled = |(at, _): (u64, u64)| now.saturating_sub(at) >= 50;
        if self.prior_sample.is_some_and(settled) {
            receipt.lifetime = self.lifetime();
        }
        if let Some(elapsed) = now.checked_sub(receipt.issued).filter(|ms| *ms <= 2000) {
            if self.prior_sample.is_none_or(settled) {
                // One outlier cannot turn a fast path into a slow one.
                let prior = self.prior_sample.map_or(elapsed, |(_, prior)| prior);
                self.journey = Some(prior.min(elapsed));
                self.prior_sample = Some((now, elapsed));
            }
        }
        self.seen = receipt.check_age(now).ok();
        self.last_ack = self.seen.as_ref().map(|_| n);
        self.pending.drain(..=i);
    }

    pub(super) fn resume(&mut self, n: u64, now: u64) -> bool {
        let good = self.last_ack == Some(n) && self.seen.as_ref().is_some_and(|r| r.is_young(now));
        self.locked && good && {
            self.locked = false;
            self.before = None;
            true
        }
    }

    /// The receipt for what came at `came` and is taken up now. On a computer that gives us little time a key lies here for a while, and that
    /// does not make it late: where the picture asked nothing its age ends with the coming of the key. At a question the time goes on, for the
    /// same one can be asked twice. Whoever sends still compares what is asked then.
    pub(super) fn typed(&self, came: Option<u64>, now: u64) -> io::Result<InputReceipt> {
        let laid = came.filter(|_| {
            let seen = self.seen.as_ref();
            seen.is_some_and(|r| matches!(r.target, Target::Ordinary))
        });
        match laid {
            Some(came) if !self.locked => {
                let seen = self.seen.clone().ok_or_else(stale)?;
                seen.with(Timing::Laid(came)).check_age(now)
            }
            _ => self.current(now),
        }
    }

    pub(super) fn current(&self, now: u64) -> io::Result<InputReceipt> {
        if self.locked {
            return Err(stale());
        }
        self.seen.clone().ok_or_else(stale)?.check_age(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: &str = "| working 1\nprompt";

    fn at(generation: u64, size: (usize, usize), sent: u64, text: &str) -> Frame {
        at_row(1, generation, size, sent, text)
    }

    /// `row`: where the cursor stands.
    fn at_row(
        row: usize,
        generation: u64,
        (columns, rows): (usize, usize),
        sent: u64,
        text: &str,
    ) -> Frame {
        let line = format!("3 {row} 1   5 {rows}  0 {columns} {columns} {rows} 1 x 1 0 0 0 0 0 0");
        let mut frame = Frame::parse(&format!("{line}\n{text}"), false).unwrap();
        frame.generation = Some(generation);
        frame.sent = sent;
        assert_eq!(frame.size(), (columns, rows));
        frame
    }

    fn claude(frame: &Frame) -> Target {
        Target::read(Stands::Agent("claude"), frame.captured_text())
    }

    fn claude_box(frame: &Frame) -> bool {
        Target::boxed(Stands::Agent("claude"), frame)
    }

    fn never(_: &Frame) -> bool {
        false
    }

    fn asked(command: &str, choices: &[&str]) -> String {
        let choices: String = (1..)
            .zip(choices)
            .map(|(n, c)| match c.strip_prefix('>') {
                Some(marked) => format!(" ❯ {n}. {marked}\n"),
                None => format!("   {n}. {c}\n"),
            })
            .collect();
        format!(
            "{}\n Bash command\n\n   {command}\n\n Do you want to proceed?\n{choices}\n Esc to cancel\n",
            "─".repeat(80)
        )
    }

    /// Whether `next` may go, typed at the picture `a` when `b` stands there and `sent` has gone out between them.
    fn goes(a: &str, b: &str, sent: &[u8], next: &[u8]) -> bool {
        let log = RefCell::new(Sent::default());
        log.borrow_mut().push(b"what was before", 0);
        let mut r = InputReceipts::default();
        let size = (80, 25);
        let n = r.issue(&at(1, size, log.borrow().end(), a), true, 1000, claude);
        r.accept(n.unwrap().unwrap(), 1001);
        log.borrow_mut().push(sent, 1002);
        let now = at(2, size, log.borrow().end(), b);
        let receipt = r.current(1003).unwrap();
        receipt
            .moved_to(&now, claude, claude_box, &log, next)
            .is_some()
    }

    #[test]
    fn moving_output_holds_a_receipt_and_another_question_does_not() {
        let a = asked("cat notes.txt", &[">Yes", "No"]);
        let b = asked("cat report.txt", &[">Yes", "No"]);
        assert!(claude(&at(1, (80, 25), 0, &a)).is_question());
        assert!(goes(CALM, "- working 2\nprompt abc", b"", b"1"));
        assert!(goes(&a, &a, b"", b"1"));
        for (old, new) in [(CALM, a.as_str()), (&a, &b)] {
            for next in [b"1".as_slice(), b"\r", b"a", b"\x1b"] {
                assert!(!goes(old, new, b"", next), "{old} {new} {next:?}");
            }
        }
        // The question has its answer, and the person types on.
        assert!(goes(&a, CALM, b"1", b"a"));
        // An arrow marks another answer of the same question.
        assert!(goes(
            &a,
            &asked("cat notes.txt", &["Yes", ">No"]),
            b"\x1b[B",
            b"\r"
        ));
        assert!(!goes(
            &a,
            &asked("cat notes.txt", &[">Yes", "No", "Never"]),
            b"",
            b"\r"
        ));
    }

    #[test]
    fn words_that_somebody_types_into_an_answer_make_no_other_question() {
        let one = |label: &str| {
            let label = label.replace('\n', "\n      ");
            asked("make all", &[&format!(">{label}"), "Yes, always", "No"])
        };
        let hint = "Yes, and tell Claude what to do next";
        // Behind the label, in the place of a hint, folded, some letters behind, and with letters taken back.
        for (old, new, sent) in [
            ("Yes", "Yes, use the o", "use the other"),
            ("Yes", "Yes, u", "\tus"),
            (hint, "Yes, u", "use"),
            ("Yes, use", "Yes, use port 80", " port 80"),
            ("Yes, use", "Yes, use a\nlong one", " a long one"),
            ("Yes, use a\nlong one", "Yes, use a\nlong one here", " here"),
            ("Yes, usee", "Yes, use", "\u{7f}"),
            ("Yes, use the", "Yes, use", "\u{7f}\u{7f}\u{7f}\u{7f}"),
            ("Yes, use the", "Yes, use a", "\u{7f}\u{7f}\u{7f}a"),
            ("Yes, u", "Yes, ğü", "\u{7f}ğüx\u{7f}"),
        ] {
            for next in [b"\r".as_slice(), b"1", b"x"] {
                assert!(
                    goes(&one(old), &one(new), sent.as_bytes(), next),
                    "{old} {new} {next:?}"
                );
            }
        }
        let yes = one("Yes");
        let longer = one("Yes, and don't ask again");
        for sent in ["", "a", "and", "use", "\u{7f}", "\t", "use\r", "\x1b[D"] {
            for next in [b"\r".as_slice(), b"1"] {
                assert!(
                    !goes(&yes, &longer, sent.as_bytes(), next),
                    "{sent:?} {next:?}"
                );
            }
        }
        for sent in ["", "a", "and", "use", "use\r"] {
            assert!(!goes(&yes, &longer, sent.as_bytes(), b"x"), "{sent:?}");
        }
        // Behind a Tab or an arrow nobody here knows what stands in the field: letters go, and what answers does not.
        for sent in ["\t", "\x1b[D"] {
            for (next, may) in [
                ("\x1b[B", true),
                ("u", true),
                ("\u{7f}", true),
                ("\r", false),
                ("1", false),
                ("\t", false),
            ] {
                assert_eq!(
                    goes(&yes, &one(hint), sent.as_bytes(), next.as_bytes()),
                    may,
                    "{next:?}"
                );
            }
        }
        assert!(!goes(&yes, &one("Always"), b"\t", b"x"));
        // The answer that is not marked, two at once, another command.
        for other in [
            asked("make all", &[">Yes", "Yes, use", "No"]),
            asked("make all", &[">Yes, use", "Yes, use", "No"]),
            asked("make none", &[">Yes, use", "Yes, always", "No"]),
        ] {
            assert!(!goes(&yes, &other, b"use", b"x"));
        }
    }

    #[test]
    fn only_where_words_are_asked_for_they_stand_in_the_place_of_the_label() {
        let below = "Tell Claude what to change\nshift+tab to approve with this feedback";
        for (old, new, sent, permission, want) in [
            (
                "Type something",
                "a file for each",
                "a file for each user",
                false,
                Fit::Yes,
            ),
            (
                "Type something",
                "port 80",
                "port 8080\u{7f}\u{7f}",
                false,
                Fit::Yes,
            ),
            ("Type something", "a file", "a file", true, Fit::No),
            ("Type something", "a folder", "a file", false, Fit::No),
            (
                below,
                "split it\nshift+tab to approve with this feedback",
                "split it",
                false,
                Fit::Yes,
            ),
            (below, "split it", "split it", false, Fit::Yes),
            // Behind the last letter taken back the program shows its hint.
            ("a", "Type something", "\u{7f}", false, Fit::Perhaps),
            ("a b", "Type something", "\u{7f}\u{7f}", false, Fit::No),
            (
                "a b",
                "Type something",
                "\u{7f}\u{7f}\u{7f}",
                false,
                Fit::Perhaps,
            ),
            ("a", "Type something", "x\u{7f}\u{7f}", false, Fit::Perhaps),
            ("a", "Type something", "x\u{7f}", false, Fit::No),
            ("", "Type something", "x", false, Fit::No),
            ("a", "Type something", "\u{7f}the", false, Fit::Perhaps),
            ("a", "Type something", "\u{7f}\r", false, Fit::No),
            ("a", "Type something", "\u{7f}", true, Fit::No),
            (
                "a\nshift+tab to approve with this feedback",
                below,
                "\u{7f}",
                false,
                Fit::Perhaps,
            ),
            (
                "a\nshift+tab to approve with this feedback",
                "Tell Claude what to change",
                "\u{7f}",
                false,
                Fit::No,
            ),
            // Claude Code keeps that row, with words, without them and when they are taken back.
            (below, "Tell Claude what to change", "", false, Fit::No),
            (
                below,
                "Tell Claude what to change",
                "\u{7f}",
                false,
                Fit::No,
            ),
            (
                below,
                "Tell Claude what to keep",
                "split it",
                false,
                Fit::No,
            ),
        ] {
            assert_eq!(
                fit(old, new, sent.as_bytes(), permission),
                want,
                "{old} {new} {sent}"
            );
        }
    }

    #[test]
    fn only_the_reader_of_the_agent_that_stands_there_is_asked() {
        let rule = "─".repeat(60);
        let talk = format!("● Go on? [y/n]\n\n{rule}\n❯ say [y/n]\n{rule}\n  ? for shortcuts\n");
        let of = |stands, text: &str| match Target::read(stands, text) {
            Target::Ordinary => "nothing",
            Target::Asked(_) => "a question",
            Target::Exact => "unclear",
        };
        assert_eq!(of(Stands::Agent("claude"), &talk), "nothing");
        let script = "Go on? [y/N] ";
        assert_eq!(of(Stands::Agent("codex"), script), "unclear");
        // In doubt who stands there one reader that finds nothing is enough.
        for stands in [Stands::Doubt, Stands::Behind, Stands::Nobody] {
            assert_eq!(of(stands, script), "nothing", "{stands:?}");
        }
        // In the talk above the box of Codex, and in the box itself.
        let codex = include_str!("../../../tests/questions/codex-none.txt");
        let above = codex.replacen("›", &format!("• Go on? [y/n]\n\n{rule}\n›"), 1);
        assert_eq!(of(Stands::Agent("codex"), &above), "nothing");
        let within = codex
            .replace("Ask Codex to do anything", "say [y/n] to it")
            .replace("  ? for shortcuts", "");
        assert_eq!(of(Stands::Agent("codex"), &within), "nothing");
        // A question that is known counts wherever it stands.
        for (agent, text) in [
            (
                "claude",
                include_str!("../../../tests/questions/claude-command.txt"),
            ),
            (
                "codex",
                include_str!("../../../tests/questions/codex-command.txt"),
            ),
        ] {
            for stands in [
                Stands::Agent(agent),
                Stands::Doubt,
                Stands::Behind,
                Stands::Nobody,
            ] {
                assert_eq!(of(stands, text), "a question", "{agent} {stands:?}");
            }
        }
    }

    #[test]
    fn a_larger_picture_is_asked_anew_and_a_smaller_one_refuses() {
        let log = RefCell::new(Sent::default());
        let first = at(5, (80, 20), 0, CALM);
        let mut r = InputReceipts::default();
        let n = r.issue(&first, true, 1, claude).unwrap().unwrap();
        r.accept(n, 2);
        let receipt = r.current(3).unwrap();
        let ask = asked("cat notes.txt", &[">Yes", "No"]);
        for generation in [5, 6] {
            let moved = |size, text: &str| {
                let frame = at(generation, size, 0, text);
                let moved = receipt
                    .clone()
                    .moved_to(&frame, claude, claude_box, &log, b"1");
                moved.map(|r| (r.generation, r.size))
            };
            assert_eq!(moved((80, 22), CALM), Some((generation, (80, 22))));
            assert_eq!(moved((82, 20), CALM), Some((generation, (82, 20))));
            assert_eq!(moved((80, 22), &ask), None);
            assert_eq!(moved((80, 18), CALM), None);
            assert_eq!(moved((78, 20), CALM), None);
        }
        let mut half = at(6, (80, 20), 0, CALM);
        half.half = true;
        assert!(receipt
            .moved_to(&half, claude, claude_box, &log, b"1")
            .is_none());
        // Another size by itself throws no receipt away that is on its way.
        r.issue(&at(5, (80, 22), 0, CALM), true, 4, claude).unwrap();
        assert_eq!(r.current(5).unwrap().size, (80, 20));
    }

    #[test]
    fn at_a_smaller_picture_only_the_whole_box_of_the_agent_shows_that_nothing_is_asked() {
        let rule = "─".repeat(60);
        let calm = format!("● Done.\n\n{rule}\n❯ this par\n{rule}\n  ? for shortcuts\n");
        let log = RefCell::new(Sent::default());
        let seen = |agent: &'static str, text: &str, rows: usize| {
            let asks = move |f: &Frame| Target::read(Stands::Agent(agent), f.captured_text());
            let mut r = InputReceipts::default();
            let first = at(5, (80, rows), 0, text);
            let n = r.issue(&first, true, 1, asks).unwrap().unwrap();
            r.accept(n, 2);
            r.current(3).unwrap()
        };
        // The cursor stands in the box of `calm`, which is its fourth row.
        let goes_at = |row, old: &InputReceipt, agent: &'static str, now: &str, size| {
            let asks = move |f: &Frame| Target::read(Stands::Agent(agent), f.captured_text());
            let boxed = move |f: &Frame| Target::boxed(Stands::Agent(agent), f);
            let now = at_row(row, 6, size, 0, now);
            let moved = old.clone().moved_to(&now, asks, boxed, &log, b"1");
            (moved.is_some(), old.waits_for(&now, asks, boxed))
        };
        let goes = |old: &InputReceipt, agent, now: &str, size| goes_at(3, old, agent, now, size);
        let old = seen("claude", &calm, 30);
        assert_eq!(goes(&old, "claude", &calm, (80, 22)), (true, false));
        assert_eq!(goes(&old, "claude", &calm, (70, 30)), (true, false));
        for row in [0, 1, 2, 4, 5] {
            assert_eq!(goes_at(row, &old, "claude", &calm, (80, 22)), (false, true));
        }
        // An old box stands there still, and below it the first rows of a question whose rest is cut off. No reader finds one in it.
        let begun = format!("{calm}\n Bash command\n\n   cat notes.txt\n");
        // By the rows alone it is a box.
        assert_eq!(goes_at(3, &old, "claude", &begun, (80, 22)), (true, false));
        for row in [6, 7, 8, 9] {
            assert!(!goes_at(row, &old, "claude", &begun, (80, 22)).0, "{row}");
        }
        // The lower rule is not there yet.
        let cut = calm.lines().take(4).collect::<Vec<_>>().join("\n");
        assert_eq!(goes(&old, "claude", &cut, (80, 22)), (false, true));
        // The question that stood there has gone or not: its receipt was given at the larger picture.
        let ask = asked("cat notes.txt", &[">Yes", "No"]);
        let asking = seen("claude", &ask, 30);
        assert_eq!(goes(&asking, "claude", &calm, (80, 22)), (false, false));
        assert_eq!(goes(&old, "claude", &ask, (80, 22)), (false, false));
        // However much of a question is cut off, above or below: no box is seen in what is left, also where a box stood above it.
        let mut tried = 0;
        for file in std::fs::read_dir("tests/questions").unwrap() {
            let path = file.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            let agent = ["claude", "codex"]
                .into_iter()
                .find(|a| name.starts_with(&format!("{a}-")) && name.ends_with(".txt"));
            let Some(agent) = agent else { continue };
            let text = std::fs::read_to_string(&path).unwrap();
            if !Target::read(Stands::Agent(agent), &text).is_question() {
                continue;
            }
            let rows: Vec<&str> = text.lines().collect();
            for n in 1..=rows.len() {
                for part in [&rows[rows.len() - n..], &rows[..n]] {
                    let part = part.join("\n");
                    let old = seen(agent, "● Done.", 100);
                    // Wherever the cursor stands.
                    let boxed = |f: &Frame| {
                        matches!(
                            field(agent, f.captured_text()),
                            Field::Empty | Field::Text(_)
                        )
                    };
                    let asks = |f: &Frame| Target::read(Stands::Agent(agent), f.captured_text());
                    let now = at(6, (70, 40), 0, &part);
                    let moved = old.moved_to(&now, asks, boxed, &log, b"1");
                    assert!(moved.is_none(), "{name}, {n} rows:\n{part}");
                    tried += 1;
                }
            }
        }
        assert!(tried > 500, "{tried}");
    }

    #[test]
    fn an_answer_whose_description_has_changed_is_another_one() {
        let pages = include_str!("../../../tests/questions/claude-choice-pages.txt");
        let says =
            "       Shared between machines, needs a server that somebody has to run and to watch";
        let long = pages.replace(
            says,
            "       Shared between machines\n       It wipes the old cache first",
        );
        assert!(long != pages);
        let marked = |text: &str, n: usize| {
            let text = text.replace("  ❯ 1.", "    1.");
            let there = text.replace(&format!("    {n}."), &format!("  ❯ {n}."));
            assert!(there != text, "{n}");
            there
        };
        let less = |text: &str, row: &str| {
            let rows: Vec<_> = text.lines().filter(|l| !l.contains(row)).collect();
            assert!(rows.len() < text.lines().count(), "{row}");
            rows.join("\n")
        };
        let goes = |a: &str, b: &str, sent: &[u8], next: &[u8]| {
            let log = RefCell::new(Sent::default());
            let mut r = InputReceipts::default();
            let first = at(1, (100, 45), 0, a);
            assert!(claude(&first).is_question());
            let n = r.issue(&first, true, 1, claude).unwrap().unwrap();
            r.accept(n, 2);
            log.borrow_mut().push(sent, 1002);
            let now = at(2, (100, 45), log.borrow().end(), b);
            let receipt = r.current(3).unwrap();
            receipt
                .moved_to(&now, claude, claude_box, &log, next)
                .is_some()
        };
        for sent in [
            "",
            "\x1b[B",
            "\x1b[B\x1b[A",
            "x\x1b[B",
            "\x1b[Bx",
            "\u{7f}",
            "\x1b[B\u{7f}",
            "1\x1b[B",
        ] {
            for next in [b"\r".as_slice(), b"2"] {
                let goes = |a: &str, b: &str| goes(a, b, sent.as_bytes(), next);
                assert!(goes(&marked(pages, 1), &marked(pages, 2)), "{sent:?}");
                for from in [1, 2] {
                    for (a, b) in [
                        (pages.to_owned(), less(pages, "Shared between")),
                        (long.clone(), less(&long, "It wipes")),
                        (less(&long, "It wipes"), long.clone()),
                        (pages.to_owned(), pages.replace("Redis", "Rediss")),
                    ] {
                        assert!(
                            !goes(&marked(&a, from), &marked(&b, 2)),
                            "{from} {sent:?} {b}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn ticks_make_no_other_question_and_words_do() {
        let several = include_str!("../../../tests/questions/claude-choice-several.txt");
        let ticked = |rows: &[&str], sign: &str| {
            rows.iter().fold(several.to_owned(), |text, row| {
                text.replace(&format!("[ ] {row}"), &format!("[{sign}] {row}"))
            })
        };
        let size = (60, 40);
        let goes = |a: &str, b: &str, sent: &[u8], next: &[u8]| {
            let log = RefCell::new(Sent::default());
            let mut r = InputReceipts::default();
            let first = at(1, size, 0, a);
            assert!(claude(&first).is_question());
            let n = r.issue(&first, true, 1, claude).unwrap().unwrap();
            r.accept(n, 2);
            log.borrow_mut().push(sent, 1002);
            let now = at(2, size, log.borrow().end(), b);
            let receipt = r.current(3).unwrap();
            receipt
                .moved_to(&now, claude, claude_box, &log, next)
                .is_some()
        };
        for sign in ["x", "✔", "*"] {
            let one = ticked(&["Format"], sign);
            let two = ticked(&["Format", "Links"], sign);
            for next in [b" ".as_slice(), b"3", b"\x1b[B", b"\r"] {
                assert!(goes(several, &one, b" ", next), "{sign} {next:?}");
                assert!(goes(&one, &two, b"\x1b[B\x1b[B ", next), "{sign} {next:?}");
                assert!(goes(&two, several, b"13", next), "{sign} {next:?}");
            }
            // The words behind it are what is asked.
            let other = one.replace("] Tests", "] Tasks");
            assert!(!goes(several, &other, b" ", b"\r"));
            // Words of one's own, with the tick that they bring.
            let own =
                ticked(&["Type something else"], sign).replace("Type something else", "spell");
            let own = own.replace("  ❯ 1.", "    1.").replace("    4.", "  ❯ 4.");
            let at_four = several
                .replace("  ❯ 1.", "    1.")
                .replace("    4.", "  ❯ 4.");
            assert!(goes(&at_four, &own, b"spelling", b"i"));
            assert!(!goes(&at_four, &own, b"other", b"i"));
        }
        assert!(!goes(
            several,
            &several.replace("[ ] Tests", "Tests"),
            b" ",
            b" "
        ));
        // As a true Claude Code draws it: the first letter of one's own words brings its tick.
        let drawn = include_str!("../../../tests/questions/claude-choice-several-ticked.txt");
        let before = drawn.replace("[✔] ab c", "[ ] Type something else");
        assert!(drawn != before);
        for next in [b"d".as_slice(), b"\x7f", b"1", b"\r"] {
            assert!(goes(&before, drawn, b"ab cd", next), "{next:?}");
            assert!(goes(drawn, &drawn.replace("ab c", "ab"), b"\x7f\x7f", next));
        }
        assert!(!goes(&before, drawn, b"", b"\r"));
        // All of them taken back: letters and arrows go on, and nothing that answers. Only where the mark has stayed.
        let gone = b"\x7f\x7f\x7f\x7f";
        for (next, may) in [
            (b"d".as_slice(), true),
            (b"\x7f", true),
            (b"\x1b[A", true),
            (b"\r", false),
            (b"1", false),
            (b"\t", false),
            (b" ", true),
            (b"\x1b[200~d\x1b[201~", false),
        ] {
            assert_eq!(goes(drawn, &before, gone, next), may, "{next:?}");
            assert!(!goes(drawn, &before, &gone[1..], next), "{next:?}");
            let other = before.replace("] Tests", "] Tasks");
            assert!(!goes(drawn, &other, gone, next), "{next:?}");
            let on = before
                .replace("    3.", "  ❯ 3.")
                .replace("  ❯ 4.", "    4.");
            let sent = [gone, b"\x1b[A".as_slice()].concat();
            assert!(on != before && !goes(drawn, &on, &sent, next), "{next:?}");
        }
        // Over a long line the picture is one of before the arrow, and the words are there already. Or they are written, and the
        // arrow has gone on.
        let above = |text: &str| text.replace("    3.", "  ❯ 3.").replace("  ❯ 4.", "    4.");
        let (far, on) = (above(&before), above(drawn));
        assert!(far != before && on != drawn);
        for arrow in ["\x1b[B", "\x1bOB", "\x1b[A"] {
            let sent = |text: &str| text.replace('^', arrow).into_bytes();
            for next in [b"d".as_slice(), b"\x7f", b"1", b"\r", b"\x1b[B"] {
                assert!(goes(&far, drawn, &sent("^ab cd"), next), "{next:?}");
                assert!(goes(&far, drawn, &sent(" ^^^ab c"), next), "{next:?}");
                assert!(goes(&before, &on, &sent("ab c^"), next), "{next:?}");
                assert!(goes(&far, &on, &sent("^ab c^"), next), "{next:?}");
                // More than is kept, and an arrow within the words.
                let long = format!("^ab c{}", "z".repeat(1100));
                for other in [long.as_str(), "^x\x1b[Dab c"] {
                    assert!(!goes(&far, drawn, &sent(other), next), "{next:?}");
                }
                // Other words, none, no arrow, or an answer before them.
                for other in ["^ax", "^", "ab c", "\r^ab c", "^\r^ab c", "^a\x1b[Db c"] {
                    assert!(!goes(&far, drawn, &sent(other), next), "{other:?} {next:?}");
                }
                for other in ["ab^", "^", "ab c", "\r^ab c^"] {
                    assert!(
                        !goes(&before, &on, &sent(other), next),
                        "{other:?} {next:?}"
                    );
                }
            }
        }
        // Only a question with several answers has such boxes.
        assert_eq!(unticked("[x] Format", true), (true, "Format"));
        assert_eq!(unticked("[x] Format", false), (false, "[x] Format"));
        for label in ["[] Format", "[ab] Format", "[x]Format", "Format [x] ", "["] {
            assert_eq!(unticked(label, true), (false, label));
        }
    }

    #[test]
    fn an_arrow_goes_where_a_question_is_not_seen_whole() {
        let answers = [
            b"\r".as_slice(),
            b"1",
            b"y",
            b" ",
            b"\t",
            b"\x1b",
            b"\x1b[Z",
            b"\x1b[B\r",
        ];
        let up_and_down = [b"\x1b[B".as_slice(), b"\x1b[A\x1b[A", b"\x1bOB"];
        assert!(up_and_down.iter().all(|keys| arrows(keys)));
        assert!(!answers.iter().any(|keys| arrows(keys)) && !arrows(b""));
        let cut = include_str!("../../../tests/questions/codex-command-cut.txt");
        let Target::Asked(q) = Target::read(Stands::Agent("codex"), cut) else {
            panic!("no question")
        };
        for target in [Target::Exact, Target::Asked(q)] {
            assert!(target.holds(&target, None, b"\x1b[B"));
            assert!(!answers.iter().any(|keys| target.holds(&target, None, keys)));
        }
        let whole = asked("make all", &[">Yes", "No"]);
        let cut_off = Target::read(Stands::Agent("codex"), cut);
        let seen_whole = Target::read(Stands::Agent("claude"), &whole);
        assert!(!seen_whole.holds(&cut_off, None, b"\x1b[B"));
        assert!(!cut_off.holds(&seen_whole, None, b"\x1b[B"));
        let other = asked("make none", &[">Yes", "No"]);
        assert!(!goes(&whole, &other, b"", b"\x1b[B"));
        assert!(!goes(CALM, &whole, b"", b"\x1b[B"));
    }

    #[test]
    fn a_question_that_is_cut_off_is_answered_at_that_very_picture() {
        let cut = include_str!("../../../tests/questions/codex-command-cut.txt");
        let codex = |frame: &Frame| Target::read(Stands::Agent("codex"), frame.captured_text());
        let log = RefCell::new(Sent::default());
        let size = (36, 24);
        let first = at(5, size, 0, cut);
        let Target::Asked(old) = codex(&first) else {
            panic!("no question")
        };
        assert!(old.truncated);
        // No words explain a difference in it either.
        let mut new = Question::clone(&old);
        let marked = new.choices.iter_mut().find(|c| c.marked).unwrap();
        marked.label.push_str(", use");
        assert!(!worded(&old, &new, Some(b"use"), b"x"));
        let whole = |q: &Question| Question {
            truncated: false,
            ..q.clone()
        };
        assert!(worded(&whole(&old), &whole(&new), Some(b"use"), b"x"));
        let mut r = InputReceipts::default();
        let n = r.issue(&first, true, 1, codex).unwrap().unwrap();
        r.accept(n, 2);
        for (generation, may) in [(5, true), (6, false)] {
            let frame = at(generation, size, 0, cut);
            let moved = r
                .current(3)
                .unwrap()
                .moved_to(&frame, codex, never, &log, b"y");
            assert_eq!(moved.is_some(), may);
        }
    }

    #[test]
    fn a_receipt_goes_on_from_the_words_that_it_has_met() {
        let one = |label: &str| asked("make all", &[&format!(">{label}"), "No"]);
        let log = RefCell::new(Sent::default());
        let mut r = InputReceipts::default();
        let size = (80, 25);
        let n = r.issue(&at(1, size, 0, &one("Yes")), true, 1, claude);
        r.accept(n.unwrap().unwrap(), 2);
        log.borrow_mut().push(b"use", 3);
        let words = at(2, size, log.borrow().end(), &one("Yes, use"));
        let met = r
            .current(3)
            .unwrap()
            .moved_to(&words, claude, claude_box, &log, b"1");
        // More than is kept, and nothing of it shows.
        log.borrow_mut().push(&[b'x'; Sent::KEPT + 1], 3);
        let later = at(3, size, log.borrow().end(), &one("Yes, use"));
        assert!(met
            .unwrap()
            .moved_to(&later, claude, claude_box, &log, b"1")
            .is_some());
        let first = r.current(4).unwrap();
        assert!(first
            .moved_to(&later, claude, claude_box, &log, b"1")
            .is_none());
    }

    #[test]
    fn a_picture_can_be_some_keys_behind() {
        let several = include_str!("../../../tests/questions/claude-choice-several-ticked.txt");
        let one = |words: &str| several.replace("[✔] ab c", words);
        let hint = "[ ] Type something else";
        let size = (60, 40);
        // `early` had gone when the picture was taken, so many milliseconds before it, and `late` goes behind it.
        let goes = |a: &str, early: &[&[u8]], ms: u64, b: &str, late: &[u8], next: &[u8]| {
            let log = RefCell::new(Sent::default());
            for keys in early {
                log.borrow_mut().push(keys, 1000 - ms);
            }
            let mut r = InputReceipts::default();
            let first = at(1, size, log.borrow().end(), &one(a));
            let n = r.issue(&first, true, 1000, claude).unwrap().unwrap();
            r.accept(n, 1001);
            if !late.is_empty() {
                log.borrow_mut().push(late, 1002);
            }
            let now = at(2, size, log.borrow().end(), &one(b));
            let receipt = r.current(1003).unwrap();
            receipt
                .moved_to(&now, claude, claude_box, &log, next)
                .is_some()
        };
        let back: &[u8] = b"\x7f";
        for ms in [0, 20, 499] {
            // Taken back, a letter more, a letter of two bytes, and with keys behind the picture.
            assert!(goes("[✔] a", &[b"a", back], ms, hint, b"", b"t"));
            assert!(!goes("[✔] a", &[b"a", back], ms, hint, b"", b"\r"));
            for next in [b"e".as_slice(), b"\r", b"1"] {
                assert!(goes("[✔] t", &[b"t", b"h"], ms, "[✔] th", b"", next));
                assert!(goes("[✔] t", &[b"th"], ms, "[✔] th", b"", next));
                assert!(goes("[✔] ç", &["çğ".as_bytes()], ms, "[✔] çğ", b"", next));
                assert!(goes(hint, &[b"t"], ms, "[✔] the", b"he", next));
                assert!(!goes("[✔] t", &[b"t", b"x"], ms, "[✔] th", b"", next));
                assert!(!goes("[✔] t", &[b"h\r"], ms, "[✔] tick", b"", next));
                assert!(!goes("[✔] t", &[b"\r"], ms, "[✔] th", b"", next));
            }
        }
        // Half a letter is none, and explains nothing.
        assert!(!goes("[✔] t", &["ç".as_bytes()], 0, "[✔] th", b"", b"e"));
        // What went long before is on the picture, and so is a paste.
        for (early, ms) in [(vec![b"t".as_slice(), b"h"], 500), (vec![&[b'h'; 33]], 0)] {
            assert!(!goes("[✔] t", &early, ms, "[✔] th", b"", b"e"));
        }
        let mut log = Sent::default();
        log.push(b"\x1b[Ba\x1bOB", 1);
        let ways = log.behind(log.end(), 1);
        let ways: Vec<_> = ways.iter().map(|w| w.as_deref().unwrap()).collect();
        let keys: [&[u8]; 4] = [b"", b"\x1bOB", b"a\x1bOB", b"\x1b[Ba\x1bOB"];
        assert_eq!(ways, keys);
        // Behind a long text there is one way alone.
        let at = log.end();
        for (more, ways) in [(64, 4), (1, 1)] {
            log.push(&vec![b'x'; more], 2);
            assert_eq!(log.behind(at, 1).len(), ways);
        }
    }

    #[test]
    fn what_nobody_understands_can_be_answered_at_that_very_picture_alone() {
        let log = RefCell::new(Sent::default());
        let unclear = |_: &Frame| Target::Exact;
        let mut r = InputReceipts::default();
        let n = r.issue(&at(5, (80, 20), 0, "?"), true, 1, unclear);
        r.accept(n.unwrap().unwrap(), 2);
        let receipt = r.current(3).unwrap();
        for (generation, size, may) in [
            (5, (80, 20), true),
            (6, (80, 20), false),
            (5, (80, 22), false),
        ] {
            let frame = at(generation, size, 0, "?");
            let moved = receipt
                .clone()
                .moved_to(&frame, unclear, claude_box, &log, b"y");
            assert_eq!(moved.is_some(), may);
        }
    }

    #[test]
    fn a_receipt_has_its_time_and_is_never_made_younger() {
        let mut r = InputReceipts::default();
        let frame = at(2, (80, 25), 0, CALM);
        assert!(r.current(99).is_err());
        assert_eq!(r.issue(&frame, true, 100, claude).unwrap(), Some(1));
        assert!(r.current(101).is_err());
        r.accept(1, 120);
        assert_eq!(r.issue(&frame, false, 399, claude).unwrap(), None);
        assert_eq!(r.issue(&frame, false, 400, claude).unwrap(), Some(2));
        assert!(r.current(1099).is_ok());
        assert!(r.current(1100).is_err());
        r.accept(2, 1101);
        assert!(r.current(1419).is_ok());
        assert!(r.current(1420).is_err());
        assert_eq!(r.issue(&frame, true, 1500, claude).unwrap(), Some(3));
        r.accept(3, 2520);
        assert!(r.current(2520).is_err());
    }

    #[test]
    fn a_key_that_lay_in_our_line_is_as_old_as_its_coming_and_only_where_nothing_was_asked() {
        let ask = asked("cat notes.txt", &[">Yes", "No"]);
        let seen = |text: &str| {
            let mut r = InputReceipts::default();
            r.issue(&at(2, (80, 25), 0, text), true, 100, claude)
                .unwrap();
            r.accept(1, 120);
            r
        };
        let calm = seen(CALM);
        assert!(calm.current(1500).is_err());
        assert!(calm.typed(None, 1500).is_err());
        assert!(calm.typed(Some(1000), 1500).is_ok());
        // Too late when it came, and too long in the line.
        assert!(calm.typed(Some(1100), 1100).is_err());
        assert!(calm.typed(Some(1000), 2999).is_ok());
        assert!(calm.typed(Some(1000), 3000).is_err());
        // It grows no younger on the way to the program.
        let receipt = calm.typed(Some(1000), 1500).unwrap();
        assert!(receipt.is_young(2999) && !receipt.is_young(3000));
        // Nothing was asked when it was typed, and now something is.
        let (log, now) = (RefCell::new(Sent::default()), at(3, (80, 25), 0, &ask));
        assert!(receipt
            .moved_to(&now, claude, claude_box, &log, b"1")
            .is_none());
        let asking = seen(&ask);
        assert!(asking.typed(Some(1000), 1099).is_ok());
        assert!(asking.typed(Some(1000), 1500).is_err());
        let mut refused = seen(CALM);
        refused.locked = true;
        assert!(refused.typed(Some(130), 140).is_err());
    }

    #[test]
    fn a_question_that_comes_is_told_from_one_that_stands() {
        let read = |text: &str| claude(&at(1, (80, 25), 0, text));
        let one = read(&asked("cat notes.txt", &[">Yes", "No"]));
        let typed = read(&asked("cat notes.txt", &[">Yes, and be quick", "No"]));
        let other = read(&asked("cat report.txt", &[">Yes", "No"]));
        let calm = read(CALM);
        for (before, now, new) in [
            (&calm, &calm, false),
            (&one, &calm, false),
            (&one, &one, false),
            (&one, &typed, false),
            (&Target::Exact, &Target::Exact, false),
            (&calm, &one, true),
            (&one, &other, true),
            (&calm, &Target::Exact, true),
            (&Target::Exact, &one, true),
            (&one, &Target::Exact, true),
        ] {
            assert_eq!(before.is_followed_by(now), new, "{before:?} {now:?}");
        }
    }

    #[test]
    fn behind_a_refusal_a_stop_key_goes_by_the_picture_before_it() {
        let ask = asked("cat notes.txt", &[">Yes", "No"]);
        let seen = |text: &str| {
            let mut r = InputReceipts::default();
            r.issue(&at(1, (80, 25), 0, text), true, 100, claude)
                .unwrap();
            r.accept(1, 120);
            r
        };
        let mut calm = seen(CALM);
        // Nothing was refused, so there is nothing to go behind.
        assert!(calm.stopping(Some(130), 140).is_err());
        calm.lock();
        assert!(calm.current(140).is_err() && calm.typed(Some(130), 140).is_err());
        assert!(calm.stopping(Some(130), 1200).is_ok());
        // The second letter of the line is refused too, and the key lies behind both.
        calm.lock();
        assert!(calm.stopping(Some(130), 1200).is_ok());
        // Without a time, too late when it came, and too long in the line.
        assert!(calm.stopping(None, 140).is_err());
        assert!(calm.stopping(Some(1100), 1100).is_err());
        assert!(calm.stopping(Some(130), 2129).is_ok());
        assert!(calm.stopping(Some(130), 2130).is_err());
        // Something is asked by now.
        let (log, now) = (RefCell::new(Sent::default()), at(3, (80, 25), 0, &ask));
        let receipt = calm.stopping(Some(130), 1200).unwrap();
        assert!(receipt
            .moved_to(&now, claude, claude_box, &log, b"\x03")
            .is_none());
        // Nobody sees the view any more, or the person has looked and goes on.
        calm.invalidate();
        assert!(calm.stopping(Some(130), 140).is_err());
        let mut resumed = seen(CALM);
        resumed.lock();
        resumed
            .issue(&at(2, (80, 25), 0, CALM), true, 200, claude)
            .unwrap();
        resumed.accept(2, 210);
        assert!(resumed.resume(2, 220));
        resumed.locked = true;
        assert!(resumed.stopping(Some(130), 230).is_err());
        // A letter was refused at a question. What was typed there is judged there.
        let mut asking = seen(&ask);
        asking.lock();
        assert!(asking.stopping(Some(130), 140).is_err());
        // The picture of a question was seen behind the first refusal: the older one does not count any more.
        let mut later = seen(CALM);
        later.lock();
        later
            .issue(&at(2, (80, 25), 0, &ask), true, 200, claude)
            .unwrap();
        assert!(later.stopping(Some(130), 205).is_ok());
        later.accept(2, 210);
        assert!(later.stopping(Some(130), 220).is_err());
        later.lock();
        assert!(later.stopping(Some(130), 220).is_err());
    }

    #[test]
    fn behind_a_refusal_only_the_newest_picture_opens_the_way() {
        let mut r = InputReceipts::default();
        for generation in [1, 2] {
            let frame = at(generation, (80, 25), 0, CALM);
            r.issue(&frame, true, 10, claude).unwrap();
        }
        r.locked = true;
        r.accept(2, 20);
        assert!(r.current(21).is_err());
        assert!(!r.resume(1, 22));
        assert!(!r.resume(2, 5000));
        assert!(r.resume(2, 23));
        assert!(r.current(24).is_ok());
        assert!(!r.resume(2, 25));
    }

    #[test]
    fn of_what_was_sent_the_last_part_is_known() {
        let mut log = Sent::default();
        log.push(b"abc", 1);
        let at = log.end();
        log.push(b"def", 1);
        assert_eq!(log.since(at).as_deref(), Some(b"def".as_slice()));
        assert_eq!(log.since(log.end()).as_deref(), Some(b"".as_slice()));
        assert_eq!(log.since(log.end() + 1), None);
        log.push(&[b'x'; Sent::KEPT], 1);
        assert_eq!(log.since(at), None);
        assert_eq!(log.since(at + 3).map(|b| b.len()), Some(Sent::KEPT));
    }
}
