//! The box in which a person writes to an agent, as its screen shows it: empty, or what stands in it, or no box for words at all.
//!
//! For whoever sends a text to an agent without a hand at its terminal. Such a text goes only into an empty box, and its Enter only when just that
//! text stands there. So doubt is never an empty box here: what is not known word for word is [`Field::Unknown`].
use super::{canonical_agent, claude_capture};
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, PartialEq, Eq)]
pub enum Field {
    /// Nothing that anybody has written. A faint proposal of the agent is nothing.
    Empty,
    /// What stands there, its rows joined by line ends. A long row is folded by the agent, so only the letters count: see [`Field::holds`].
    Text(String),
    /// A box that is not for words now: behind `!` a line goes to the shell. Or a list is open at the box, and Enter would choose from it.
    Mode,
    /// No such box, or not one that is known.
    Unknown,
}

impl Field {
    /// Whether exactly this text stands there. The agent folds long rows, so blanks do not count.
    pub fn holds(&self, text: &str) -> bool {
        let letters = |s: &str| s.split_whitespace().collect::<String>();
        matches!(self, Self::Text(found) if letters(found) == letters(text))
    }
}

/// `styled` is a whole screen with its colours, as `capture-pane -e -p` gives it: without them a proposal reads like a draft.
pub fn field(agent: &str, styled: &str) -> Field {
    let Some((sign, plain, grounds)) = plain(agent, styled) else {
        return Field::Unknown;
    };
    let rows: Vec<&str> = plain.lines().collect();
    let Some((top, end)) = edges(sign, &rows, &grounds) else {
        return Field::Unknown;
    };
    let below = rows[end..]
        .iter()
        .skip(1)
        .filter(|row| !row.trim().is_empty());
    if end < top + 2 || below.count() > 5 {
        return Field::Unknown;
    }
    let first = rows[top + 1];
    if first.starts_with('!') {
        return Field::Mode;
    }
    let Some(first) = first.strip_prefix(sign) else {
        return Field::Unknown;
    };
    if list(sign, &rows[..top]) {
        return Field::Mode;
    }
    let mut text = vec![first.trim()];
    for row in &rows[top + 2..end] {
        // What goes on is indented. A row at the edge belongs to something else.
        if !row.trim().is_empty() && !row.starts_with("  ") {
            return Field::Unknown;
        }
        text.push(row.trim());
    }
    let text = text.join("\n");
    if super::draft::choice(&text) {
        // The marked answer of a dialog can stand between two rules as well.
        return Field::Unknown;
    }
    match text.trim() {
        "" => Field::Empty,
        text => Field::Text(text.into()),
    }
}

/// The sign of the agent, its screen without colours, and the ground of each row where that is needed.
fn plain(agent: &str, styled: &str) -> Option<(char, String, Vec<Option<String>>)> {
    match canonical_agent(agent) {
        // This one also makes an empty box of the proposals that Claude Code writes into it.
        Some("claude") => {
            let screen = claude_capture::screen(&styled.replace('\r', ""));
            Some(('❯', screen.text, Vec::new()))
        }
        Some("codex") => {
            let (plain, grounds) = codex(styled);
            Some(('›', plain, grounds))
        }
        _ => None,
    }
}

/// Whether this row of the screen, the one with the cursor, belongs to the box. An old box that something has been drawn below has no cursor.
pub fn has_row(agent: &str, styled: &str, row: usize) -> bool {
    plain(agent, styled).is_some_and(|(sign, plain, grounds)| {
        let rows: Vec<&str> = plain.lines().collect();
        edges(sign, &rows, &grounds).is_some_and(|(top, end)| top < row && row < end)
    })
}

/// The rows above and below the box. The last two rules of the screen close it in. Codex draws it on a ground of its own in place of the rules
/// when its terminal has colours. Then all letters on that ground belong to it, also below an empty row, for a draft can have one.
fn edges(sign: char, rows: &[&str], grounds: &[Option<String>]) -> Option<(usize, usize)> {
    let mut rules = (0..rows.len()).rev().filter(|n| rule(rows[*n]));
    let ruled = rules.next().zip(rules.next()).map(|(end, top)| (top, end));
    let last = rows.iter().rposition(|row| row.starts_with([sign, '!']))?;
    if ruled.is_some_and(|(top, end)| top < last && last < end) {
        return ruled;
    }
    let ground = grounds.get(last)?.as_ref()?;
    let end = (last + 1..rows.len())
        .find(|n| !rows[*n].trim().is_empty() && grounds[*n].as_ref() != Some(ground))
        .unwrap_or(rows.len());
    // Below it nothing stands on that ground. Else a row of the draft began on another one, and nobody can tell where the box ends.
    if (end..rows.len()).any(|n| grounds[n].as_ref() == Some(ground)) {
        return None;
    }
    let above = last.checked_sub(1)?;
    // Below the last sign no rule may stand: the box is above it then, or this is a dialog.
    (rows[above].trim().is_empty() && !rows[last..].iter().any(|row| rule(row)))
        .then_some((above, end))
}

/// Whether the cursor stands where a hand begins to write in the box of this agent: right behind the sign and its blank.
pub fn at_beginning(agent: &str, styled: &str, (column, row): (usize, usize)) -> bool {
    let sign = match canonical_agent(agent) {
        Some("claude") => '❯',
        Some("codex") => '›',
        _ => return false,
    };
    let row = styled.split('\n').nth(row).map(bare);
    column == 2 && row.is_some_and(|row| row.starts_with(sign))
}

/// A screen or a row of it without its colours and links.
pub fn bare(styled: &str) -> String {
    style().replace_all(styled, "").replace('\r', "")
}

fn style() -> &'static Regex {
    static STYLE: OnceLock<Regex> = OnceLock::new();
    STYLE.get_or_init(|| {
        Regex::new(r"\x1b\[([0-9;:]*)m|\x1b\]8;[^\x1b\x07\n]*(?:\x1b\\|\x07)").unwrap()
    })
}

/// A rule from edge to edge. The upper one of Claude Code can carry a title, and its reader has made a plain one of it already.
fn rule(row: &str) -> bool {
    let row = row.trim_end();
    row.starts_with("────") && row.chars().all(|c| c == '─')
}

/// Whether a list of files, skills or commands is open. Both agents draw it right above the box.
fn list(sign: char, above: &[&str]) -> bool {
    let Some(row) = above.iter().rev().find(|row| !row.trim().is_empty()) else {
        return false;
    };
    let near = above.last().is_some_and(|last| !last.trim().is_empty());
    if sign == '›'
        && above
            .iter()
            .rev()
            .take(4)
            .any(|row| row.contains("esc close"))
    {
        return true;
    }
    let item = row.trim_start_matches([' ', sign]);
    let indented = row.starts_with("  ") || row.starts_with(sign);
    near && indented && item.starts_with(['/', '+', '*'])
}

/// The rows of Codex without their colours, and the ground on which the letters of each row begin.
///
/// It writes its proposal faint into the empty box. The same words in the letters of a hand are a draft. So what is faint goes out of a row that
/// begins with its sign.
fn codex(styled: &str) -> (String, Vec<Option<String>>) {
    // tmux writes a colour once. It holds until the next one, also over the end of a row.
    let mut pen = Pen::default();
    let row = |row: &str| {
        let (mut all, mut bright, mut ground) = (String::new(), String::new(), None);
        let mut put = |part: &str, pen: &Pen| {
            if all.trim().is_empty() && !part.trim().is_empty() {
                ground.clone_from(&pen.ground);
            }
            all.push_str(part);
            if !pen.faint {
                bright.push_str(part);
            }
        };
        let mut at = 0;
        for found in style().captures_iter(row) {
            let whole = found.get(0).unwrap();
            put(&row[at..whole.start()], &pen);
            at = whole.end();
            if let Some(codes) = found.get(1) {
                pen.take(codes.as_str());
            }
        }
        put(&row[at..], &pen);
        let row = match (all.starts_with('›'), bright.starts_with('›')) {
            (true, true) => bright,
            // A faint sign stands before a message of the past, and in the box while somebody looks back: Enter copies then. No box for words.
            (true, false) => format!("!{}", &all['›'.len_utf8()..]),
            _ => all,
        };
        (row, ground)
    };
    let (rows, grounds): (Vec<_>, Vec<_>) = styled.replace('\r', "").split('\n').map(row).unzip();
    (rows.join("\n"), grounds)
}

/// What the colours before a letter say of it, as far as the box is concerned.
#[derive(Default)]
struct Pen {
    faint: bool,
    ground: Option<String>,
}

impl Pen {
    fn take(&mut self, codes: &str) {
        let mut codes = codes.split(';');
        while let Some(code) = codes.next() {
            match code {
                "" | "0" => *self = Self::default(),
                "2" => self.faint = true,
                "22" => self.faint = false,
                "49" => self.ground = None,
                // The numbers behind these are their own.
                "38" | "48" | "58" => {
                    let more = match codes.next() {
                        Some("2") => 3,
                        Some("5") => 1,
                        _ => 0,
                    };
                    let colour: Vec<_> = codes.by_ref().take(more).collect();
                    if code == "48" {
                        self.ground = Some(colour.join(";"));
                    }
                }
                _ if code.starts_with("48:") => self.ground = Some(code.into()),
                _ if matches!(code.parse(), Ok(40..=47 | 100..=107)) => {
                    self.ground = Some(code.into());
                }
                _ => (),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{field, Field};

    const RULE: &str = "────────────────────────────────────────────────────────────";

    fn claude(above: &str, inside: &str, below: &str) -> String {
        format!("❯ look at the shop\n\n● Done.\n{above}\n{RULE}\n{inside}\n{RULE}\n{below}\n")
    }

    /// Codex with rules, and on a ground of its own.
    fn codex(above: &str, inside: &str) -> [String; 2] {
        let foot = "  trial default · ~/shop · look at the shop\n  ? for shortcuts";
        [
            format!("› look at the shop\n\n• Done.\n{above}\n{RULE}\n{inside}\n{RULE}\n{foot}\n"),
            format!("› look at the shop\n\n• Done.\n{above}\n\x1b[48;2;72;39;62m\n{inside}\n\n\x1b[49m{foot}\n"),
        ]
    }

    #[test]
    fn an_empty_box_is_empty_also_with_a_faint_proposal() {
        for inside in ["❯\u{a0}", "❯", "❯ \x1b[2mfix the red test\x1b[0m"] {
            let screen = claude("", inside, "  ? for shortcuts");
            assert_eq!(field("claude", &screen), Field::Empty, "{inside:?}");
        }
        for proposal in [
            "\x1b[1m›\x1b[0m \x1b[2mAsk Codex to do anything\x1b[0m",
            "\x1b[1m›\x1b[0;2m\x1b[38;2;255;255;255m\x1b[48;2;72;39;62m Ask Codex to do anything",
        ] {
            for screen in codex("", proposal) {
                assert_eq!(field("codex", &screen), Field::Empty, "{screen}");
            }
        }
        // A 2 within a colour is not faint.
        for screen in codex("", "\x1b[38;2;2;2;2m› half a line") {
            assert!(field("codex", &screen).holds("half a line"), "{screen}");
        }
    }

    #[test]
    fn what_a_hand_has_written_is_text_also_in_the_words_of_the_proposal() {
        for screen in codex("", "› Ask Codex to do anything") {
            assert!(
                field("codex", &screen).holds("Ask Codex to do anything"),
                "{screen}"
            );
        }
        let folded = "❯ bugün akşama kadar dükkânın testlerini\n  bitir 👩‍💻 ve bana yaz";
        let text = "bugün akşama kadar dükkânın testlerini bitir 👩‍💻 ve bana yaz";
        let seen = field("claude", &claude("", folded, "  ⏸ manual mode on"));
        assert!(seen.holds(text), "{seen:?}");
        for other in [
            "",
            "bugün akşama kadar dükkânın testlerini bitir",
            "Bugün akşama kadar dükkânın testlerini bitir 👩‍💻 ve bana yaz",
        ] {
            assert!(!seen.holds(other), "{other}");
        }
        for screen in codex("", &folded.replace('❯', "›")) {
            assert!(field("codex", &screen).holds(text), "{screen}");
        }
    }

    #[test]
    fn a_word_in_place_of_the_text_is_not_the_text() {
        let screen = claude("", "❯ [Pasted text #1 +3 lines]", "  paste again to expand");
        assert!(!field("claude", &screen).holds("four lines of mine"));
    }

    #[test]
    fn a_box_for_the_shell_and_an_open_list_are_no_box_for_words() {
        assert_eq!(
            field("claude", &claude("", "! ls", "  ! for shell mode")),
            Field::Mode
        );
        for list in [
            "  ❯ /status     Show version\n    /usage      Show usage",
            "    + src/\n    + src/main.py",
        ] {
            assert_eq!(
                field("claude", &claude(list, "❯ read @src", "")),
                Field::Mode,
                "{list}"
            );
        }
        for screen in codex("", "! ls") {
            assert_eq!(field("codex", &screen), Field::Mode, "{screen}");
        }
        let list = "› Image Gen   [Skill] Generate images\n  enter insert · esc close";
        for screen in codex(list, "› use $") {
            assert_eq!(field("codex", &screen), Field::Mode, "{screen}");
        }
    }

    #[test]
    fn a_notice_above_the_box_is_no_list() {
        let notice = "                                        ◐ medium · /effort";
        let screen = claude(notice, "❯\u{a0}", "  ? for shortcuts");
        assert_eq!(field("claude", &screen), Field::Empty);
    }

    #[test]
    fn a_question_a_cut_screen_and_another_program_are_no_box() {
        let asks = claude("", "❯ 1. Yes\n  2. No", "  esc to cancel");
        assert_eq!(field("claude", &asks), Field::Unknown);
        for screen in codex("", "› 1. Yes, proceed (y)\n  2. No (esc)") {
            assert_eq!(field("codex", &screen), Field::Unknown, "{screen}");
        }
        let whole = claude("", "❯\u{a0}", "  ? for shortcuts");
        let cut = whole.rsplit_once(RULE).unwrap().0;
        assert_eq!(field("claude", cut), Field::Unknown);
        assert_eq!(field("bash", &whole), Field::Unknown);
        assert_eq!(field("codex", "$ ls\n› quoted\n"), Field::Unknown);
        assert_eq!(field("claude", ""), Field::Unknown);
    }

    #[test]
    fn a_draft_goes_on_below_an_empty_row_of_its_own() {
        for screen in codex("", "› \n\n  please delete nothing") {
            assert!(
                field("codex", &screen).holds("please delete nothing"),
                "{screen}"
            );
        }
        for screen in codex("", "› keep the folder\n\n  and delete the old one") {
            let seen = field("codex", &screen);
            assert!(!seen.holds("keep the folder"), "{seen:?}");
            assert!(
                seen.holds("keep the folder and delete the old one"),
                "{seen:?}"
            );
        }
        let seen = field("claude", &claude("", "❯ \n\n  please delete nothing", ""));
        assert!(seen.holds("please delete nothing"), "{seen:?}");
    }

    #[test]
    fn a_draft_with_a_marked_piece_at_the_beginning_of_a_row_is_never_empty() {
        let inside =
            "› \n  \x1b[48;5;24mmarked\x1b[48;2;72;39;62m and more\n  please delete nothing";
        let [_, screen] = codex("", inside);
        assert_eq!(field("codex", &screen), Field::Unknown);
    }

    #[test]
    fn a_box_without_rules_and_without_a_ground_is_not_known() {
        let [_, screen] = codex("", "›");
        assert_eq!(field("codex", &screen), Field::Empty);
        let bare = screen.replace("\x1b[48;2;72;39;62m", "");
        assert_eq!(field("codex", &bare), Field::Unknown);
        // The same letters on another ground below the box are no part of it, whatever way the colour is written.
        for ground in ["\x1b[48;5;17m", "\x1b[44m", "\x1b[48:2::1:2:3m", "\x1b[0m"] {
            let screen = screen.replace("\x1b[49m", ground);
            assert_eq!(field("codex", &screen), Field::Empty, "{ground:?}");
        }
    }

    #[test]
    fn a_box_with_a_faint_sign_is_not_for_words_now() {
        let [_, screen] = codex(
            "",
            "\x1b[1;2m›\x1b[0;2m\x1b[48;2;72;39;62m Ask Codex to do anything",
        );
        assert_eq!(field("codex", &screen), Field::Mode);
        // tmux says faint once, and here it said so on the empty row above.
        let screen = screen.replace("\x1b[1;2m›", "\x1b[2m\x1b[1m›");
        assert_eq!(field("codex", &screen), Field::Mode);
        // Such a sign before a message of the past says nothing of the box below it.
        let [_, screen] = codex("\x1b[1;2m› \x1b[0man old message\n", "›");
        assert_eq!(field("codex", &screen), Field::Empty);
    }
}
