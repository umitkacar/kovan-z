//! A server with a name lies in the folder of TMUX_TMPDIR. When that folder is not there, tmux takes /tmp without a word, and there
//! stands the server of every day. KOVAN asks nobody then and says what is wrong. Where it asks, it asks the one that tmux would.
#![cfg(unix)]

mod common;
mod named;

use named::{text, tmux, Place, KOVAN};
use std::{
    ffi::{OsStr, OsString},
    fs, thread,
    time::{Duration, Instant},
};

#[test]
fn a_named_server_is_asked_in_its_own_folder_or_not_at_all() {
    let Some(place) = Place::new("named") else {
        return;
    };
    let (name, root) = (&place.name, &place.root);
    let start = |folder: Option<&OsStr>, session| place.start(folder, session);
    let kovan = |folder: Option<&OsStr>, words: &[&str], more: &[(&str, &str)]| {
        place.kovan(folder, words, more)
    };
    let named = |words: &[&'static str]| [&["-L", name.as_str()], words].concat();
    let names = named(&["inbox", "--all", "--json"]);

    // The one that must not be asked: it stands where tmux goes when the folder has gone.
    let usual = start(None, "usual");
    let found = kovan(None, &names, &[]);
    assert!(text(&found.stdout).contains("usual"), "{found:?}");

    let file = root.0.join("file");
    fs::write(&file, "").unwrap();
    let wrong = [
        (root.0.join("gone").into_os_string(), "names no folder: "),
        (file.into_os_string(), "names no folder: "),
        (OsString::new(), "is empty"),
    ];
    for (folder, words) in &wrong {
        for way in [&[][..], &[("KOVAN_ASK_BY_PROGRAM", "1")]] {
            for asks in [
                named(&["list"]),
                named(&["-t", "usual", "list"]),
                named(&["start", "--detach", "new"]),
                named(&["kept", "--json"]),
                named(&["snapshot"]),
                // Without a name, and in no pane: the server that is called "default".
                vec!["list"],
            ] {
                let said = kovan(Some(folder), &asks, way);
                let why = text(&said.stderr);
                assert!(!said.status.success(), "{folder:?} {asks:?}: {said:?}");
                assert!(
                    why.contains(&format!("TMUX_TMPDIR {words}")),
                    "{folder:?} {asks:?}: {why}"
                );
                assert!(said.stdout.is_empty(), "{folder:?} {asks:?}: {said:?}");
            }
        }
        // The inbox reports what it could not read, as with every server that does not answer. It names no session.
        let report = kovan(Some(folder), &names, &[]);
        assert!(!report.status.success(), "{folder:?}: {report:?}");
        assert!(
            !text(&report.stdout).contains("usual"),
            "{folder:?}: {report:?}"
        );
        // In a pane tmux takes the server around it, whatever the folder.
        let around = format!("{},1,0", usual.socket.display());
        let inside = kovan(Some(folder), &names[2..], &[("TMUX", &around)]);
        assert!(
            text(&inside.stdout).contains("usual"),
            "{folder:?}: {inside:?}"
        );
    }
    let sessions = tmux()
        .arg("-S")
        .arg(&usual.socket)
        .args(["list-sessions", "-F", "#{session_name}"])
        .output()
        .unwrap();
    assert_eq!(text(&sessions.stdout), "usual\n");

    // Home would paint a list that stays empty. A person who types `kovan` reads why instead, in the terminal.
    let line = format!(
        "env -u TMUX -u TMUX_PANE HOME='{0}' XDG_STATE_HOME='{0}' TMUX_TMPDIR='{0}/gone' '{KOVAN}'; exec cat",
        root.0.display()
    );
    let ask = |words: &[&str]| {
        let mut core = tmux();
        text(
            &core
                .arg("-S")
                .arg(&usual.socket)
                .args(words)
                .output()
                .unwrap()
                .stdout,
        )
    };
    let pane = ask(&["new-window", "-dP", "-F", "#D", "-t", "=usual:", &line]);
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let shown = ask(&["capture-pane", "-pJ", "-t", pane.trim_end()]);
        if shown.starts_with("kovan: TMUX_TMPDIR names no folder: ") {
            break;
        }
        assert!(Instant::now() < end, "{shown}");
        thread::sleep(Duration::from_millis(50));
    }

    // A folder that is there: the same server as tmux has.
    let own = start(Some(root.0.as_os_str()), "own");
    assert!(own.socket.starts_with(fs::canonicalize(&root.0).unwrap()));
    let found = kovan(Some(root.0.as_os_str()), &names, &[]);
    let found = text(&found.stdout);
    assert!(found.contains("own") && !found.contains("usual"), "{found}");
}
