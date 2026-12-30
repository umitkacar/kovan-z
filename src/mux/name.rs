//! `kovan name PIN TEXT`: what a person calls one pane, so that six agents in one folder are not six times the same word.
//!
//! The name is the pane option `@kovan-name`, which the sidebar, the desk, `kovan list` and `kovan snapshot --names` read already. It lies on the
//! tmux server, goes with its pane, and nothing of it reaches the program there.
//!
//! A program that names a pane of another computer hands the text over with `--input BYTES`: ssh gives its words to a shell over there, and they stand
//! in the list of processes before the eyes of every login. The input of the command does neither, and tmux gets the name through its input as well.
use super::{
    home,
    inbox::clean,
    machines::{tell, Operator, Pin},
    Mux,
};
use std::{
    io::{self, Read},
    sync::mpsc,
    time::Duration,
};
use unicode_width::UnicodeWidthStr;

const OPTION: &str = "@kovan-name";
const LONGEST: usize = 64;
/// 64 letters of four bytes.
const MOST_BYTES: usize = 4 * LONGEST;
/// So long the input may take from its first byte to its end.
const ARRIVES: Duration = Duration::from_secs(5);

/// Blanks around it are left out. All else is refused and not mended: whoever reads the name back finds what they have written, or hears why not.
fn why_not(text: &str) -> Option<&'static str> {
    let text = text.trim();
    if text.is_empty() || text.width() == 0 {
        Some("a name needs a letter that can be seen; --clear takes a name away")
    } else if text.chars().count() > LONGEST {
        Some("a name has at most 64 letters")
    } else if clean(text) != text {
        // A line end would break a row, and a sign that turns the line shows another name than the one that stands there.
        Some("a name has no control characters and none that changes the direction of the line")
    } else if text.ends_with(';') {
        // For tmux that is the end of a command.
        Some("a name cannot end in ';'")
    } else {
        None
    }
}

/// The pane of this pin, as `machine-join` knows it, but also while somebody looks back in it: a name disturbs nobody. In the same answer the
/// socket and the session, for who may write there.
pub(super) fn there(mux: &Mux, pin: &Pin) -> io::Result<(String, String)> {
    let gone = || io::Error::other("target moved, closed or unavailable");
    let said = mux
        .query(&[
            "-N",
            "display-message",
            "-p",
            "-t",
            &pin.dest(),
            "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid} #{pane_dead} #{?@kovan-sidebar,1,0}\t#{socket_path}\t#{session_name}",
        ])
        .map_err(|_| gone())?;
    let mut parts = said.splitn(3, '\t');
    let (Some(who), Some(socket), Some(session)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(gone());
    };
    let alive = who.strip_suffix(" 0 0").ok_or_else(gone)?;
    if Pin::parse(alive).map_err(|_| gone())? != *pin {
        return Err(gone());
    }
    Ok((socket.into(), session.into()))
}

/// The request that gives the name. Between single quotes tmux reads every letter as it stands, but for the quote itself.
fn request(dest: &str, text: &str) -> String {
    let text = text.replace('\'', r"'\''");
    format!("set-option -p -t '{dest}' -- {OPTION} '{text}' ; display-message -p ok\n")
}

/// How many bytes are announced: digits alone, and no more than a name can have.
fn announced(word: &str) -> Option<usize> {
    let digits = !word.is_empty() && word.len() <= 3 && word.bytes().all(|b| b.is_ascii_digit());
    let bytes = digits.then(|| word.parse().ok()).flatten()?;
    (1..=MOST_BYTES).contains(&bytes).then_some(bytes)
}

/// The text of the input, when just so many bytes come and then its end. A line that breaks ends the input as a whole one does, and half a name
/// would stand there as if somebody had given it. So one byte less is refused, and one more as well.
fn arrived(
    input: impl Read + Send + 'static,
    bytes: usize,
    within: Duration,
) -> io::Result<String> {
    let (tell, hears) = mpsc::channel();
    std::thread::spawn(move || {
        let mut got = Vec::with_capacity(bytes + 1);
        let read = input.take(bytes as u64 + 1).read_to_end(&mut got);
        // Nobody listens any more when it took too long.
        let _ = tell.send(read.map(|_| got));
    });
    let got = hears
        .recv_timeout(within)
        .map_err(|_| io::Error::other("the name did not arrive in time"))??;
    if got.len() != bytes {
        return Err(io::Error::other("the name did not arrive whole"));
    }
    String::from_utf8(got).map_err(|_| io::Error::other("a name is text in UTF-8"))
}

pub(super) fn run(mux: &Mux, args: &[&str]) -> io::Result<()> {
    let (args, operator) = match args {
        [rest @ .., "--operator"] if rest.len() == 2 || matches!(rest, [_, "--input", _]) => {
            (rest, true)
        }
        _ => (args, false),
    };
    let read;
    let (pin, text) = match args {
        [pin, "--clear"] => (pin, None),
        [pin, "--input", bytes] => {
            let bytes = announced(bytes).ok_or_else(|| {
                io::Error::other("--input takes the number of bytes of the name, 1 to 256")
            })?;
            Pin::parse(pin)?;
            read = arrived(io::stdin(), bytes, ARRIVES)?;
            (pin, Some(read.trim()))
        }
        // An option that this KOVAN does not know is no name, also behind a blank.
        [pin, text] if !text.trim_start().starts_with("--") => (pin, Some(text.trim())),
        _ => {
            return Err(io::Error::other(
                "use kovan name PIN TEXT|--clear|--input BYTES [--operator]",
            ))
        }
    };
    let pin = Pin::parse(pin)?;
    if let Some(why) = text.and_then(why_not) {
        return Err(io::Error::other(why));
    }
    let (socket, session) = there(mux, &pin)?;
    if operator {
        if !Operator::load()?.permits(&socket, &session) {
            return Err(io::Error::other("Operator session not authorized"));
        }
    } else if home::desk::managed(&socket) {
        return Err(io::Error::other("managed machine is monitor only"));
    }
    let dest = pin.dest();
    match text {
        Some(text) if tell(mux, &request(&dest, text))? == b"ok\n" => Ok(()),
        Some(_) => Err(io::Error::other("unexpected answer from tmux")),
        None => mux
            .query(&["-N", "set-option", "-pu", "-t", &dest, OPTION])
            .map(drop),
    }
}

#[cfg(test)]
mod tests {
    use super::{announced, arrived, request, why_not};
    use std::{
        io::{self, Read, Write},
        os::unix::net::UnixStream,
        time::{Duration, Instant},
    };

    #[test]
    fn so_many_bytes_are_announced_or_none() {
        assert_eq!(announced("1"), Some(1));
        assert_eq!(announced("256"), Some(256));
        for bad in [
            "", "0", "257", "999", "1000", "+6", "-6", " 6", "6 ", "6x", "0x6", "٦", "6.0",
        ] {
            assert_eq!(announced(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_name_arrives_whole_or_not_at_all() {
        const SECOND: Duration = Duration::from_secs(1);
        let name = "ödeme 支付 👩";
        let (whole, bytes) = (name.as_bytes(), name.len());
        assert_eq!(arrived(whole, bytes, SECOND).unwrap(), name);
        // Cut at each place, also in the middle of a letter.
        for part in 0..bytes {
            let why = arrived(&whole[..part], bytes, SECOND).unwrap_err();
            assert!(why.to_string().contains("whole"), "{part}: {why}");
        }
        for more in [&b"x"[..], b"\n", &[b'x'; 5000]] {
            let long = [whole, more].concat();
            let why = arrived(io::Cursor::new(long), bytes, SECOND).unwrap_err();
            assert!(why.to_string().contains("whole"), "{why}");
        }
        let half = arrived(&b"a\xc3"[..], 2, SECOND).unwrap_err();
        assert!(half.to_string().contains("UTF-8"), "{half}");
    }

    #[test]
    fn it_waits_for_the_end_and_not_for_ever() {
        // In pieces, as a slow line brings them.
        let (mut here, there) = UnixStream::pair().unwrap();
        let sends = std::thread::spawn(move || {
            for part in [&b"\xc3"[..], b"\xb6de", b"me"] {
                here.write_all(part).unwrap();
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        assert_eq!(arrived(there, 6, Duration::from_secs(5)).unwrap(), "ödeme");
        sends.join().unwrap();
        // All of it is there, and its end is not: more could follow.
        let (mut here, there) = UnixStream::pair().unwrap();
        here.write_all("ödeme".as_bytes()).unwrap();
        let began = Instant::now();
        let why = arrived(there, 6, Duration::from_millis(200)).unwrap_err();
        assert!(why.to_string().contains("in time"), "{why}");
        assert!(began.elapsed() < Duration::from_secs(3));
        // An input that fails is no name either.
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("the line is gone"))
            }
        }
        assert!(arrived(Broken, 6, Duration::from_secs(5)).is_err());
    }

    #[test]
    fn a_quote_in_a_name_ends_no_word() {
        assert_eq!(
            request("$1:@2.%3", "it's; #{pid}"),
            "set-option -p -t '$1:@2.%3' -- @kovan-name 'it'\\''s; #{pid}' ; display-message -p ok\n"
        );
    }

    #[test]
    fn a_name_is_taken_as_it_stands_or_refused() {
        for good in [
            "ödeme",
            "İşçi 2; sonra",
            "#{pid} $(x) 'y' \"z\"",
            "支付",
            "👩‍💻 dev",
            &"ğ".repeat(64),
        ] {
            assert_eq!(why_not(good), None, "{good:?}");
        }
        for (bad, why) in [
            ("", "can be seen"),
            (" \u{200b} ", "can be seen"),
            (&"a".repeat(65)[..], "at most 64"),
            ("a\nb", "control"),
            ("a\x1b[2Jb", "control"),
            ("a\u{202e}b", "direction"),
            ("a\u{200f}b", "direction"),
            ("review;", "';'"),
            ("review; ", "';'"),
        ] {
            assert!(
                why_not(bad).is_some_and(|said| said.contains(why)),
                "{bad:?}"
            );
        }
    }
}
