//! What the program in a pane copies, for the terminal around a view: `machine-join ... --copies`.
//!
//! A program says `ESC ] 52 ; c ; BASE64 ESC \`. On a server that KOVAN has begun while `kovan settings` allowed it (`OWN_COPIES`) tmux puts
//! that into a buffer, and a hook
//! counts it: `@kovan-copied` on the pane, `@kovan-copies` for all panes together. It also writes down which buffer it was,
//! `@kovan-copied-as`: a script can put another one behind it at any time. All three change in one step of the server.
//!
//! Only writing. Nothing here asks the terminal around us what its clipboard holds, and nothing answers a program that asks.

/// Before both numbers, so that this line is none of the others.
pub(super) const COUNTED: &str = "copied ";
/// Anything but digits becomes an x, and is no number then: whoever can set an option can write into it.
pub(super) const COUNTS: &str =
    "copied #{s/[^0-9]/x/:@kovan-copied}.#{s/[^0-9]/x/:@kovan-copies}.#{s/[^0-9a-z]/x/:@kovan-copied-as}.#{set-clipboard}.";
/// What fits into a word of a mebibyte, `52;c;` and base64. tmux itself takes no longer one from a program, but a person can copy more in
/// its copy mode.
const MOST: usize = ((1 << 20) - b"52;c;".len()) / 4 * 3;

/// How often this pane has copied, and all panes together, and the number in the name of the buffer of its last copy.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Counts {
    own: u64,
    all: u64,
    buffer: Option<u64>,
    /// Whether copies are counted here at all.
    on: bool,
}

impl Counts {
    /// `OWN.ALL.BUFFER.SET-CLIPBOARD.`, the first three empty before the first copy. None: a value of somebody else.
    pub(super) fn read(line: &str) -> Option<Self> {
        let mut fields = line.trim_end_matches('\n').split('.');
        let number = |field: &str| match field {
            "" => Some(0),
            digits => digits.parse().ok(),
        };
        let own = number(fields.next()?)?;
        let counted = fields.next()?;
        let all = number(counted)?;
        // tmux names what is copied by itself, `buffer7`, and counts these names up: none comes a second time.
        let name = fields.next()?.strip_prefix("buffer");
        let counts = Self {
            own,
            all,
            buffer: name.and_then(|n| n.parse().ok()),
            on: fields.next()? == "on" && !counted.is_empty(),
        };
        (fields.next() == Some("") && fields.next().is_none()).then_some(counts)
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum News {
    None,
    /// This pane alone has copied, into the buffer with this name.
    Look(String),
    /// Others have copied too, or nobody has written down which buffer it was.
    Unsure,
    /// This server hands no copies on. Said once, so that the window around us promises nothing.
    Off,
    /// It was copied while nobody saw this view. What lies back is not brought up when somebody comes.
    Unseen,
}

#[derive(Default)]
pub(super) struct Copies {
    /// None before the first look: what was copied before this view began is none of its business.
    seen: Option<Counts>,
    /// Nobody has seen the view since the last look that counted.
    pub(super) away: bool,
    off: bool,
}

impl Copies {
    pub(super) fn news(&mut self, now: Counts, unseen: bool) -> News {
        let away = std::mem::replace(&mut self.away, unseen) || unseen;
        if !now.on {
            self.seen = None;
            return if std::mem::replace(&mut self.off, true) {
                News::None
            } else {
                News::Off
            };
        }
        let Some(before) = self.seen.replace(now) else {
            return News::None;
        };
        // Smaller than before: somebody has set them anew, and so do we.
        if now.own <= before.own {
            return News::None;
        }
        if away {
            return News::Unseen;
        }
        // Two panes can copy in one turn of the server. The name that is written down for both can then be the one of the second.
        if Some(now.own - before.own) != now.all.checked_sub(before.all) {
            return News::Unsure;
        }
        now.buffer
            .map_or(News::Unsure, |n| News::Look(format!("buffer{n}")))
    }
}

/// A word for the window around us in place of the text.
pub(super) fn said(why: &str) -> String {
    format!("\x1b]5682;copied;{why}\x1b\\")
}

/// The buffer as a program itself would say it. Whole, or not at all.
pub(super) fn word(text: &[u8]) -> String {
    if text.len() > MOST {
        return said("long");
    }
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut word = String::with_capacity(text.len().div_ceil(3) * 4 + 9);
    word.push_str("\x1b]52;c;");
    for part in text.chunks(3) {
        let bits = part
            .iter()
            .enumerate()
            .fold(0, |bits, (i, b)| bits | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            word.push(if i <= part.len() {
                char::from(LETTERS[(bits >> (18 - 6 * i) & 63) as usize])
            } else {
                '='
            });
        }
    }
    word.push_str("\x1b\\");
    word
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(own: u64, all: u64) -> Counts {
        // Each copy of any pane has a buffer of its own.
        let buffer = Some(all);
        Counts {
            own,
            all,
            buffer,
            on: true,
        }
    }

    #[test]
    fn counts_are_digits_or_nothing() {
        assert_eq!(Counts::read("...external."), Some(Counts::default()));
        assert_eq!(Counts::read("3.17.buffer17.on."), Some(counts(3, 17)));
        // Somebody's own `set-clipboard on` counts nothing, and one that is taken back hands nothing on.
        for line in ["...on.", ".0..external.", ".0..off.", ".0...", ".0..x."] {
            assert!(!Counts::read(line).unwrap().on, "{line}");
        }
        assert!(Counts::read(".0..on.").unwrap().on);
        // A name that tmux does not give by itself is no buffer to ask for.
        for name in ["", "mine", "buffer", "buffer1x", "xbuffer17"] {
            let read = Counts::read(&format!("3.17.{name}.on.")).unwrap();
            assert_eq!((read.own, read.all, read.buffer), (3, 17, None), "{name}");
        }
        for bad in [
            "",
            "3",
            "3.17.",
            "3.17.buffer17.",
            "3.17.buffer17.on",
            "x.17.buffer17.on.",
            "3.17.buffer17.on.4",
            "99999999999999999999.1.buffer1.on.",
            "-1.2.buffer2.on.",
        ] {
            assert_eq!(Counts::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_the_copy_of_this_pane_alone_is_asked_for() {
        let look = |n: u64| News::Look(format!("buffer{n}"));
        let mut copies = Copies::default();
        let mut news = |own, all| copies.news(counts(own, all), false);
        assert_eq!(news(4, 9), News::None, "older than the view");
        assert_eq!(news(4, 9), News::None);
        assert_eq!(news(4, 12), News::None, "of others");
        assert_eq!(news(5, 13), look(13));
        assert_eq!(news(5, 13), News::None, "once");
        assert_eq!(news(6, 15), News::Unsure);
        assert_eq!(news(6, 15), News::None, "said once");
        assert_eq!(news(8, 17), look(17), "two of its own");
        assert_eq!(news(1, 1), News::None, "counted anew");
        assert_eq!(news(2, 2), look(2));
        let nameless = Counts {
            buffer: None,
            ..counts(3, 3)
        };
        assert_eq!(copies.news(nameless, false), News::Unsure);
    }

    #[test]
    fn a_server_that_hands_nothing_on_says_so_once() {
        let mut copies = Copies::default();
        assert_eq!(copies.news(Counts::default(), true), News::Off);
        assert_eq!(copies.news(Counts::default(), false), News::None);
        // Switched on by hand later: from there on, and not what lies before it.
        assert_eq!(copies.news(counts(3, 3), false), News::None);
        assert_eq!(
            copies.news(counts(4, 4), false),
            News::Look("buffer4".into())
        );
        assert_eq!(copies.news(Counts::default(), false), News::None);
    }

    #[test]
    fn what_was_copied_behind_is_not_brought_up() {
        let mut copies = Copies::default();
        assert_eq!(copies.news(counts(0, 0), false), News::None);
        copies.away = true; // our terminal says that nobody sees it
        assert_eq!(copies.news(counts(1, 1), true), News::Unseen);
        // Copied behind the last look and before somebody came back.
        assert_eq!(copies.news(counts(2, 2), false), News::Unseen);
        assert_eq!(
            copies.news(counts(3, 3), false),
            News::Look("buffer3".into()),
            "in front again"
        );
    }

    #[test]
    fn a_word_is_whole_or_says_that_it_is_too_long() {
        for (text, base64) in [
            ("", ""),
            ("a", "YQ=="),
            ("ab", "YWI="),
            ("abc", "YWJj"),
            ("ğü\n", "xJ/DvAo="),
        ] {
            assert_eq!(word(text.as_bytes()), format!("\x1b]52;c;{base64}\x1b\\"));
        }
        assert_eq!(word(&[0xff; 3]), "\x1b]52;c;////\x1b\\");
        assert_eq!(MOST, 786_426);
        let longest = word(&vec![b'x'; MOST]);
        assert!(longest.starts_with("\x1b]52;c;eHh4"));
        assert!(longest.len() - "\x1b]\x1b\\".len() <= 1 << 20);
        assert_eq!(word(&vec![b'x'; MOST + 1]), "\x1b]5682;copied;long\x1b\\");
    }
}
