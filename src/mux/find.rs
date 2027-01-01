//! `kovan find PIN`: a word in what lies above the screen of a pane. A program of its own that has no way to a pane: what
//! somebody looks for can stand in none, whatever the line cuts. It reads by the same request as a view, with the same looks
//! at the pin, and shows the lines of the moment in which it began.
use super::{
    inbox::clean_char,
    machines::{OwnWindow, Pin},
    paint::{plain, Frame, Screen},
    Mux,
};
use crate::i18n::{fill, Lang, Msg};
use crossterm::{
    cursor::{Hide, Show},
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEvent, KeyEventKind,
        KeyModifiers,
    },
    execute,
    terminal::{self, DisableLineWrap, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    io::{self, IsTerminal, Write},
    ops::Range,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use unicode_width::UnicodeWidthChar;

/// Lines of one request. tmux does nothing else while it answers one, so they are small and there is a pause between two.
const PART: i64 = 500;
/// Rows of one line that are searched as one. A longer line is cut there: each new part would make all of it anew.
const LONG: usize = 5000;
/// So long the keyboard waits for new lines, and new lines for the keyboard.
const TICK: Duration = Duration::from_millis(20);
/// Letters of the text to look for.
const MOST: usize = 200;

/// One row of the pane, painted, and whether the line goes on in the next one.
type Row = (String, bool);

/// Capital and small letters are the same, and so are the four letters i of Turkish: who types one of them means any. One
/// letter stays one letter, so that the place of a match is the same in both texts.
fn fold(letter: char) -> char {
    match letter {
        'I' | 'İ' | 'ı' => 'i',
        'ς' => 'σ',
        _ => {
            let mut small = letter.to_lowercase();
            match (small.next(), small.next()) {
                (Some(small), None) => small,
                _ => letter,
            }
        }
    }
}

/// The text of some rows. Rows of one line follow each other, and a line end stands between two lines.
#[derive(Default)]
struct Words {
    text: String,
    /// Where each row begins, and at last the end.
    starts: Vec<usize>,
}

impl Words {
    fn new(rows: &[Row], letter: impl Fn(char) -> char) -> Self {
        let mut words = Self::default();
        for (at, (row, on)) in rows.iter().enumerate() {
            words.starts.push(words.text.len());
            words.text.extend(plain(row).map(&letter));
            let next = rows.get(at + 1).filter(|_| *on);
            if !on {
                words.text.push('\n');
            } else if next
                .is_some_and(|(next, _)| plain(next).next().and_then(char::width) == Some(2))
                && words.text.ends_with(' ')
            {
                // A wide letter had no room any more and left one cell empty.
                words.text.pop();
            }
        }
        words.starts.push(words.text.len());
        words
    }

    /// The row in which this byte stands.
    fn row(&self, byte: usize) -> usize {
        self.starts[1..].partition_point(|end| *end <= byte)
    }

    /// The letters of row `at` that lie in `bytes`, counted from its first one.
    fn letters(&self, at: usize, bytes: &Range<usize>) -> Range<usize> {
        let (start, end) = (self.starts[at], self.starts[at + 1]);
        let count = |to: usize| self.text[start..to.clamp(start, end)].chars().count();
        count(bytes.start)..count(bytes.end)
    }
}

/// Rows that were read together. It ends with the end of a line, so no line lies in two.
struct Block {
    /// The number of the first row since the beginning of the pane.
    first: i64,
    rows: Vec<Row>,
    exact: Words,
    folded: Words,
    /// Where the text stands, in the words that were searched. Oldest first.
    hits: Vec<Range<usize>>,
}

/// What somebody looks for.
#[derive(Clone, Debug, Default, PartialEq)]
struct Wanted {
    text: String,
}

impl Wanted {
    fn exact(&self) -> bool {
        self.text.chars().any(char::is_uppercase)
    }
}

impl Block {
    fn new(first: i64, rows: Vec<Row>, wanted: &Wanted) -> Self {
        let mut block = Self {
            first,
            exact: Words::new(&rows, |letter| letter),
            folded: Words::new(&rows, fold),
            rows,
            hits: vec![],
        };
        block.search(wanted);
        block
    }

    fn words(&self, wanted: &Wanted) -> &Words {
        if wanted.exact() {
            &self.exact
        } else {
            &self.folded
        }
    }

    fn search(&mut self, wanted: &Wanted) {
        self.hits = if wanted.text.is_empty() {
            vec![]
        } else if wanted.exact() {
            hits(&self.exact.text, &wanted.text)
        } else {
            let small: String = wanted.text.chars().map(fold).collect();
            hits(&self.folded.text, &small)
        };
    }

    fn end(&self) -> i64 {
        self.first + self.rows.len() as i64
    }
}

fn hits(text: &str, wanted: &str) -> Vec<Range<usize>> {
    let found = text.match_indices(wanted);
    found.map(|(at, _)| at..at + wanted.len()).collect()
}

/// Everything that was read. The newest block comes first.
#[derive(Default)]
struct Lines {
    blocks: Vec<Block>,
}

/// One match: its block, and its place among the matches of that.
type Hit = (usize, usize);

impl Lines {
    /// Rows that stand right above everything that is here.
    fn add(&mut self, first: i64, mut rows: Vec<Row>, wanted: &Wanted) {
        // The beginning of a line that goes on in the block below belongs to that one.
        let whole = rows.iter().rposition(|(_, on)| !on).map_or(0, |at| at + 1);
        let end = first + rows.len() as i64;
        let tail = rows.split_off(whole);
        match self.blocks.pop() {
            Some(last) if last.first == end && !tail.is_empty() && last.rows.len() < LONG => {
                let start = end - tail.len() as i64;
                let all = tail.into_iter().chain(last.rows).collect();
                self.blocks.push(Block::new(start, all, wanted));
            }
            last => {
                self.blocks.extend(last);
                rows.extend(tail);
            }
        }
        if !rows.is_empty() {
            self.blocks.push(Block::new(first, rows, wanted));
        }
    }

    fn search(&mut self, wanted: &Wanted) {
        for block in &mut self.blocks {
            block.search(wanted);
        }
    }

    /// The first row, and the one behind the last.
    fn ends(&self) -> Range<i64> {
        match (self.blocks.last(), self.blocks.first()) {
            (Some(oldest), Some(newest)) => oldest.first..newest.end(),
            _ => 0..0,
        }
    }

    fn block(&self, row: i64) -> Option<(usize, usize)> {
        let at = self.blocks.partition_point(|block| block.first > row);
        let block = self.blocks.get(at).filter(|block| row < block.end())?;
        Some((at, (row - block.first) as usize))
    }

    fn count(&self) -> usize {
        self.blocks.iter().map(|block| block.hits.len()).sum()
    }

    /// Which one of all it is, counted from the newest: that number stays while older ones are still read.
    fn number(&self, (block, at): Hit) -> usize {
        let newer: usize = self.blocks[..block].iter().map(|b| b.hits.len()).sum();
        newer + self.blocks[block].hits.len() - at
    }

    fn row_of(&self, (block, at): Hit, wanted: &Wanted) -> i64 {
        let block = &self.blocks[block];
        block.first + block.words(wanted).row(block.hits[at].start) as i64
    }

    // Block boundaries and the number of newer matches can change on refresh.
    // Keep the byte offset in the same searched row, even for a wrapped match.
    fn position(&self, hit: Hit, wanted: &Wanted) -> (i64, usize) {
        let row = self.row_of(hit, wanted);
        let block = &self.blocks[hit.0];
        let start = block.words(wanted).starts[(row - block.first) as usize];
        (row, block.hits[hit.1].start - start)
    }

    fn at_position(&self, (row, offset): (i64, usize), wanted: &Wanted) -> Option<Hit> {
        let (index, inner) = self.block(row)?;
        let block = &self.blocks[index];
        let starts = &block.words(wanted).starts;
        let at = starts[inner] + offset;
        if at >= starts[inner + 1] {
            return None;
        }
        let found = block.hits.binary_search_by_key(&at, |hit| hit.start).ok()?;
        Some((index, found))
    }

    fn newest(&self) -> Option<Hit> {
        let block = self.blocks.iter().position(|b| !b.hits.is_empty())?;
        Some((block, self.blocks[block].hits.len() - 1))
    }

    fn older(&self, (block, at): Hit) -> Option<Hit> {
        if at > 0 {
            return Some((block, at - 1));
        }
        let rest = self.blocks.iter().enumerate().skip(block + 1);
        let mut rest = rest.filter(|(_, b)| !b.hits.is_empty());
        rest.next().map(|(at, b)| (at, b.hits.len() - 1))
    }

    fn newer(&self, (block, at): Hit) -> Option<Hit> {
        if at + 1 < self.blocks[block].hits.len() {
            return Some((block, at + 1));
        }
        let mut rest = self.blocks[..block].iter().enumerate().rev();
        rest.find(|(_, b)| !b.hits.is_empty())
            .map(|(at, _)| (at, 0))
    }

    /// The matches in one row: which letters, and whether it is the one that is shown.
    fn marks(&self, row: i64, shown: Option<Hit>, wanted: &Wanted) -> Vec<(Range<usize>, bool)> {
        let Some((at, inner)) = self.block(row) else {
            return vec![];
        };
        let (block, words) = (&self.blocks[at], self.blocks[at].words(wanted));
        let (start, end) = (words.starts[inner], words.starts[inner + 1]);
        let first = block.hits.partition_point(|hit| hit.end <= start);
        let here = block.hits.iter().enumerate().skip(first);
        here.take_while(|(_, hit)| hit.start < end)
            .map(|(n, hit)| (words.letters(inner, hit), shown == Some((at, n))))
            .filter(|(letters, _)| !letters.is_empty())
            .collect()
    }
}

/// What the reader has to tell.
enum News {
    /// Columns of the pane, and whether its program keeps its own lines.
    Pane(usize, bool),
    Rows(i64, Vec<Row>),
    /// Everything was read, or why not.
    End(Option<String>),
}

/// How many lines have ever gone up out of the screen: line N of tmux is number `gone + N` for good.
fn gone(frame: &Frame) -> i64 {
    let lengths = frame.lengths;
    lengths.added.map_or(lengths.above as i64, i64::from)
}

fn read(pane: &OwnWindow, tell: &Sender<News>) -> io::Result<()> {
    let no_one = |_| io::Error::from(io::ErrorKind::Interrupted);
    let frame = pane.look(None)?;
    tell.send(News::Pane(frame.size().0, frame.other_screen))
        .map_err(no_one)?;
    let mut rows = frame.painted();
    while rows.last().is_some_and(|(row, on)| row.is_empty() && !on) {
        rows.pop();
    }
    let mut next = gone(&frame);
    tell.send(News::Rows(next, rows)).map_err(no_one)?;
    if frame.other_screen {
        return Ok(());
    }
    let (mut now, mut above) = (next, frame.lengths.above as i64);
    let mut idle = 0;
    while next > now - above {
        let start = Instant::now();
        let first = (next - PART).max(now - above);
        let frame = pane.look(Some(((first - now) as isize, (next - 1 - now) as isize)))?;
        // The pane writes on, and the same numbers mean later lines by then.
        let later = gone(&frame) - now;
        (now, above) = (now + later, frame.lengths.above as i64);
        if frame.other_screen {
            return Err(io::Error::other("another program has the screen now"));
        }
        let mut rows = frame.painted();
        let first = first + later;
        if first >= next || rows.is_empty() {
            idle += 1;
            if idle > 50 {
                return Err(io::Error::other(
                    "the pane writes more quickly than KOVAN reads",
                ));
            }
            continue;
        }
        idle = 0;
        rows.truncate((next - first) as usize);
        if first + (rows.len() as i64) < next {
            return Err(io::Error::other("the lines above were cleared meanwhile"));
        }
        next = first;
        tell.send(News::Rows(first, rows)).map_err(no_one)?;
        // Everybody else who asks this server gets as much time as this did.
        thread::sleep(start.elapsed().min(TICK) / 2);
    }
    Ok(())
}

/// Reads in a thread of its own: a server that stands still must not keep Escape from ending this.
fn begin(mux: &Mux, pin: &Pin, how: (bool, bool), stopping: &Arc<AtomicBool>) -> Receiver<News> {
    let (tell, news) = channel();
    let (mux, pin, stopping) = (mux.clone(), pin.clone(), Arc::clone(stopping));
    thread::spawn(move || {
        let done = OwnWindow::with(&mux, &pin, how, stopping, |pane| read(pane, &tell));
        let _ = tell.send(News::End(done.err().map(|error| error.to_string())));
    });
    news
}

/// Hours and minutes on the clock of this computer.
fn clock() -> String {
    let mut time = clock_exact();
    time.truncate(5);
    time
}

/// With the seconds, for the time of a look.
pub(super) fn clock_exact() -> String {
    let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    let now = now.as_secs() as libc::time_t;
    // SAFETY: the record holds only numbers and a pointer; all zeros is a value of it.
    let mut parts: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both point to values of this function, for the time of the call.
    if unsafe { libc::localtime_r(&now, &mut parts) }.is_null() {
        return String::new();
    }
    format!(
        "{:02}:{:02}:{:02}",
        parts.tm_hour, parts.tm_min, parts.tm_sec
    )
}

/// 31204 as 31,204 or 31.204.
fn thousands(number: usize, lang: Lang) -> String {
    let digits = number.to_string();
    let mark = if lang == Lang::Tr { '.' } else { ',' };
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(mark);
        }
        text.push(digit);
    }
    text
}

fn cells(text: &str) -> usize {
    text.chars().filter_map(char::width).sum()
}

#[derive(Debug, PartialEq)]
enum Deed {
    Stay,
    Again,
    Leave,
}

struct Page {
    lines: Lines,
    wanted: Wanted,
    shown: Option<Hit>,
    restoring: Option<(i64, usize)>,
    /// The first row on the screen. None: the end.
    top: Option<i64>,
    /// Rows for lines.
    height: usize,
    wide: usize,
    own_lines: bool,
    reading: bool,
    fault: Option<String>,
    began: String,
    lang: Lang,
}

impl Page {
    fn new(lang: Lang) -> Self {
        Self {
            lines: Lines::default(),
            wanted: Wanted::default(),
            shown: None,
            restoring: None,
            top: None,
            height: 1,
            wide: 0,
            own_lines: false,
            reading: true,
            fault: None,
            began: clock(),
            lang,
        }
    }

    fn refresh(&mut self) {
        let top = self.first();
        let restoring = self
            .shown
            .map(|hit| self.lines.position(hit, &self.wanted))
            .or(self.restoring);
        *self = Self {
            top: Some(top),
            restoring,
            height: self.height,
            wanted: std::mem::take(&mut self.wanted),
            ..Self::new(self.lang)
        };
    }

    fn hear(&mut self, news: News) {
        match news {
            News::Pane(wide, own_lines) => (self.wide, self.own_lines) = (wide, own_lines),
            News::Rows(first, rows) => {
                // The last block can grow: a match in it gets another place there.
                let number = self.shown.map(|hit| self.lines.number(hit));
                self.lines.add(first, rows, &self.wanted);
                if let Some(saved) = self.restoring {
                    self.shown = self.lines.at_position(saved, &self.wanted);
                    if self.shown.is_some() {
                        self.restoring = None;
                    }
                    return;
                }
                match number {
                    Some(number) => self.shown = self.numbered(number),
                    None => self.show(self.lines.newest()),
                }
            }
            News::End(fault) => {
                if self.restoring.take().is_some() {
                    self.shown = self.lines.newest();
                }
                (self.reading, self.fault) = (false, fault);
            }
        }
    }

    fn numbered(&self, number: usize) -> Option<Hit> {
        let mut left = number;
        for (at, block) in self.lines.blocks.iter().enumerate() {
            if left <= block.hits.len() {
                return Some((at, block.hits.len() - left));
            }
            left -= block.hits.len();
        }
        None
    }

    /// The first row on the screen.
    fn first(&self) -> i64 {
        let ends = self.lines.ends();
        let last = (ends.end - self.height as i64).max(ends.start);
        self.top.map_or(last, |top| top.clamp(ends.start, last))
    }

    /// Up is negative.
    fn scroll(&mut self, rows: i64) {
        let ends = self.lines.ends();
        let last = (ends.end - self.height as i64).max(ends.start);
        let top = self.first().saturating_add(rows).max(ends.start);
        self.top = (top < last).then_some(top);
    }

    fn show(&mut self, hit: Option<Hit>) {
        let Some(hit) = hit else { return };
        self.shown = Some(hit);
        let row = self.lines.row_of(hit, &self.wanted);
        let first = self.first();
        if !(first..first + self.height as i64).contains(&row) {
            self.top = Some(row - self.height as i64 / 3);
            self.scroll(0);
        }
    }

    fn look_for(&mut self, text: String) {
        self.restoring = None;
        self.wanted = Wanted { text };
        self.lines.search(&self.wanted);
        self.shown = None;
        self.show(self.lines.newest());
    }

    /// Of a paste the first line that has something in it.
    fn pasted(&mut self, text: &str) {
        let mut lines = text.split(['\r', '\n']);
        self.typed(lines.find(|line| !line.trim().is_empty()).unwrap_or(""));
    }

    fn typed(&mut self, text: &str) {
        let mut wanted = self.wanted.text.clone();
        let room = MOST.saturating_sub(wanted.chars().count());
        let letters = text.chars();
        wanted.extend(letters.filter(|c| clean_char(*c) == *c).take(room));
        if wanted != self.wanted.text {
            self.look_for(wanted);
        }
    }

    fn key(&mut self, key: KeyEvent) -> Deed {
        use KeyCode::*;
        if key.kind == KeyEventKind::Release {
            return Deed::Stay;
        }
        let page = (self.height as i64 - 1).max(1);
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                Char('c') => return Deed::Leave,
                Char('r') => return Deed::Again,
                Char('n') => self.show(self.shown.and_then(|hit| self.lines.newer(hit))),
                Char('p') => self.show(self.shown.and_then(|hit| self.lines.older(hit))),
                Char('u') => self.look_for(String::new()),
                _ => {}
            }
            return Deed::Stay;
        }
        if key.modifiers.contains(KeyModifiers::ALT) {
            return Deed::Stay;
        }
        match key.code {
            Esc => return Deed::Leave,
            Enter if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.show(self.shown.and_then(|hit| self.lines.newer(hit)))
            }
            Enter => self.show(self.shown.and_then(|hit| self.lines.older(hit))),
            Up => self.scroll(-1),
            Down => self.scroll(1),
            PageUp => self.scroll(-page),
            PageDown => self.scroll(page),
            Home => self.scroll(i64::MIN / 2),
            End => self.top = None,
            Backspace => {
                let mut text = self.wanted.text.clone();
                if text.pop().is_some() {
                    self.look_for(text);
                }
            }
            Char(letter) => self.typed(letter.encode_utf8(&mut [0; 4])),
            _ => {}
        }
        Deed::Stay
    }

    /// The last row, and the column of the cursor in it. The field comes first, and what has no room is left out.
    fn bar(&self, width: usize) -> (String, usize) {
        let t = |msg: Msg| msg.text(self.lang);
        let count = self.lines.count();
        let found = match self.shown {
            _ if self.wanted.text.is_empty() => String::new(),
            Some(hit) => {
                let more = if self.reading { "+" } else { "" };
                let number = thousands(self.lines.number(hit), self.lang);
                format!("{number} / {}{more}", thousands(count, self.lang))
            }
            None if self.reading => "…".into(),
            None => t(Msg::FindNone).into(),
        };
        let ends = self.lines.ends();
        let rows = thousands((ends.end - ends.start) as usize, self.lang);
        let state = match &self.fault {
            Some(fault) => fault.clone(),
            None if self.own_lines => t(Msg::FindOwn).into(),
            None if self.reading => fill(t(Msg::FindReading), &[&rows]),
            None => fill(t(Msg::FindLines), &[&rows, &self.began]),
        };
        let label = format!(" {} ", t(Msg::FindLabel));
        let mut bar = label.clone();
        // The end of a long text is what somebody types at.
        let room = width
            .saturating_sub(cells(&label) + cells(&found) + 4)
            .max(1);
        let mut field: Vec<char> = self.wanted.text.chars().collect();
        while cells(&field.iter().collect::<String>()) > room {
            field.remove(0);
        }
        bar.extend(field);
        let cursor = cells(&bar);
        bar.push(' ');
        for part in [found, state, t(Msg::FindKeys).into()] {
            if !part.is_empty() && cells(&bar) + cells(&part) + 3 <= width {
                bar += "  ";
                bar += &part;
            }
        }
        bar += &" ".repeat(width.saturating_sub(cells(&bar)));
        (bar, cursor)
    }

    fn draw(&self, screen: &mut Screen, out: &mut impl Write, size: (u16, u16)) -> io::Result<()> {
        let first = self.first();
        let rows = (first..first + self.height as i64)
            .map_while(|row| {
                let (at, inner) = self.lines.block(row)?;
                let (text, on) = &self.lines.blocks[at].rows[inner];
                Some((
                    text.as_str(),
                    *on,
                    self.lines.marks(row, self.shown, &self.wanted),
                ))
            })
            .collect();
        screen.page(out, rows, self.wide, self.bar(size.0.into()), size)
    }
}

/// The wheel comes as arrow keys here. Our terminal gets its own way back.
const WHEEL: (&str, &str) = ("\x1b[?1007s\x1b[?1007h", "\x1b[?1007l\x1b[?1007r");

struct Reset;
impl Drop for Reset {
    fn drop(&mut self) {
        let mut out = io::stdout();
        let _ = write!(out, "{}\x1b[?7h\x1b[0m", WHEEL.1);
        let _ = execute!(out, DisableBracketedPaste, Show, LeaveAlternateScreen);
        // What was typed for this page is for nobody else.
        let _ = rustix::termios::tcflush(io::stdin(), rustix::termios::QueueSelector::IFlush);
        let _ = terminal::disable_raw_mode();
    }
}

pub(super) fn run(mux: &Mux, args: &[&str]) -> io::Result<()> {
    let (pin, how) = match args {
        [pin] => (pin, (false, false)),
        [pin, "--follow-pane"] => (pin, (true, false)),
        [pin, "--operator"] => (pin, (false, true)),
        [pin, "--follow-pane", "--operator"] | [pin, "--operator", "--follow-pane"] => {
            (pin, (true, true))
        }
        _ => {
            return Err(io::Error::other(
                "use kovan find PIN [--follow-pane] [--operator]",
            ))
        }
    };
    let pin = Pin::parse(pin)?;
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other("kovan find needs a terminal"));
    }
    let stopping = Arc::new(AtomicBool::new(false));
    // Before the page: whoever names a wrong pane reads why in the terminal.
    OwnWindow::with(mux, &pin, how, Arc::clone(&stopping), |pane| pane.check())?;
    // Not SIGHUP: with the terminal gone there is nothing to put right, and the system ends this at once.
    use signal_hook::consts::{SIGINT, SIGQUIT, SIGTERM};
    for signal in [SIGTERM, SIGINT, SIGQUIT] {
        signal_hook::flag::register(signal, Arc::clone(&stopping))?;
    }
    crate::raw::on()?;
    let _reset = Reset;
    let mut out = io::stdout();
    execute!(
        out,
        EnterAlternateScreen,
        DisableLineWrap,
        EnableBracketedPaste,
        Hide
    )?;
    write!(out, "{}", WHEEL.0)?;
    let (mut page, mut screen) = (Page::new(Lang::from_env()), Screen::default());
    let mut news = Some(begin(mux, &pin, how, &stopping));
    let mut dirty = true;
    while !stopping.load(Ordering::Relaxed) {
        let size = terminal::size()?;
        page.height = usize::from(size.1).saturating_sub(1).max(1);
        if std::mem::take(&mut dirty) {
            page.draw(&mut screen, &mut out, size)?;
        }
        // Several keys and several parts at once make one picture.
        let mut wait = if news.is_some() { TICK } else { 10 * TICK };
        while event::poll(wait)? {
            wait = Duration::ZERO;
            dirty = true;
            let deed = match event::read()? {
                Event::Key(key) => page.key(key),
                Event::Paste(text) => {
                    page.pasted(&text);
                    Deed::Stay
                }
                _ => Deed::Stay,
            };
            match deed {
                Deed::Stay => {}
                Deed::Leave => return Ok(()),
                Deed::Again => {
                    page.refresh();
                    news = Some(begin(mux, &pin, how, &stopping));
                }
            }
        }
        while let Some(from) = &news {
            match from.try_recv() {
                Ok(some) => {
                    dirty = true;
                    page.hear(some);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => news = None,
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &[&str]) -> Vec<Row> {
        // `>` at the end: it goes on in the next one.
        let row = |text: &&str| match text.strip_suffix('>') {
            Some(text) => (format!("\x1b[0m{text}"), true),
            None => (format!("\x1b[0m{text}"), false),
        };
        text.iter().map(row).collect()
    }

    fn page(text: &[&str], height: usize) -> Page {
        let mut page = Page::new(Lang::En);
        page.height = height;
        page.wide = 80;
        page.hear(News::Rows(100, rows(text)));
        page
    }

    fn press(page: &mut Page, code: KeyCode) -> Deed {
        page.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn seen(page: &Page) -> Vec<String> {
        let first = page.first();
        let row = |row| {
            let (at, inner) = page.lines.block(row)?;
            Some(plain(&page.lines.blocks[at].rows[inner].0).collect())
        };
        (first..first + page.height as i64).map_while(row).collect()
    }

    #[test]
    fn greek_final_sigma_matches_without_case_only() {
        let mut page = page(&["ΚΟΣΜΟΣ", "κοσμος"], 3);
        page.typed("κοσμος");
        assert_eq!(page.lines.count(), 2);
        page.look_for("ΚΟΣΜΟΣ".into());
        assert_eq!(page.lines.count(), 1);
    }

    #[test]
    fn paste_honours_carriage_return_line_endings() {
        for end in ["\r", "\n", "\r\n"] {
            let mut page = page(&["first"], 3);
            page.pasted(&format!("{end} {end}first{end}second"));
            assert_eq!(page.wanted.text, "first");
            assert_eq!(page.lines.count(), 1);
        }
    }

    #[test]
    fn refresh_keeps_the_older_match_when_newer_rows_arrive_first() {
        let mut p = page(&["error one", "a", "b", "c", "error two", "d", "e", "f"], 3);
        p.typed("error");
        press(&mut p, KeyCode::Enter);
        assert_eq!(p.first(), 100);
        p.refresh();
        p.hear(News::Rows(
            104,
            rows(&["error two", "d", "e", "f", "error three"]),
        ));
        p.hear(News::Rows(100, rows(&["error one", "a", "b", "c"])));
        assert_eq!(seen(&p), ["error one", "a", "b"]);
        assert_eq!(p.lines.position(p.shown.unwrap(), &p.wanted), (100, 0));
        p.refresh();
        p.typed(" two");
        p.hear(News::Rows(104, rows(&["error two", "d", "e", "f"])));
        assert_eq!(p.lines.count(), 1);
        assert!(p.shown.is_some());
    }

    #[test]
    fn the_newest_comes_first_and_enter_goes_up() {
        let mut page = page(&["error one", "a", "b", "c", "Error two", "d", "e", "f"], 3);
        assert_eq!(seen(&page), ["d", "e", "f"]);
        page.typed("error");
        assert_eq!(page.lines.count(), 2);
        assert_eq!(page.shown.map(|hit| page.lines.number(hit)), Some(1));
        assert!(seen(&page).contains(&"Error two".into()));
        press(&mut page, KeyCode::Enter);
        assert_eq!(page.shown.map(|hit| page.lines.number(hit)), Some(2));
        assert_eq!(seen(&page)[0], "error one");
        // There is no older one: it stays.
        press(&mut page, KeyCode::Enter);
        assert_eq!(page.shown.map(|hit| page.lines.number(hit)), Some(2));
        page.key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL));
        assert_eq!(page.shown.map(|hit| page.lines.number(hit)), Some(1));
        // A capital letter means just that.
        page.look_for("Error".into());
        assert_eq!(page.lines.count(), 1);
    }

    #[test]
    fn older_lines_come_while_somebody_looks_and_nothing_moves() {
        let mut page = page(&["x new", "a", "b", "c", "d", "e"], 3);
        page.typed("x");
        let before = (seen(&page), page.bar(80).0);
        assert!(before.1.contains("1 / 1+"), "{before:?}");
        page.hear(News::Rows(97, rows(&["x old", "y", "z"])));
        assert_eq!(seen(&page), before.0);
        assert!(page.bar(80).0.contains("1 / 2+"), "{}", page.bar(80).0);
        press(&mut page, KeyCode::Enter);
        assert_eq!(seen(&page)[0], "x old");
        page.hear(News::End(None));
        let bar = page.bar(80).0;
        assert!(bar.contains("2 / 2 ") && bar.contains("9 lines"), "{bar}");
    }

    #[test]
    fn a_line_over_several_rows_and_parts_is_one() {
        let mut page = page(&["fgh>", "ij", "end"], 10);
        page.typed("defghi");
        assert_eq!(page.lines.count(), 0);
        page.hear(News::Rows(98, rows(&["top", "abcde>"])));
        assert_eq!(page.lines.count(), 1);
        let hit = page.shown.expect("found when the rest of the line came");
        assert_eq!(page.lines.row_of(hit, &page.wanted), 99);
        let marks = |row| page.lines.marks(row, page.shown, &page.wanted);
        assert_eq!(marks(98), []);
        assert_eq!(marks(99), [(3..5, true)]);
        assert_eq!(marks(100), [(0..3, true)]);
        assert_eq!(marks(101), [(0..1, true)]);
        // Nothing goes over the end of a line.
        page.look_for("ijend".into());
        assert_eq!(page.lines.count(), 0);
        assert_eq!(page.lines.ends(), 98..103);
    }

    #[test]
    fn a_line_that_is_longer_than_a_part_stays_whole() {
        let mut page = page(&["c"], 10);
        page.hear(News::Rows(99, rows(&["b>"])));
        page.hear(News::Rows(98, rows(&["a>"])));
        page.typed("abc");
        assert_eq!((page.lines.count(), page.lines.ends()), (1, 98..101));
    }

    /// A file without a line end, for one. All its rows stay, and no block grows without a bound.
    #[test]
    fn a_line_without_an_end_is_cut_into_blocks() {
        let part: Vec<Row> = vec![("\x1b[0mab".into(), true); PART as usize];
        let mut page = Page::new(Lang::En);
        page.typed("ba");
        let (mut first, parts) = (1_000_000, 40);
        for _ in 0..parts {
            first -= PART;
            page.hear(News::Rows(first, part.clone()));
        }
        let rows = parts * PART as usize;
        assert_eq!(page.lines.ends(), first..1_000_000);
        let largest = page.lines.blocks.iter().map(|block| block.rows.len()).max();
        assert!(largest < Some(LONG + PART as usize), "{largest:?}");
        // Between two rows each time, but not where the line was cut.
        assert_eq!(page.lines.count(), rows - page.lines.blocks.len());
    }

    #[test]
    fn letters_of_all_kinds_are_found_where_they_stand() {
        let mut page = page(&["ŞİŞLİ ığdır", "漢字 e\u{301}t", "a漢 >", "字b"], 10);
        for (text, count, marks) in [
            ("şişli", 1, (100, vec![(0..5, true)])),
            ("IĞDIR", 0, (100, vec![])),
            ("iğdir", 1, (100, vec![(6..11, true)])),
            ("字", 2, (103, vec![(0..1, true)])),
            ("漢字b", 1, (102, vec![(1..2, true)])),
            ("t", 1, (101, vec![(5..6, true)])),
        ] {
            page.look_for(text.into());
            assert_eq!(page.lines.count(), count, "{text}");
            assert_eq!(
                page.lines.marks(marks.0, page.shown, &page.wanted),
                marks.1,
                "{text}"
            );
        }
    }

    #[test]
    fn what_is_typed_and_pasted_is_text_and_nothing_else() {
        let mut page = page(&["one two"], 4);
        page.pasted("\n\n  one\x1b[31m\u{202e} two\nrm -rf\n");
        assert_eq!(page.wanted.text, "  one[31m two");
        page.look_for(String::new());
        page.typed(&"y".repeat(500));
        assert_eq!(page.wanted.text.len(), MOST);
        // A blank is a letter like the others.
        page.look_for(String::new());
        for letter in "one t".chars() {
            press(&mut page, KeyCode::Char(letter));
        }
        assert_eq!(
            (page.wanted.text.as_str(), page.lines.count()),
            ("one t", 1)
        );
        // Keys with Alt or Ctrl write nothing.
        page.look_for("a".into());
        for modifier in [KeyModifiers::ALT, KeyModifiers::CONTROL] {
            page.key(KeyEvent::new(KeyCode::Char('x'), modifier));
        }
        assert_eq!(page.wanted.text, "a");
        press(&mut page, KeyCode::Backspace);
        assert_eq!(press(&mut page, KeyCode::Backspace), Deed::Stay);
        assert_eq!(press(&mut page, KeyCode::Esc), Deed::Leave);
    }

    #[test]
    fn moving_ends_at_the_ends() {
        let text: Vec<String> = (0..20).map(|n| n.to_string()).collect();
        let text: Vec<&str> = text.iter().map(String::as_str).collect();
        let mut page = page(&text, 5);
        for (key, first) in [
            (KeyCode::Up, "14"),
            (KeyCode::PageUp, "10"),
            (KeyCode::Home, "0"),
            (KeyCode::Up, "0"),
            (KeyCode::PageDown, "4"),
            (KeyCode::End, "15"),
            (KeyCode::Down, "15"),
        ] {
            press(&mut page, key);
            assert_eq!(seen(&page)[0], first, "{key:?}");
        }
        // Few lines, or none at all.
        page.height = 50;
        press(&mut page, KeyCode::PageUp);
        assert_eq!(seen(&page).len(), 20);
        let mut empty = Page::new(Lang::Tr);
        for key in [KeyCode::Home, KeyCode::PageUp, KeyCode::Enter, KeyCode::End] {
            press(&mut empty, key);
        }
        empty.typed("x");
        assert!(seen(&empty).is_empty());
    }

    #[test]
    fn the_bar_fits_and_the_field_comes_first() {
        let mut page = page(&["one"], 4);
        page.hear(News::End(None));
        page.typed("漢字 one and a long text that has no room in a narrow terminal");
        for lang in [Lang::En, Lang::Tr] {
            page.lang = lang;
            for width in 1..200 {
                let (bar, cursor) = page.bar(width);
                assert!(width < 12 || cells(&bar) <= width, "{width}: {bar:?}");
                assert!(width < 12 || cursor < width, "{width}: {cursor}");
            }
        }
        assert_eq!(thousands(31204, Lang::En), "31,204");
        assert_eq!(thousands(1234567, Lang::Tr), "1.234.567");
        assert_eq!(
            (thousands(0, Lang::En), thousands(999, Lang::En)),
            ("0".into(), "999".into())
        );
    }
}
