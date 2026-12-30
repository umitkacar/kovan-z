//! The picture of a pane, painted on our own terminal.
//! Nothing that tmux captured goes out as it came in: colours and attributes are read as numbers
//! and written anew, and every other control sequence is dropped.
use super::{inbox::clean_char, past::Lengths, typed::QUESTION};
use std::{
    io::{self, Write},
    sync::atomic::{AtomicBool, Ordering},
};
use unicode_width::UnicodeWidthChar;

/// What the program in the pane asked of its terminal, and the private mode that asks the same of ours.
/// The first one is the paste mode: a batch of keys is only sent under the mode it was typed in.
const MODES: [(&str, u16); 7] = [
    ("bracket_paste_flag", 2004),
    ("keypad_cursor_flag", 1),
    ("mouse_standard_flag", 1000),
    ("mouse_button_flag", 1002),
    ("mouse_all_flag", 1003),
    ("mouse_utf8_flag", 1005),
    ("mouse_sgr_flag", 1006),
];
const FIRST_MOUSE: usize = 2;
/// Whether our terminal was asked for a cursor of another shape.
static SHAPED: AtomicBool = AtomicBool::new(false);

/// The number in `ESC [ n SP q`. 0 is the cursor that a person has chosen for the terminal. An older tmux says no name.
fn shape(name: &str, blinks: &str) -> u8 {
    let steady = match name {
        "block" => 2,
        "underline" => 4,
        "bar" => 6,
        _ => return 0,
    };
    steady - u8::from(blinks == "1")
}

/// One look at a pane.
#[derive(PartialEq)]
pub(super) struct Frame {
    /// The output counter collected in the same tmux request as this picture.
    /// Present only when the receiver checks frame receipts before forwarding input.
    pub(super) generation: Option<u64>,
    /// How many bytes had gone to the program when this was asked for, by the count of `machines::fresh`.
    pub(super) sent: u64,
    cursor: (usize, usize),
    visible: bool,
    shape: u8,
    /// How many lines the pane holds, and whether a program has the other screen, which keeps none.
    pub lengths: Lengths,
    pub other_screen: bool,
    /// How many columns the pane has, the size of its window, and how many panes are in that.
    wide: usize,
    window: (usize, usize),
    pub panes: usize,
    /// How many of them are somebody else's: neither this one nor KOVAN's own sidebar.
    pub others: usize,
    modes: [bool; MODES.len()],
    text: String,
    /// Of each line of `text` whether it goes on in the next one. Empty when tmux does not say it.
    goes_on: Vec<bool>,
    /// The program is in the middle of a picture: it has said `ESC [ ? 2026 h`, and not yet that it is done.
    pub half: bool,
}

impl Frame {
    pub(super) fn captured_text(&self) -> &str {
        &self.text
    }

    pub(super) fn cursor_row(&self) -> usize {
        self.cursor.1
    }

    /// The words that `parse` reads, for one `display-message`.
    pub(super) fn format() -> String {
        let modes: Vec<_> = MODES[1..]
            .iter()
            .map(|(name, _)| format!("#{{?{name},1,0}}"))
            .collect();
        format!(
            "#{{cursor_x}} #{{cursor_y}} #{{?cursor_flag,1,0}} #{{cursor_shape}} #{{cursor_blinking}} \
             #{{history_size}} #{{pane_height}} \
             #{{history_added}} #{{?alternate_on,1,0}} \
             #{{pane_width}} #{{window_width}} #{{window_height}} #{{window_panes}} #{{P:#{{?@kovan-sidebar,,x}}}} #{{{}}} {} #{{?synchronized_output_flag,1,0}}",
            MODES[0].0,
            modes.join(" ")
        )
    }

    /// The line of `format`, then the text of `capture-pane -e -N`. `marked`: with `-F`, letters stand before each line.
    pub(super) fn parse(reply: &str, marked: bool) -> io::Result<Self> {
        let bad = || io::Error::other("unexpected answer about the pane");
        let (line, text) = reply.split_once('\n').ok_or_else(bad)?;
        let words: Vec<_> = line.split(' ').collect();
        let (words, flags) = words.split_at_checked(14).ok_or_else(bad)?;
        let [x, y, visible, name, blinks, above, screen, added, other, wide, columns, rows, panes, each] =
            words
        else {
            return Err(bad());
        };
        // One x for each pane but the sidebar, and one of them is this pane.
        let others = each.len().checked_sub(1).ok_or_else(bad)?;
        if each.bytes().any(|b| b != b'x') {
            return Err(bad());
        }
        let number = |word: &str| word.parse().map_err(|_| bad());
        let flag = |word: &str| match word {
            "1" => Ok(true),
            "0" => Ok(false),
            _ => Err(bad()),
        };
        // The last word is no mode that our terminal is asked for.
        let (flags, half) = flags.split_at_checked(MODES.len()).ok_or_else(bad)?;
        let half = match half {
            [] => false,
            [word] => flag(word)?,
            _ => return Err(bad()),
        };
        let modes: Vec<_> = flags.iter().map(|w| flag(w)).collect::<Result<_, _>>()?;
        let (mut plain, mut goes_on) = (String::new(), vec![]);
        for line in text.lines().filter(|_| marked) {
            let (letters, line) = line.split_once(' ').ok_or_else(bad)?;
            if !letters.bytes().all(|b| b.is_ascii_uppercase() || b == b'-') {
                return Err(bad());
            }
            goes_on.push(letters.contains('W'));
            plain.push_str(line);
            plain.push('\n');
        }
        Ok(Self {
            generation: None,
            sent: 0,
            cursor: (number(x)?, number(y)?),
            visible: flag(visible)?,
            shape: shape(name, blinks),
            lengths: Lengths {
                above: number(above)?,
                screen: number(screen)?,
                added: added.parse().ok(),
            },
            other_screen: flag(other)?,
            wide: number(wide)?,
            window: (number(columns)?, number(rows)?),
            panes: number(panes)?,
            others,
            modes: modes.try_into().map_err(|_| bad())?,
            text: if marked { plain } else { text.to_owned() },
            goes_on,
            half,
        })
    }

    /// Columns and rows of the pane.
    pub(super) fn size(&self) -> (usize, usize) {
        (self.wide, self.lengths.screen)
    }

    /// The size that the window needs for a pane of this size. What stands beside the pane now keeps its columns: a sidebar
    /// and the line between them. Above or below it stands a title at most.
    pub(super) fn window_for(&self, (columns, rows): (u16, u16)) -> Option<(usize, usize)> {
        let beside = self.window.0.checked_sub(self.wide)?;
        let above = self.window.1.checked_sub(self.lengths.screen)?;
        (above <= 1).then_some((beside + usize::from(columns), above + usize::from(rows)))
    }

    pub(super) fn bracketed(&self) -> bool {
        self.modes[0]
    }

    /// The rows `top..top + height`, and of each the cells `left..left + width`. A row goes on only where the end of the
    /// pane is the end of our terminal: elsewhere something between the two is missing.
    fn rows(
        &self,
        (top, left): (usize, usize),
        height: usize,
        width: usize,
        links: bool,
    ) -> Vec<Row> {
        let goes_on = if left == 0 && self.wide == width {
            &self.goes_on[..]
        } else {
            &[]
        };
        rows(&self.text, goes_on, (top, left), height, width, links)
    }

    /// Every row as wide as the pane, complete in itself, and whether it goes on in the next one: for a page that keeps them.
    pub(super) fn painted(&self) -> Vec<(String, bool)> {
        let mut pen = Pen::default();
        let mut row = |(at, line): (usize, &str)| {
            let (mut text, end) = pen.cells(line, 0, self.wide);
            let goes_on = self.goes_on.get(at) == Some(&true)
                && ends(&text).is_some_and(|(_, _, cells)| cells == self.wide);
            if !goes_on {
                text.truncate(end);
            }
            (text, goes_on)
        };
        self.text.lines().enumerate().map(&mut row).collect()
    }

    /// The first row to show when the pane is higher than our terminal: its end, but never without the cursor.
    fn top(&self, height: usize) -> usize {
        let last = self
            .text
            .lines()
            .enumerate()
            .filter(|(_, line)| !line.trim_end().is_empty())
            .last()
            .map_or(0, |(row, _)| row);
        (last.max(self.cursor.1) + 1)
            .saturating_sub(height)
            .min(self.cursor.1)
    }

    /// Lines below the present viewport when starting to look back.
    pub(super) fn first_below(&self, rows: usize) -> usize {
        // Only history reserves the last row for a note.
        let height = rows + 1;
        if self.lengths.screen > height {
            self.lengths
                .screen
                .saturating_sub(self.top(height) + height)
        } else {
            0
        }
    }

    /// The first column to show when the pane is wider than our terminal: a cursor that can be seen stays in sight. It
    /// moves by a third of the width, not with each letter.
    fn left(&self, width: usize) -> usize {
        if !self.visible {
            return 0;
        }
        let step = (width / 3).max(1);
        let beyond = (self.cursor.0 + 1).saturating_sub(width);
        (beyond.div_ceil(step) * step)
            .min(self.wide.saturating_sub(width))
            .min(self.cursor.0)
    }
}

/// What stands on our terminal now. Only rows that changed are written again.
#[derive(Default)]
pub(super) struct Screen {
    /// Number of actual paints. A poll with unchanged rows and cursor is not a frame.
    pub(super) paints: u64,
    size: (u16, u16),
    rows: Vec<Row>,
    modes: [bool; MODES.len()],
    /// Row and column, counted from one. None: hidden.
    cursor: Option<(usize, usize)>,
    shape: u8,
    /// Whether our terminal may make arrow keys of the wheel.
    arrows: bool,
    /// Whether it wants to know the address behind words.
    links: bool,
}

impl Screen {
    /// On the other screen, which this view uses, many terminals make arrow keys of the wheel. The program in the pane
    /// would take them for a choice of the person. So: keep the value, say what it is, and leave it. `reset` gives the old
    /// one back, also where a terminal can say it and not keep it.
    pub(super) const NO_ARROWS: &str = "\x1b[?1007s\x1b[?1007$p\x1b[?1007l";

    pub(super) fn new(links: bool) -> Self {
        Self {
            links,
            ..Self::default()
        }
    }

    /// A pager or an editor in a shell scrolls by the arrow keys that a terminal makes of the wheel on the other screen. An
    /// agent has menus there, and they would move what is marked.
    pub(super) fn arrows(&mut self, out: &mut impl Write, allowed: bool) -> io::Result<()> {
        if self.arrows != allowed {
            self.arrows = allowed;
            write!(out, "\x1b[?1007{}", if allowed { 'h' } else { 'l' })?;
            out.flush()?;
        }
        Ok(())
    }

    /// Whether our terminal was asked to send what the mouse does. Then it is for the program.
    pub(super) fn mouse(&self) -> bool {
        self.modes[FIRST_MOUSE..].contains(&true)
    }

    pub(super) fn mouse_utf8(&self) -> bool {
        // 1006 takes precedence over 1005 and uses the SGR report form.
        self.modes[5] && !self.modes[6]
    }

    /// Leaves the terminal as a shell expects it. `arrows`: it has said that it made arrow keys of the wheel before.
    pub(super) fn reset(out: &mut impl Write, arrows: bool) -> io::Result<()> {
        for (_, mode) in MODES {
            write!(out, "\x1b[?{mode}l")?;
        }
        if SHAPED.load(Ordering::Relaxed) {
            write!(out, "\x1b[0 q")?;
        }
        let arrows = if arrows { "\x1b[?1007h" } else { "" };
        // Rows of the view do not wrap, a shell's rows do.
        write!(out, "\x1b[?1007l\x1b[?1007r{arrows}\x1b[?7h\x1b[0m")
    }

    /// Some: our terminal was asked for paste marks, or to leave them, and has a question to answer when it obeys.
    pub(super) fn show(
        &mut self,
        out: &mut impl Write,
        frame: &Frame,
        size: (u16, u16),
    ) -> io::Result<Option<bool>> {
        let (width, height) = (usize::from(size.0), usize::from(size.1));
        let (top, left) = (frame.top(height), frame.left(width));
        // A click names a cell of our terminal. With rows or columns cut off before it, that is another one of the pane.
        let mut modes = frame.modes;
        if top > 0 || left > 0 {
            modes[FIRST_MOUSE..].fill(false);
        }
        let (x, y) = frame.cursor;
        let x = x.min(frame.wide.saturating_sub(1)).saturating_sub(left);
        // After the last column tmux counts one further, and our terminal waits on the last one.
        let x = if x == width { x.saturating_sub(1) } else { x };
        let cursor =
            (frame.visible && x < width && y - top < height).then_some((y - top + 1, x + 1));
        self.shape(out, frame.shape)?;
        self.put(
            out,
            modes,
            frame.rows((top, left), height, width, self.links),
            cursor,
            size,
        )
    }

    /// Lines from the past of the pane, and a last row that says so. The mouse is free, to mark and copy text.
    /// `below`: how many lines are below these. 0: the frame is the present, because nothing is left of the past.
    pub(super) fn show_past(
        &mut self,
        out: &mut impl Write,
        frame: &Frame,
        (below, note): (usize, &str),
        size: (u16, u16),
    ) -> io::Result<Option<bool>> {
        let (width, height) = (usize::from(size.0), usize::from(size.1).saturating_sub(1));
        let mut modes = frame.modes;
        modes[FIRST_MOUSE..].fill(false);
        let (top, left) = if below == 0 {
            (frame.top(height), frame.left(width))
        } else {
            (0, 0)
        };
        let mut rows = frame.rows((top, left), height, width, self.links);
        rows.resize(height, Row::default());
        let note = note.replace("{}", &below.to_string());
        let note = Pen::default().row(&format!("\x1b[7m {note} \x1b[0m"), 0, width);
        rows.push(Row::plain(note));
        self.put(out, modes, rows, None, size)
    }

    /// Rows of `Frame::painted` from a pane with `wide` columns, with the letters of each that are marked, and a last row
    /// with a cursor in it.
    pub(super) fn page(
        &mut self,
        out: &mut impl Write,
        rows: Vec<(&str, bool, Marks)>,
        wide: usize,
        (bar, cursor): (String, usize),
        size: (u16, u16),
    ) -> io::Result<()> {
        let (width, height) = (usize::from(size.0), usize::from(size.1).saturating_sub(1));
        let goes_on: Vec<_> = rows
            .iter()
            .map(|(_, goes_on, _)| *goes_on && wide == width)
            .collect();
        let whole = rows
            .iter()
            .map(|(text, _, marks)| Pen::default().cells(&marked(text, marks), 0, width))
            .collect();
        let mut rows = joined(whole, &goes_on, (0, height), width);
        rows.resize(height, Row::default());
        let bar = Pen::default().row(&format!("\x1b[7m{bar}"), 0, width);
        rows.push(Row::plain(bar));
        let cursor = (cursor < width).then_some((height + 1, cursor + 1));
        self.put(out, [false; MODES.len()], rows, cursor, size)?;
        Ok(())
    }

    fn shape(&mut self, out: &mut impl Write, shape: u8) -> io::Result<()> {
        if self.shape != shape {
            self.shape = shape;
            SHAPED.store(true, Ordering::Relaxed);
            write!(out, "\x1b[{shape} q")?;
            out.flush()?;
        }
        Ok(())
    }

    fn put(
        &mut self,
        out: &mut impl Write,
        modes: [bool; MODES.len()],
        mut rows: Vec<Row>,
        cursor: Option<(usize, usize)>,
        size: (u16, u16),
    ) -> io::Result<Option<bool>> {
        let mut new = Vec::new();
        for ((_, mode), (old, now)) in MODES.iter().zip(self.modes.iter().zip(modes)).rev() {
            if *old != now {
                write!(new, "\x1b[?{mode}{}", if now { 'h' } else { 'l' })?;
            }
        }
        let asked = (modes[0] != self.modes[0]).then_some(modes[0]);
        if asked.is_some() {
            write!(new, "{QUESTION}")?;
        }
        self.modes = modes;
        if self.size != size {
            write!(new, "\x1b[0m\x1b[2J")?;
            self.rows.clear();
            self.size = size;
        }
        rows.resize(size.1.into(), Row::default());
        let changed = |at: usize| self.rows.get(at) != rows.get(at);
        for (at, row) in rows.iter().enumerate().filter(|(at, _)| changed(*at)) {
            write!(new, "\x1b[{};1H\x1b[0m\x1b[2K{}", at + 1, row.text)?;
        }
        // Behind all rows, since a row that is emptied may take the mark of the one above it with it.
        for (at, row) in rows.iter().enumerate() {
            if let Some(seam) = row.seam.as_ref().filter(|_| changed(at) || changed(at + 1)) {
                write!(new, "\x1b[{};{seam}", at + 1)?;
            }
        }
        self.rows = rows;
        if new.is_empty() && cursor == self.cursor {
            return Ok(None);
        }
        self.cursor = cursor;
        self.paints = self.paints.wrapping_add(1);
        write!(out, "\x1b[?25l")?;
        out.write_all(&new)?;
        if let Some((row, column)) = cursor {
            write!(out, "\x1b[{row};{column}H\x1b[?25h")?;
        }
        out.flush()?;
        Ok(asked)
    }
}

/// Colours and attributes in force, each as the numbers that set it.
#[derive(Clone, Default, PartialEq)]
struct Style {
    attributes: Vec<String>,
    front: String,
    back: String,
    underline: String,
}

impl Style {
    /// Reads the numbers of one `ESC [ ... m`.
    fn set(&mut self, numbers: &str) {
        let mut words = numbers.split(';');
        while let Some(word) = words.next() {
            let code = word.split(':').next().unwrap_or("").parse().unwrap_or(0u32);
            let mut group = word.to_owned();
            if matches!(word, "38" | "48" | "58") {
                let kind = words.next().unwrap_or("5");
                group = format!("{group};{kind}");
                for _ in 0..if kind == "2" { 3 } else { 1 } {
                    group = format!("{group};{}", words.next().unwrap_or("0"));
                }
            }
            match code {
                0 => *self = Self::default(),
                30..=39 | 90..=97 => self.front = group,
                40..=49 | 100..=107 => self.back = group,
                58 | 59 => self.underline = group,
                _ if self.attributes.contains(&group) || self.attributes.len() > 15 => (),
                _ => self.attributes.push(group),
            }
        }
    }

    fn write(&self, out: &mut String) {
        out.push_str("\x1b[0");
        for part in self
            .attributes
            .iter()
            .chain([&self.front, &self.back, &self.underline])
            .filter(|part| !part.is_empty())
        {
            out.push(';');
            out.push_str(part);
        }
        out.push('m');
    }
}

/// tmux writes a colour once and keeps it for the rows below, so the state goes from row to row.
#[derive(Default)]
struct Pen {
    style: Style,
    drawing: bool,
    /// The address behind the words that come now. Empty: none.
    link: String,
    /// How many bytes of addresses may still be written. 0: nobody wants them.
    room: usize,
}

/// `ESC ] 8 ; ; ADDRESS ESC \` puts an address behind the words that follow, and one without an address ends that.
const LINK: &str = "\x1b]8;;";
const LINK_END: &str = "\x1b\\";
/// A longer address is none: a part of it would be another one.
const LONGEST_LINK: usize = 2048;
/// For all rows of one look. Each cell can have an address of its own, and a screen of them would be many megabytes.
const LINK_ROOM: usize = 256 * 1024;

/// Whether this is a web address that a person can be shown whole: only the letters that an address is made of, a host, and
/// no name or password before it.
fn is_web(address: &str) -> bool {
    let lower = address.get(..8).unwrap_or(address).to_ascii_lowercase();
    let Some(begins) = ["http://", "https://"]
        .iter()
        .find(|scheme| lower.starts_with(**scheme))
    else {
        return false;
    };
    let rest = &address[begins.len()..];
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let good = |b: u8| b.is_ascii_alphanumeric() || b"-._~:/?#[]@!$&'()*+,;=%".contains(&b);
    address.len() <= LONGEST_LINK
        && address.bytes().all(good)
        && !host.contains('@')
        && !host.is_empty()
        && !host.starts_with(':')
}

/// The length of the control sequence at the beginning of `rest`, a part of a row that `Pen` has painted.
fn control(rest: &str) -> usize {
    let end = if rest.starts_with(LINK) {
        LINK_END
    } else {
        "m"
    };
    rest.find(end).map_or(rest.len(), |at| at + end.len())
}

/// The address in such a sequence. None: it is a colour.
fn address(control: &str) -> Option<&str> {
    control.strip_prefix(LINK)?.strip_suffix(LINK_END)
}

/// One row of our terminal.
#[derive(Clone, Debug, Default, PartialEq)]
struct Row {
    text: String,
    /// Where it goes on in the next one: what writes the last letter of this row, which `text` has not, and the first of the
    /// next with wrapping switched on, from the column on. Then the terminal knows that the two are one line, and copies
    /// them as one.
    seam: Option<String>,
}

impl Row {
    fn plain(text: String) -> Self {
        Self { text, seam: None }
    }
}

/// Which letters of a row are marked, counted from its first one, and whether they are the match that is shown.
pub(super) type Marks = Vec<(std::ops::Range<usize>, bool)>;

/// The letters of a row that `Pen` has painted, without its colours.
pub(super) fn plain(row: &str) -> impl Iterator<Item = char> + '_ {
    let mut rest = row;
    std::iter::from_fn(move || {
        while rest.starts_with('\x1b') {
            rest = &rest[control(rest)..];
        }
        let ch = rest.chars().next()?;
        rest = &rest[ch.len_utf8()..];
        Some(ch)
    })
}

/// The same row with colours of their own for the marked letters.
fn marked(row: &str, marks: &Marks) -> String {
    if marks.is_empty() {
        return row.to_owned();
    }
    let (mut out, mut style) = (String::new(), String::new());
    let mut letter = 0;
    let mut rest = row;
    let mut on = None;
    while let Some(ch) = rest.chars().next() {
        if ch == '\x1b' {
            let (code, behind) = rest.split_at(control(rest));
            rest = behind;
            if address(code).is_some() {
                out.push_str(code);
                continue;
            }
            style = code.to_owned();
            if on.is_none() {
                out.push_str(&style);
            }
            continue;
        }
        let now = marks.iter().find(|(range, _)| range.contains(&letter));
        let now = now.map(|(range, shown)| (range.start, *shown));
        if now != on {
            on = now;
            out.push_str(match on {
                Some((_, true)) => "\x1b[0;1;30;48;5;222m",
                Some((_, false)) => "\x1b[0;30;47m",
                None => &style,
            });
        }
        out.push(ch);
        letter += 1;
        rest = &rest[ch.len_utf8()..];
    }
    out
}

/// One letter of a row, with its accents and the colours before it.
#[derive(Clone)]
struct Letter {
    text: String,
    cells: usize,
    /// The cells before it, and where it begins in the text of the row.
    column: usize,
    at: usize,
    /// The address behind it.
    link: String,
}

impl Letter {
    /// Alone, whatever stands before and behind it.
    fn alone(&self) -> String {
        if self.link.is_empty() {
            return self.text.clone();
        }
        format!("{LINK}{}{LINK_END}{}{LINK}{LINK_END}", self.link, self.text)
    }
}

/// The first letter of a row, the last one, and how many cells all of them have. None for an empty row, and for one that
/// begins with an accent: that would go to the row above. `row` comes from `Pen::cells`: letters, colours and addresses.
fn ends(row: &str) -> Option<(Letter, Letter, usize)> {
    let mut letters: (Option<Letter>, Option<Letter>) = (None, None);
    let (mut style, mut link, mut column) = ("", "", 0);
    let mut rest = row;
    while let Some(ch) = rest.chars().next() {
        let at = row.len() - rest.len();
        if ch == '\x1b' {
            let (code, behind) = rest.split_at(control(rest));
            rest = behind;
            match address(code) {
                Some(address) => link = address,
                None => style = code,
            }
            continue;
        }
        rest = &rest[ch.len_utf8()..];
        let cells = ch.width().unwrap_or(0);
        if cells == 0 {
            letters.1.as_mut()?.text.push(ch);
            continue;
        }
        let before = letters.1.replace(Letter {
            text: format!("{style}{ch}"),
            cells,
            column,
            at,
            link: link.to_owned(),
        });
        letters.0 = letters.0.or(before);
        column += cells;
    }
    let last = letters.1?;
    Some((letters.0.unwrap_or_else(|| last.clone()), last, column))
}

/// How `row` goes on in `next`: what of its text is written as always, and `Row::seam`. None where the terminal would
/// not wrap by itself: the row does not reach the end any more, or nothing stands in the next one. Each part gets its place,
/// so that a letter that our terminal takes for a wider one than tmux does cannot move the rows.
fn seam(row: &str, next: &str, width: usize) -> Option<(String, String)> {
    let ((_, last, cells), (first, ..)) = (ends(row)?, ends(next)?);
    // A wide letter had no room any more and left one cell empty. tmux gives a blank for it, and that is none of the line.
    let left_over = first.cells == 2 && last.text.ends_with(' ');
    if cells != width || (last.column == 0 && !left_over) {
        return None;
    }
    let (letter, column) = if left_over {
        (String::new(), width)
    } else {
        (last.alone(), last.column + 1)
    };
    let seam = format!("{column}H\x1b[?7h{letter}{}\x1b[?7l", first.alone());
    // Written twice, an accent of the last letter would go to the letter before it in some terminals.
    let mut text = row[..last.at].to_owned();
    if !last.link.is_empty() {
        text += LINK;
        text += LINK_END;
    }
    Some((text, seam))
}

/// The rows `top..top + height`, each one complete in itself, and of each the cells `left..left + width`.
fn rows(
    text: &str,
    goes_on: &[bool],
    (top, left): (usize, usize),
    height: usize,
    width: usize,
    links: bool,
) -> Vec<Row> {
    let mut pen = Pen {
        room: if links { LINK_ROOM } else { 0 },
        ..Pen::default()
    };
    let whole = text
        .lines()
        .take(top + height)
        .map(|line| pen.cells(line, left, width))
        .collect();
    joined(whole, goes_on, (top, height), width)
}

/// What `Pen::cells` gave for the rows `0..top + height`, as the rows of our terminal.
fn joined(
    whole: Vec<(String, usize)>,
    goes_on: &[bool],
    (top, height): (usize, usize),
    width: usize,
) -> Vec<Row> {
    let goes_on = |at: usize| goes_on.get(at).is_some_and(|on| *on) && at + 1 < top + height;
    let row = |at: usize| {
        let (text, end) = &whole[at];
        let next = whole.get(at + 1).filter(|_| goes_on(at));
        // The blanks at the end of a row that goes on are a part of the line.
        match next.and_then(|(next, _)| seam(text, next, width)) {
            Some((text, seam)) => Row {
                text,
                seam: Some(seam),
            },
            None => Row::plain(text[..*end].to_owned()),
        }
    };
    (top..whole.len()).map(row).collect()
}

impl Pen {
    fn row(&mut self, line: &str, left: usize, width: usize) -> String {
        let (mut out, end) = self.cells(line, left, width);
        out.truncate(end);
        out
    }

    /// The row, and how much of it is left without the plain blanks at its end.
    fn cells(&mut self, line: &str, left: usize, width: usize) -> (String, usize) {
        let mut out = String::new();
        let mut open = String::new();
        let mut written = None;
        let mut column = 0;
        let mut full = false;
        let mut chars = line.chars();
        while let Some(ch) = chars.next() {
            match ch {
                '\x1b' => self.escape(&mut chars),
                '\x0e' => self.drawing = true,
                '\x0f' => self.drawing = false,
                // The rest of a row that is too long still says which colours come next.
                _ if full => (),
                _ => {
                    let (ch, times, cells) = if ch == '\t' {
                        (' ', 8 - column % 8, 1)
                    } else {
                        let ch = clean_char(if self.drawing { line_drawing(ch) } else { ch });
                        (ch, 1, ch.width().unwrap_or(0))
                    };
                    for _ in 0..times {
                        let end = column + cells;
                        full = end > left + width;
                        if full {
                            break;
                        }
                        // An accent has no cell of its own and goes with the letter before it.
                        if end > left || left == 0 {
                            if written.as_ref() != Some(&self.style) {
                                self.style.write(&mut out);
                                written = Some(self.style.clone());
                            }
                            if open != self.link {
                                self.open(&mut out, &mut open);
                            }
                            // Of a wide letter that begins outside only a blank is left.
                            out.push(if column < left { ' ' } else { ch });
                        }
                        column = end;
                    }
                }
            }
        }
        // Every row is complete in itself.
        if !open.is_empty() {
            out.push_str(LINK);
            out.push_str(LINK_END);
        }
        // Every row starts on an empty line, so plain spaces at its end say nothing.
        let end = if written == Some(Style::default()) && open.is_empty() {
            out.trim_end_matches(' ').len()
        } else {
            out.len()
        };
        (out, end)
    }

    /// Another address begins here, or none any more.
    fn open(&mut self, out: &mut String, open: &mut String) {
        if self.link.len() > self.room {
            self.link.clear();
        }
        if *open != self.link {
            self.room -= self.link.len();
            *out += &format!("{LINK}{}{LINK_END}", self.link);
            open.clone_from(&self.link);
        }
    }

    /// What stands between `ESC ]` and its end. Of all those words only the one about a link means something here.
    fn word(&mut self, said: &str) {
        let Some(link) = said.strip_prefix("8;") else {
            return;
        };
        // Also when there is no room for another one: this word ends the link before it.
        self.link.clear();
        let address = link.split_once(';').map_or("", |(_, address)| address);
        if self.room > 0 && said.len() <= 2 * LONGEST_LINK && is_web(address) {
            self.link.push_str(address);
        }
    }

    /// Reads one control sequence to its end. Only colours and attributes change anything, and a link where somebody wants it.
    fn escape(&mut self, chars: &mut std::str::Chars<'_>) {
        match chars.next() {
            Some('[') => {
                let mut numbers = String::new();
                for ch in chars {
                    match ch {
                        ' '..='?' => numbers.push(ch),
                        'm' if numbers.len() < 64
                            && numbers
                                .chars()
                                .all(|c| c.is_ascii_digit() || matches!(c, ';' | ':')) =>
                        {
                            return self.style.set(&numbers)
                        }
                        _ => return,
                    }
                }
            }
            // A title, a link, the clipboard: up to BEL or ESC \.
            Some(kind @ (']' | 'P' | 'X' | '^' | '_')) => {
                let mut said = String::new();
                while let Some(ch) = chars.next() {
                    if ch == '\x07' || (ch == '\x1b' && chars.next().is_some()) {
                        if kind == ']' {
                            self.word(&said);
                        }
                        return;
                    }
                    // One that is longer than this is none, and nobody keeps the rest of it.
                    if said.len() <= 2 * LONGEST_LINK {
                        said.push(ch);
                    }
                }
            }
            Some(' '..='/') => {
                chars.find(|ch| !matches!(ch, ' '..='/'));
            }
            _ => (),
        }
    }
}

/// The letters of the VT100 line drawing set.
fn line_drawing(ch: char) -> char {
    match ch {
        '`' => '◆',
        'a' => '▒',
        'f' => '°',
        'g' => '±',
        'j' => '┘',
        'k' => '┐',
        'l' => '┌',
        'm' => '└',
        'n' => '┼',
        'o' => '⎺',
        'p' => '⎻',
        'q' => '─',
        'r' => '⎼',
        's' => '⎽',
        't' => '├',
        'u' => '┤',
        'v' => '┴',
        'w' => '┬',
        'x' => '│',
        'y' => '≤',
        'z' => '≥',
        '{' => 'π',
        '|' => '≠',
        '}' => '£',
        '~' => '·',
        _ => ch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(line: &str, width: usize) -> String {
        rows(line, &[], (0, 0), 1, width, false).remove(0).text
    }

    /// `meta`: the cursor, whether it is seen, and the modes. The lengths of the pane do not matter here.
    fn frame(meta: &str, text: &str) -> Frame {
        let words: Vec<_> = meta.split(' ').collect();
        let line = [
            &words[..3],
            &[
                "default", "0", "0", "40", "7", "0", "1", "28", "41", "2", "x",
            ],
            &words[3..],
        ]
        .concat()
        .join(" ");
        Frame::parse(&format!("{line}\n{text}"), false).unwrap()
    }

    #[test]
    fn colours_and_attributes_come_through_as_numbers() {
        assert_eq!(
            one(
                "\x1b[1;4m\x1b[38;5;208m\x1b[44mbold\x1b[0m plain \x1b[38;2;10;200;30m\x1b[4:3mgreen",
                40
            ),
            "\x1b[0;1;4;38;5;208;44mbold\x1b[0m plain \x1b[0;4:3;38;2;10;200;30mgreen"
        );
        // Every number in one sequence, and a colour that is taken back.
        assert_eq!(
            one("\x1b[0;7;31;48;5;17mx\x1b[39my", 9),
            "\x1b[0;7;31;48;5;17mx\x1b[0;7;39;48;5;17my"
        );
    }

    #[test]
    fn a_colour_goes_on_in_the_next_row_also_from_rows_that_are_not_shown() {
        let text = "\x1b[41mabove, and a tail that is cut\x1b[1m\nred\n\x1b[0mplain";
        assert_eq!(
            rows(text, &[], (1, 0), 5, 10, false),
            ["\x1b[0;1;41mred", "\x1b[0mplain"].map(|row| Row::plain(row.into()))
        );
    }

    #[test]
    fn nothing_but_colours_leaves_the_captured_text() {
        for (raw, shown) in [
            ("a\x1b]52;c;aGVsbG8=\x07b", "ab"),
            ("a\x1b]0;title\x1b\\b", "ab"),
            (
                "a\x1b]8;;https://example.invalid\x1b\\link\x1b]8;;\x1b\\b",
                "alinkb",
            ),
            ("a\x1bPq#0;2;0;0;0\x1b\\b", "ab"),
            ("a\x1b[2Jb\x1b[?1049hc\x1b[5;5Hd", "abcd"),
            ("a\x1b[>4;1mb\x1b[1$mc", "abc"),
            ("a\x1b(0b\x1bcc", "abc"),
            ("a\x1b]52;c;never ended", "a"),
            (
                "a\x07b\u{9b}31mc\u{202e}d",
                "a\u{fffd}b\u{fffd}31mc\u{fffd}d",
            ),
        ] {
            assert_eq!(one(raw, 40), format!("\x1b[0m{shown}"), "{raw:?}");
        }
    }

    #[test]
    fn random_text_gives_letters_and_colours_only() {
        const PARTS: [&str; 30] = [
            "\x1b",
            "\x1b[",
            "\x1b]",
            "\x1bP",
            "\x1b(",
            "\x1b\\",
            "\x07",
            "\u{9b}",
            "\u{9d}",
            "\u{90}",
            "52;c;",
            "38;5;",
            "58:2::1:2:3",
            "0",
            "31",
            "99999999999",
            ";",
            ":",
            "?",
            "m",
            "H",
            "\x0e",
            "\x0f",
            "\t",
            "q",
            " ",
            "漢",
            "e\u{301}",
            "\u{202e}",
            "\n",
        ];
        let mut seed = 7u64;
        let mut next = |below: usize| {
            // xorshift: the same texts in every run
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % below as u64) as usize
        };
        for _ in 0..20_000 {
            let text: String = (0..next(24)).map(|_| PARTS[next(PARTS.len())]).collect();
            let width = next(12);
            for Row { text: row, .. } in rows(&text, &[], (next(3), next(9)), 4, width, false) {
                let mut cells = 0;
                let mut chars = row.chars();
                while let Some(ch) = chars.next() {
                    if ch == '\x1b' {
                        let rest: String = chars.by_ref().take_while(|c| *c != 'm').collect();
                        assert!(rest.starts_with("[0"), "{text:?} gave {row:?}");
                        assert!(
                            rest[1..]
                                .chars()
                                .all(|c| c.is_ascii_digit() || matches!(c, ';' | ':')),
                            "{text:?} gave {row:?}"
                        );
                    } else {
                        assert_eq!(clean_char(ch), ch, "{text:?} gave {row:?}");
                        cells += ch.width().unwrap_or(0);
                    }
                }
                assert!(cells <= width, "{text:?} gave {row:?}");
            }
        }
    }

    /// Where a row would open an address, `<` and it and `>` here, and `<>` for its end.
    fn linked(line: &str, left: usize, width: usize) -> String {
        let row = rows(line, &[], (0, left), 1, width, true).remove(0).text;
        row.replace(LINK, "<")
            .replace(LINK_END, ">")
            .replace("\x1b[0m", "")
    }

    #[test]
    fn the_address_behind_words_comes_through_where_it_is_wanted() {
        let line = "see \x1b]8;id=7;https://example.org/a?b=m;1\x1b\\the \x1b[1mreport\x1b[0m\x1b]8;;\x1b\\ now";
        assert_eq!(one(line, 40), "\x1b[0msee the \x1b[0;1mreport\x1b[0m now");
        let shown = "see <https://example.org/a?b=m;1>the \x1b[0;1mreport<> now";
        assert_eq!(linked(line, 0, 40), shown);
        // Cut on either side it is closed, also where blanks with an address stand at the end.
        assert_eq!(
            linked(line, 6, 4),
            "<https://example.org/a?b=m;1>e \x1b[0;1mre<>"
        );
        let blank = "\x1b]8;;http://a.example\x07x  ";
        assert_eq!(linked(blank, 0, 9), "<http://a.example>x  <>");
        // Colours are read without it, and so are the letters.
        let row = rows(line, &[], (0, 0), 1, 40, true).remove(0).text;
        assert_eq!(plain(&row).collect::<String>(), "see the report now");
        assert_eq!(ends(&row).unwrap().2, 18);
        let marks = vec![(4..7, true)];
        assert_eq!(
            plain(&marked(&row, &marks)).collect::<String>(),
            "see the report now"
        );
        assert_eq!(marked(&row, &marks).matches(LINK).count(), 2);
    }

    #[test]
    fn only_a_whole_web_address_is_one() {
        let long = |n: usize| format!("https://a.example/{}", "x".repeat(n - 18));
        for good in [
            "http://a.example",
            "HTTPS://A.example:8080/x?y#z",
            "http://[::1]/",
            &long(LONGEST_LINK),
        ] {
            assert!(is_web(good), "{good}");
        }
        for bad in [
            "",
            "https://",
            "https:///x",
            "http://:80/",
            "file:///etc/hosts",
            "file://a.example/x",
            "ftp://a.example/x",
            "javascript:alert(1)",
            "ssh://a.example",
            "https://bank.example@other.example/",
            "https://a.example/a b",
            "https://a.example\\@b.example",
            "https://b\u{e4}nk.example",
            "https://a.example/\u{202e}",
            "//a.example",
            "a.example",
            &long(LONGEST_LINK + 1),
        ] {
            assert!(!is_web(bad), "{bad}");
            assert_eq!(
                linked(&format!("\x1b]8;;{bad}\x1b\\words\x1b]8;;\x1b\\"), 0, 9),
                "words",
                "{bad}"
            );
        }
        // One that is no address ends the one before it, and one without an end takes no letter with it into a link.
        let two = "\x1b]8;;http://a.example\x1b\\one\x1b]8;;file:///x\x1b\\two";
        assert_eq!(linked(two, 0, 9), "<http://a.example>one<>two");
        let id = format!(
            "\x1b]8;id={};http://a.example\x1b\\x",
            "7".repeat(2 * LONGEST_LINK - 20)
        );
        assert_eq!(linked(&id, 0, 9), "x");
    }

    #[test]
    fn a_screen_full_of_addresses_ends_somewhere() {
        let cell = |n: usize| format!("\x1b]8;;https://a.example/{n:0>2000}\x1b\\x");
        let line: String = (0..400).map(cell).collect();
        let row = rows(&line, &[], (0, 0), 1, 400, true).remove(0).text;
        assert_eq!(plain(&row).count(), 400);
        assert!(row.len() < LINK_ROOM + 10_000, "{}", row.len());
        assert!(
            row.contains(&format!("{:0>2000}", 100)) && !row.contains(&format!("{:0>2000}", 200))
        );
        assert!(row.ends_with('x'));
    }

    #[test]
    fn the_last_address_that_has_room_ends_as_well() {
        let whole = LINK_ROOM / LONGEST_LINK;
        assert_eq!(whole * LONGEST_LINK, LINK_ROOM);
        let cell = |n: usize| format!("\x1b]8;;https://a.example/{n:0>2030}\x1b\\x");
        let line: String = (0..whole).map(cell).collect();
        let line = format!("{line}\x1b]8;;\x1b\\behind");
        let row = rows(&line, &[], (0, 0), 1, whole + 6, true).remove(0).text;
        assert!(row.contains(&format!("{:0>2030}", whole - 1)));
        assert!(
            row.ends_with(&format!("x{LINK}{LINK_END}behind")),
            "{}",
            &row[row.len() - 60..]
        );
    }

    #[test]
    fn an_address_goes_on_in_the_next_row() {
        let text = "\x1b]8;;http://a.example\x1b\\abcd\nef\x1b]8;;\x1b\\gh";
        let rows = rows(text, &[true, false], (0, 0), 2, 4, true);
        let clear = |text: &str| text.replace(LINK, "<").replace(LINK_END, ">");
        // The first row without its last letter is closed, and each of the two at the seam has its own.
        assert_eq!(clear(&rows[0].text), "\x1b[0m<http://a.example>abc<>");
        let seam = clear(rows[0].seam.as_ref().unwrap());
        let wanted = "4H\x1b[?7h<http://a.example>\x1b[0md<><http://a.example>\x1b[0me<>\x1b[?7l";
        assert_eq!(seam, wanted);
        assert_eq!(clear(&rows[1].text), "\x1b[0m<http://a.example>ef<>gh");
    }

    #[test]
    fn lines_tabs_and_wide_letters_keep_their_cells() {
        assert_eq!(one("\x0elqk\x0fq", 9), "\x1b[0m┌─┐q");
        assert_eq!(one("a\tb\tc", 20), "\x1b[0ma       b       c");
        assert_eq!(one("a\tb", 5), "\x1b[0ma");
        // Half of a wide letter is not shown.
        assert_eq!(one("ab漢字", 5), "\x1b[0mab漢");
        assert_eq!(one("ab漢字", 6), "\x1b[0mab漢字");
        assert_eq!(one("e\u{301}x", 2), "\x1b[0me\u{301}x");
    }

    #[test]
    fn only_plain_spaces_at_the_end_of_a_row_are_left_out() {
        assert_eq!(one("\x1b[44mbar   ", 6), "\x1b[0;44mbar   ");
        assert_eq!(
            one("bar   \x1b[4m  \x1b[0m  ", 20),
            "\x1b[0mbar   \x1b[0;4m  \x1b[0m"
        );
        assert_eq!(one("\n", 6), "");
    }

    #[test]
    fn an_answer_is_read_or_refused() {
        assert_eq!(Frame::format().split(' ').count(), 14 + MODES.len() + 1);
        let good = frame("3 1 1 1 0 0 0 0 0 0", "a\nb");
        assert!(good.bracketed() && good.visible && good.cursor == (3, 1) && !good.half);
        assert!(frame("3 1 1 1 0 0 0 0 0 0 1", "a\nb").half);
        assert_eq!(good.lengths.added, Some(7));
        // An older tmux does not know the counter and the shape of the cursor, and leaves their places empty.
        let older = Frame::parse("3 1 1   5 40  0 80 107 41 2 x 1 0 0 0 0 0 0\na", false).unwrap();
        assert!(older.lengths.added.is_none() && older.lengths.above == 5 && older.shape == 0);
        for bad in [
            "",
            "ok",
            "3 1 1 bar 0 0 40 7 0 80 107 41 2 x 1 0 0 0 0 0\n",
            "3 1 1 bar 0 0 40 7 0 80 107 41 2 x  0 0 0 0 0 0\n",
            "3 1 1 bar 0 0 40 7 0 80 107 41 2 x 2 0 0 0 0 0 0\n",
            "x 1 1 bar 0 0 40 7 0 80 107 41 2 x 1 0 0 0 0 0 0\n",
            "3 1 1 bar 0  40 7 0 80 107 41 2 x 1 0 0 0 0 0 0\n",
            "3 1 1 bar 0 0 40 7 - 80 107 41 2 x 1 0 0 0 0 0 0\n",
            "3 1 1 bar 0 0 40 7 0 80 107 41 x 1 0 0 0 0 0 0\n",
            "3 1 1 bar 0 0 40 7 0 80 107 41 2  1 0 0 0 0 0 0\n",
            "3 1 1 bar 0 0 40 7 0 80 107 41 2 xy 1 0 0 0 0 0 0\n",
            "3 1 1 bar 0 0 40 7 0 80 107 41 2 x 1 0 0 0 0 0 0 2\n",
            "3 1 1 bar 0 0 40 7 0 80 107 41 2 x 1 0 0 0 0 0 0 1 1\n",
        ] {
            assert!(Frame::parse(bad, false).is_err(), "{bad:?}");
        }
    }

    /// A terminal has no size before somebody gives it one.
    #[test]
    fn a_terminal_of_any_size_can_show_a_pane() {
        for (x, width, height) in
            (0..12).flat_map(|x| (0..8).flat_map(move |w| (0..4).map(move |h| (x, w, h))))
        {
            let line = format!("{x} 1 1 bar 0 0 3 7 0 11 11 3 1 x 0 0 0 0 0 0 0");
            let frame = Frame::parse(&format!("{line}\none\n0123456789a\nthree\n"), false).unwrap();
            assert!(frame.left(width) <= x, "{x} in {width}");
            let size = (width as u16, height as u16);
            let mut screen = Screen::default();
            screen.show(&mut Vec::new(), &frame, size).unwrap();
            // The cursor is in sight. After the last column it waits on the last one.
            let shown = frame.visible && width > 0 && height > 0;
            assert_eq!(screen.cursor.is_some(), shown, "{x} in {width} x {height}");
            for below in [0, 3] {
                let note = (below, "{} lines back");
                screen
                    .show_past(&mut Vec::new(), &frame, note, size)
                    .unwrap();
            }
        }
    }

    #[test]
    fn a_window_grows_by_what_the_pane_needs_and_no_more() {
        let pane = |window: &str| {
            let line = format!("0 0 1 bar 0 0 40 7 0 80 {window} x 0 0 0 0 0 0 0\na");
            Frame::parse(&line, false).unwrap()
        };
        for (window, wanted) in [
            // Alone, under a title, beside a sidebar of 26 columns.
            ("80 40 1", Some((120, 50))),
            ("80 41 1", Some((120, 51))),
            ("107 40 2", Some((147, 50))),
            // Above or below something else, and an answer that cannot be.
            ("80 60 2", None),
            ("70 40 1", None),
            ("80 39 1", None),
        ] {
            assert_eq!(pane(window).window_for((120, 50)), wanted, "{window}");
        }
    }

    #[test]
    fn a_neighbour_is_a_pane_that_is_not_our_sidebar() {
        let others = |each: &str| {
            let line = format!("0 0 1 bar 0 0 40 7 0 80 107 40 3 {each} 0 0 0 0 0 0 0\na");
            Frame::parse(&line, false).unwrap().others
        };
        assert_eq!([others("x"), others("xx"), others("xxx")], [0, 1, 2]);
    }

    #[test]
    fn the_wheel_makes_arrow_keys_only_where_it_was_allowed() {
        let mut screen = Screen::default();
        let mut out = Vec::new();
        for allowed in [false, true, true, false, false] {
            screen.arrows(&mut out, allowed).unwrap();
        }
        assert_eq!(out, b"\x1b[?1007h\x1b[?1007l");
        assert!(Screen::NO_ARROWS.ends_with("\x1b[?1007l"));
    }

    #[test]
    fn the_cursor_has_the_shape_that_the_program_gave_it() {
        let mut screen = Screen::default();
        let mut show = |name: &str| {
            let mut out = Vec::new();
            let frame = Frame::parse(
                &format!("0 0 1 {name} 0 40 7 0 1 1 40 1 x 0 0 0 0 0 0 0\na"),
                false,
            )
            .unwrap();
            screen.show(&mut out, &frame, (4, 1)).unwrap();
            String::from_utf8(out).unwrap()
        };
        // Nobody asked for one: the person's own cursor stays as it is.
        assert!(!show("default 1").contains(" q"));
        assert_eq!(show("bar 0"), "\x1b[6 q");
        assert_eq!(show("bar 0"), "");
        assert_eq!(show("block 1"), "\x1b[1 q");
        assert_eq!(show("underline 0"), "\x1b[4 q");
        assert_eq!(show("default 0"), "\x1b[0 q");
        let mut out = Vec::new();
        Screen::reset(&mut out, false).unwrap();
        assert!(String::from_utf8(out).unwrap().contains("\x1b[0 q"));
    }

    #[test]
    fn pending_wrap_stays_on_the_last_pane_cell_in_a_wider_view() {
        let mut pane = frame("4 0 1 0 0 0 0 0 0 0", "abcd");
        pane.wide = 4;
        for width in [8, 4, 3] {
            let mut screen = Screen::default();
            screen.show(&mut Vec::new(), &pane, (width, 3)).unwrap();
            assert_eq!(screen.cursor, Some((1, usize::from(width.min(4)))));
        }
    }

    #[test]
    fn a_narrow_terminal_follows_the_cursor_to_the_side() {
        // Thirty columns of a pane with fifty. The view moves by ten, and not beyond the last column.
        let left = |x: usize, wide, seen: bool| {
            Frame {
                wide,
                visible: seen,
                ..frame(&format!("{x} 0 1 0 0 0 0 0 0 0"), "")
            }
            .left(30)
        };
        for (x, first) in [
            (0, 0),
            (29, 0),
            (30, 10),
            (39, 10),
            (40, 20),
            (49, 20),
            (50, 20),
        ] {
            assert_eq!(left(x, 50, true), first, "{x}");
        }
        assert_eq!((left(30, 30, true), left(45, 50, false)), (0, 0));
        // A row that is cut before and behind. The first half of a wide letter, a tab, an accent at the edge.
        let cut = |line: &str, left| Pen::default().row(line, left, 4);
        assert_eq!(cut("abcdefgh", 2), "\x1b[0mcdef");
        assert_eq!(cut("a\u{4e2d}bcdef", 2), "\x1b[0m bcd");
        assert_eq!(cut("a\tbcd", 6), "\x1b[0m  bc");
        assert_eq!(cut("abe\u{301}cd", 3), "\x1b[0mcd");
        assert_eq!(cut("\x1b[31mabcdefgh", 6), "\x1b[0;31mgh");
        // The cursor stands where its letter is, and the mouse is off.
        let mut screen = Screen::default();
        let mut out = Vec::new();
        let seen = Frame {
            wide: 50,
            ..frame("44 0 1 0 0 1 0 0 0 1", &"0123456789".repeat(5))
        };
        screen.show(&mut out, &seen, (30, 2)).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("\x1b[1;1H\x1b[0m\x1b[2K\x1b[0m012345678901234567890123456789"));
        assert!(
            out.ends_with("\x1b[1;25H\x1b[?25h") && !out.contains("\x1b[?1000h"),
            "{out:?}"
        );
    }

    #[test]
    fn a_small_terminal_shows_the_end_of_the_pane_and_always_the_cursor() {
        let tall = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9";
        let top =
            |cursor: usize, text: &str| frame(&format!("0 {cursor} 1 0 0 0 0 0 0 0"), text).top(4);
        assert_eq!(top(9, tall), 6);
        // The input line of an agent has rows below it.
        assert_eq!(top(7, tall), 6);
        assert_eq!(top(2, tall), 2);
        // A shell at the start of a high pane.
        assert_eq!(top(1, "0\n1\n\n\n\n\n\n"), 0);
        assert_eq!(top(6, "0\n1\n\n\n\n\n\n"), 3);
    }

    #[test]
    fn only_what_changed_is_written_again() {
        let mut screen = Screen::default();
        let mut show = |meta: &str, text: &str, size| {
            let mut out = Vec::new();
            // The pane is four columns wide, including the spaces after "a".
            let mut pane = frame(meta, text);
            pane.wide = 4;
            screen.show(&mut out, &pane, size).unwrap();
            String::from_utf8(out).unwrap()
        };
        let first = show("1 0 1 1 1 0 0 0 0 0", "a  \nb\n", (4, 2));
        assert_eq!(
            first,
            "\x1b[?25l\x1b[?1h\x1b[?2004h\x1b[5n\x1b[0m\x1b[2J\
             \x1b[1;1H\x1b[0m\x1b[2K\x1b[0ma\x1b[2;1H\x1b[0m\x1b[2K\x1b[0mb\x1b[1;2H\x1b[?25h"
        );
        assert_eq!(
            show("2 1 1 1 1 0 0 0 0 0", "a\nbc\n", (4, 2)),
            "\x1b[?25l\x1b[2;1H\x1b[0m\x1b[2K\x1b[0mbc\x1b[2;3H\x1b[?25h"
        );
        // Nothing new: not one byte, so nothing blinks.
        assert_eq!(show("2 1 1 1 1 0 0 0 0 0", "a\nbc\n", (4, 2)), "");
        // A hidden cursor stays hidden, a mode ends, a new size paints all.
        assert_eq!(
            show("2 1 0 0 1 0 0 0 0 0", "a\nbc\n", (4, 2)),
            "\x1b[?25l\x1b[?2004l\x1b[5n"
        );
        assert!(show("2 1 0 0 1 0 0 0 0 0", "a\nbc\n", (5, 2)).contains("\x1b[2J"));
    }

    /// What `capture-pane -F` gives: letters before each row.
    fn lettered(text: &str, wide: usize) -> Frame {
        let line = format!("0 0 1 bar 0 0 40 7 0 {wide} 80 40 1 x 0 0 0 0 0 0 0");
        Frame::parse(&format!("{line}\n{text}"), true).unwrap()
    }

    #[test]
    fn a_row_that_goes_on_is_wrapped_by_the_terminal() {
        let joined = |text: &str, wide: usize, size: (u16, u16)| {
            let mut out = Vec::new();
            let mut screen = Screen::default();
            screen.show(&mut out, &lettered(text, wide), size).unwrap();
            let out = String::from_utf8(out).unwrap();
            assert_eq!(
                out.matches("\x1b[?7h").count(),
                out.matches("\x1b[?7l").count()
            );
            let seams = out.split("\x1b[?7h").count() - 1;
            (seams, out)
        };
        let (seams, out) = joined("W abcd\n- ef\n- g\n", 4, (4, 3));
        assert_eq!(seams, 1);
        assert!(
            out.contains("\x1b[1;1H\x1b[0m\x1b[2K\x1b[0mabc\x1b[2;1H"),
            "{out:?}"
        );
        assert!(
            out.contains("\x1b[1;4H\x1b[?7h\x1b[0md\x1b[0me\x1b[?7l"),
            "{out:?}"
        );
        for (text, wide, size, seams) in [
            // Three rows, colours, an accent at the seam, a mark beside other letters.
            ("W abcd\nW efgh\n- i\n", 4, (4, 3), 2),
            ("WX \x1b[31mabcd\n- ef\x1b[0m\n", 4, (4, 3), 1),
            ("W abce\u{301}\n- fg\n", 4, (4, 3), 1),
            // Blanks at the end belong to it. A row that does not reach the end any more goes on nowhere.
            ("W ab  \n- cd\n", 4, (4, 3), 1),
            ("W ab\n- cd\n", 4, (4, 3), 0),
            // Nothing below it, on the screen or at all.
            ("W abcd\n- \n", 4, (4, 3), 0),
            ("- x\nW abcd\n- ef\n", 4, (4, 2), 0),
            ("W abcd", 4, (4, 3), 0),
            // Our terminal ends elsewhere.
            ("W abcd\n- ef\n", 4, (5, 3), 0),
            ("W abcd\n- ef\n", 4, (3, 3), 0),
            // One letter would be the first and the last.
            ("W a\nW b\n- c\n", 1, (1, 3), 0),
        ] {
            assert_eq!(joined(text, wide, size).0, seams, "{text:?} in {size:?}");
        }
        // The cell that a wide letter left empty is no blank of the line.
        let (_, out) = joined("W a漢 \n- 字\n", 4, (4, 3));
        assert!(
            out.contains("\x1b[1;4H\x1b[?7h\x1b[0m字\x1b[?7l"),
            "{out:?}"
        );
        // Without the letters of tmux it is as it always was.
        let plain = Frame::parse(
            "0 0 1 bar 0 0 40 7 0 4 80 40 1 x 0 0 0 0 0 0 0\nabcd\nef\n",
            false,
        );
        let mut out = Vec::new();
        Screen::default()
            .show(&mut out, &plain.unwrap(), (4, 3))
            .unwrap();
        assert!(!String::from_utf8(out).unwrap().contains("\x1b[?7"));
    }

    #[test]
    fn a_seam_is_written_again_with_each_of_its_rows() {
        let mut screen = Screen::default();
        let mut show = |text: &str| {
            let mut out = Vec::new();
            screen.show(&mut out, &lettered(text, 4), (4, 4)).unwrap();
            String::from_utf8(out).unwrap()
        };
        show("W abcd\n- ef\n- x\n");
        assert_eq!(show("W abcd\n- ef\n- x\n"), "");
        // The row below it, the row itself, and one that has nothing to do with it.
        assert!(show("W abcd\n- eg\n- x\n").contains("\x1b[1;4H\x1b[?7h"));
        assert!(show("W bbcd\n- eg\n- x\n").contains("\x1b[1;4H\x1b[?7h"));
        assert!(!show("W bbcd\n- eg\n- y\n").contains("\x1b[?7h"));
        // Two lines by now, with the same letters: the row is emptied, and the mark goes with it.
        let out = show("- bbcd\n- eg\n- y\n");
        assert!(
            out.contains("\x1b[1;1H\x1b[0m\x1b[2K\x1b[0mbbcd") && !out.contains("\x1b[?7h"),
            "{out:?}"
        );
    }

    #[test]
    fn marked_letters_get_colours_and_give_them_back() {
        let row = "\x1b[0mab\x1b[0;31mcde\x1b[0mf";
        assert_eq!(plain(row).collect::<String>(), "abcdef");
        assert_eq!(marked(row, &vec![]), row);
        assert_eq!(
            marked(row, &vec![(1..3, true), (3..4, false)]),
            "\x1b[0ma\x1b[0;1;30;48;5;222mbc\x1b[0;30;47md\x1b[0;31me\x1b[0mf"
        );
        // To the end of the row, and two next to each other.
        assert_eq!(
            marked("\x1b[0mxx", &vec![(0..1, false), (1..2, false)]),
            "\x1b[0m\x1b[0;30;47mx\x1b[0;30;47mx"
        );
        assert_eq!(
            plain(&marked(row, &vec![(0..6, true)])).collect::<String>(),
            "abcdef"
        );
    }

    #[test]
    fn a_page_joins_rows_and_its_bar_is_none_of_them() {
        let kept = marked_frame_rows();
        let mut out = Vec::new();
        let rows = kept
            .iter()
            .map(|(row, on)| (row.as_str(), *on, vec![]))
            .collect();
        let mut screen = Screen::default();
        screen
            .page(&mut out, rows, 4, ("bar ".into(), 3), (4, 3))
            .unwrap();
        let out = String::from_utf8(out).unwrap();
        assert_eq!(out.matches("\x1b[?7h").count(), 1, "{out:?}");
        assert!(
            out.contains("\x1b[3;1H\x1b[0m\x1b[2K\x1b[0;7mbar "),
            "{out:?}"
        );
        assert!(out.ends_with("\x1b[3;4H\x1b[?25h"), "{out:?}");
    }
    fn marked_frame_rows() -> Vec<(String, bool)> {
        // The second one is wrapped as well, and below it stands the bar.
        let kept = self::marked_rows("W abcd\nW efgh\n- i   \n");
        assert_eq!(
            kept,
            [("abcd", true), ("efgh", true), ("i", false)]
                .map(|(row, on)| (format!("\x1b[0m{row}"), on))
        );
        kept
    }
    fn marked_rows(text: &str) -> Vec<(String, bool)> {
        let line = "0 0 1 bar 0 0 40 7 0 4 80 40 1 x 0 0 0 0 0 0 0";
        Frame::parse(&format!("{line}\n{text}"), true)
            .unwrap()
            .painted()
    }

    #[test]
    fn letters_of_tmux_are_read_or_refused() {
        let line = "0 0 1 bar 0 0 40 7 0 4 80 40 1 x 0 0 0 0 0 0 0";
        let read = |text: &str| Frame::parse(&format!("{line}\n{text}"), true);
        let good = read("- - a\nXW W b\n- \n").unwrap();
        assert_eq!(
            (&good.text[..], &good.goes_on[..]),
            ("- a\nW b\n\n", &[false, true, false][..])
        );
        for bad in ["abc", "a b\n", "- a\n\n", "\x1b[1mW x\n"] {
            assert!(read(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_past_has_a_last_row_that_says_so() {
        let mut screen = Screen::default();
        let mut out = Vec::new();
        let seen = frame("1 0 1 1 0 1 0 0 0 1", "\x1b[31mold\nolder\n");
        screen
            .show_past(&mut out, &seen, (2, "{} back"), (12, 4))
            .unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("\x1b[1;1H\x1b[0m\x1b[2K\x1b[0;31mold"));
        assert!(out.contains("\x1b[4;1H\x1b[0m\x1b[2K\x1b[0;7m 2 back "));
        // No cursor, and the mouse is not asked for: it marks text here.
        assert!(!out.contains("\x1b[?25h") && !out.contains("\x1b[?1000h"));
        // Nothing is left of the past: the rows with the cursor, as the present shows them.
        let mut out = Vec::new();
        let seen = frame("1 4 1 1 0 1 0 0 0 1", "one\ntwo\nthree\nfour\nfive\n");
        Screen::default()
            .show_past(&mut out, &seen, (0, "{} back"), (12, 4))
            .unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(
            out.contains("\x1b[1;1H\x1b[0m\x1b[2K\x1b[0mthree"),
            "{out:?}"
        );
        assert!(out.contains("\x1b[4;1H\x1b[0m\x1b[2K\x1b[0;7m 0 back "));
    }

    #[test]
    fn clicks_are_asked_for_only_when_rows_agree() {
        let mut screen = Screen::default();
        let mut out = Vec::new();
        let clicks = "0 3 1 0 0 1 0 0 0 1";
        screen
            .show(&mut out, &frame(clicks, "a\nb\nc\nd"), (4, 4))
            .unwrap();
        assert!(String::from_utf8_lossy(&out).starts_with("\x1b[?25l\x1b[?1006h\x1b[?1000h"));
        out.clear();
        screen
            .show(&mut out, &frame(clicks, "a\nb\nc\nd"), (4, 2))
            .unwrap();
        assert!(String::from_utf8_lossy(&out).starts_with("\x1b[?25l\x1b[?1006l\x1b[?1000l"));
    }
}
