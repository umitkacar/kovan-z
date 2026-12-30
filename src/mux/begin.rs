//! `kovan machine-begin PIN ID` and `kovan machine-begun ID`: a shell beside a pane, for a window on another computer.
//!
//! The pin says which server and which folder, so no path and no name travels here. The ID is a number of whoever asks, a new one for each wish. It
//! stands on the pane from its first moment on, and the same ID never begins a second shell: a line can break between the start and the answer,
//! and whoever has not heard it asks once more. `machine-begun` only looks.
use super::{enterable, launch, literal, machines::Pin, name, parse_rows, valid_id};
use super::{lifecycle, workspace, Known, Mux, PANE_FORMAT};
use crate::detect;
use serde::Serialize;
use std::{env, io, path::Path};

const FORMAT: u8 = 1;
const OPTION: &str = "@kovan-begun";
/// The shell stands in this home folder and not in the one that was asked for.
const INSTEAD: &str = "@kovan-begun-home";
const IDENTITY: &str =
    "#{pid}.#{start_time}.#{s/^.//:session_id}.#{s/^.//:window_id}.#{s/^.//:pane_id}.#{pane_pid}";

#[derive(Serialize)]
struct Answer<'a> {
    format: u8,
    id: &'a str,
    #[serde(flatten)]
    shell: Option<Shell>,
    /// Only without a shell: `null`, so that "none" is a word and not a gap.
    #[serde(rename = "pin", skip_serializing_if = "Option::is_none")]
    none: Option<()>,
}

#[derive(Serialize)]
struct Shell {
    pin: String,
    session: String,
    folder: String,
    home_instead: bool,
    new: bool,
}

/// It stands in a format of tmux, so nothing else than these signs may come.
fn checked(id: &str) -> io::Result<&str> {
    let fits = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    if id.len() == 32 && id.bytes().all(fits) {
        Ok(id)
    } else {
        Err(io::Error::other("an ID has 32 signs of 0-9 and a-f"))
    }
}

/// The shell that this ID has begun, as long as it runs. Whoever has a pane here can write the same mark on another one. So one that is not
/// there exactly once, or stands where no shell is, is an error and never a pane to type into.
fn begun(mux: &Mux, id: &str) -> io::Result<Option<Shell>> {
    let format = format!(
        "#{{?#{{==:#{{{OPTION}}},{id}}},1,0}} #{{?{INSTEAD},1,0}} #{{?pane_start_command,0,1}} {IDENTITY} \
         #{{?{INSTEAD},#{{{INSTEAD}}},#{{s/[\x01-\x1f\x7f]/ /:pane_start_path}}}}\t{PANE_FORMAT}"
    );
    let raw = mux.query(&["-N", "list-panes", "-a", "-F", &format])?;
    let now = lifecycle::now();
    let mut found: Option<Shell> = None;
    for (prefix, entry) in parse_rows(&raw, true)? {
        let mut words = prefix.splitn(5, ' ');
        let mut word = || {
            words
                .next()
                .ok_or_else(|| io::Error::other("invalid pane inventory"))
        };
        let (mark, instead, own, pin, folder) = (word()?, word()?, word()?, word()?, word()?);
        if mark != "1" || entry.dead {
            continue;
        }
        let pin = Pin::parse(pin)?;
        // A window that stands in several sessions is listed in each of them.
        if let Some(before) = &found {
            if Pin::parse(&before.pin)?.same_pane(&pin) {
                continue;
            }
            return Err(io::Error::other("more than one pane has this ID"));
        }
        let shell = own == "1" || detect::launcher::is_shell(entry.pid);
        if !shell || entry.sample || Known::of(&entry, now).agent.is_some() {
            return Err(io::Error::other("the pane with this ID runs no shell"));
        }
        found = Some(Shell {
            pin: pin.encode(),
            session: entry.session_name.into(),
            folder: folder.into(),
            home_instead: instead == "1",
            new: false,
        });
    }
    Ok(found)
}

fn fits(dir: &str) -> bool {
    workspace::usable(dir) && enterable(Path::new(dir))
}

fn home() -> Option<String> {
    env::var("HOME").ok().filter(|home| fits(home))
}

/// Whether the new shell stands at home, though its folder was there a moment ago. tmux goes there without a word when it cannot enter the
/// folder. When it could, the shell stands in it, also when it has gone since.
fn went_home(mux: &Mux, new: &Pin, home: &str) -> bool {
    let ask = [
        "-N",
        "display-message",
        "-p",
        "-t",
        &new.dest(),
        "#{pane_current_path}",
    ];
    let real = |dir: &str| Path::new(dir).canonicalize().ok();
    mux.query(&ask)
        .is_ok_and(|stands| real(&stands).is_some_and(|stands| Some(stands) == real(home)))
}

/// The folder of that pane, or the home folder when no program can begin there any more. `true`: it is the home folder instead.
fn folder(mux: &Mux, pin: &Pin) -> io::Result<(String, bool)> {
    let ask = [
        "-N",
        "display-message",
        "-p",
        "-t",
        &pin.dest(),
        "#{pane_current_path}",
    ];
    let there = mux.query(&ask)?;
    if fits(&there) {
        return Ok((there, false));
    }
    home().map(|home| (home, true)).ok_or_else(|| {
        io::Error::other("neither the folder of that pane nor the home folder can be entered")
    })
}

fn begin(mux: &mut Mux, pin: &Pin, id: &str) -> io::Result<Shell> {
    // From the look for the ID to the new pane, so that two calls with one ID are one behind the other.
    let _lock = Mux::launch_lock()?;
    launch::check_server(mux)?;
    if let Some(shell) = begun(mux, id)? {
        return Ok(shell);
    }
    name::there(mux, pin)?;
    let (mut folder, mut home_instead) = folder(mux, pin)?;
    let session = format!("shell-{}", &id[..8]);
    let (made, cwd) = (format!("={session}:"), literal(&folder));
    let format = format!("#{{session_id}} {IDENTITY}");
    // No server is begun here: one that begins in a call from elsewhere would keep the short PATH of that call. `-E`: nor does the shell get the
    // SSH_AUTH_SOCK of the call, which is gone when the call has ended. The mark in the same breath: a shell without one is found by nobody.
    let mut args = vec![
        "-N",
        "new-session",
        "-d",
        "-E",
        "-s",
        &session,
        "-n",
        "work",
        "-x",
        "120",
        "-y",
        "32",
        "-c",
        &cwd,
        "-P",
        "-F",
        &format,
        ";",
        "set-option",
        "-p",
        "-t",
        &made,
        OPTION,
        id,
    ];
    if home_instead {
        args.extend([";", "set-option", "-p", "-t", &made, INSTEAD, &folder]);
    }
    let said = match mux.query(&args) {
        Ok(said) => said,
        // A call that was ended by force leaves its request with the server, and the lock is free by then. The shell of the same ID can
        // come between our look and our own request, which tmux refuses for its name.
        Err(e) => return begun(mux, id)?.ok_or(e),
    };
    let (sid, new) = said
        .split_once(' ')
        .filter(|(sid, _)| valid_id(sid, '$'))
        .ok_or_else(|| io::Error::other("could not identify the new shell"))?;
    let new = Pin::parse(new)?;
    if !home_instead && !enterable(Path::new(&folder)) {
        // It went in this very moment, before the shell or behind it.
        if let Some(home) = home().filter(|home| went_home(mux, &new, home)) {
            mux.query(&["-N", "set-option", "-p", "-t", &new.dest(), INSTEAD, &home])?;
            (folder, home_instead) = (home, true);
        }
    }
    // From here on the shell is there and can be found. What is missing of its looks is no reason to say something else.
    mux.anchor = Some(format!("{sid}:"));
    if let Err(e) = mux.dress(sid, "1").and_then(|()| mux.open_locked()) {
        eprintln!("kovan: {e}");
    }
    Ok(Shell {
        pin: new.encode(),
        session,
        folder,
        home_instead,
        new: true,
    })
}

pub(super) fn run(mut mux: Mux, op: &str, args: &[&str]) -> io::Result<()> {
    if mux.socket.is_empty() || mux.anchor.is_some() {
        return Err(io::Error::other("say which server: -S SOCKET or -L NAME"));
    }
    let (id, shell) = match (op, args) {
        ("machine-begin", [pin, id]) => {
            let (pin, id) = (Pin::parse(pin)?, checked(id)?);
            (id, Some(begin(&mut mux, &pin, id)?))
        }
        ("machine-begun", [id]) => {
            let id = checked(id)?;
            // Behind a start that is still at work, and not beside it: else "none" would be said of a shell that comes a moment later.
            let _lock = Mux::launch_lock()?;
            launch::check_server(&mux)?;
            (id, begun(&mux, id)?)
        }
        _ => {
            return Err(io::Error::other(
                "use kovan machine-begin PIN ID, or kovan machine-begun ID",
            ))
        }
    };
    let none = shell.is_none().then_some(());
    let answer = Answer {
        format: FORMAT,
        id,
        shell,
        none,
    };
    println!("{}", serde_json::to_string(&answer)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_32_signs_and_nothing_that_a_format_could_read() {
        let good = "0123456789abcdef0123456789abcdef";
        assert_eq!(checked(good).unwrap(), good);
        for bad in [
            "",
            &good[1..],
            &good.to_uppercase(),
            &format!("{good}0"),
            "0123456789abcdef0123456789abcde}",
            "0123456789abcdef0123456789abcde,",
            "#{pid}6789abcdef0123456789abcdef",
        ] {
            assert!(checked(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn none_is_said_and_not_left_out() {
        let id = "0123456789abcdef0123456789abcdef";
        let none = Answer {
            format: 1,
            id,
            shell: None,
            none: Some(()),
        };
        assert_eq!(
            serde_json::to_string(&none).unwrap(),
            format!(r#"{{"format":1,"id":"{id}","pin":null}}"#)
        );
        let shell = Shell {
            pin: "1.2.3.4.5.6".into(),
            session: "shell-01234567".into(),
            folder: "/a \"b\"".into(),
            home_instead: false,
            new: true,
        };
        let one = Answer {
            format: 1,
            id,
            shell: Some(shell),
            none: None,
        };
        assert_eq!(
            serde_json::to_string(&one).unwrap(),
            format!(
                r#"{{"format":1,"id":"{id}","pin":"1.2.3.4.5.6","session":"shell-01234567","folder":"/a \"b\"","home_instead":false,"new":true}}"#
            )
        );
    }
}
