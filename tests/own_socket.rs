//! KOVAN_SERVER_SOCKET: the server that KOVAN begins for itself stands at this very socket, with all that it gives to a server of its own.
//! A program that keeps a KOVAN of its own beside the user's changes nothing then that the shells in it read.
#![cfg(unix)]

mod common;
mod named;

use named::{text, tmux, Place};
use std::{fs, os::unix::fs::DirBuilderExt, path::Path};

/// What tmux says at that socket, or nothing when nobody stands there.
fn asked(socket: &Path, words: &[&str]) -> Option<String> {
    let said = tmux().arg("-S").arg(socket).args(words).output().unwrap();
    said.status.success().then(|| text(&said.stdout))
}

struct Ends<'a>(&'a Path);

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        let _ = tmux().arg("-S").arg(self.0).arg("kill-server").output();
    }
}

#[test]
fn the_server_of_kovan_stands_where_its_variable_says() {
    let Some(place) = Place::new("own") else {
        return;
    };
    let root = &place.root.0;
    // Where `-L kovan` would go: a folder of this test, so no server of the user is touched when this is red.
    let usual = root.join("usual");
    let private = root.join("p");
    fs::create_dir(&usual).unwrap();
    fs::DirBuilder::new().mode(0o700).create(&private).unwrap();
    let own = private.join("s");
    let _end = Ends(&own);
    let by_name = usual.join(format!("tmux-{}/kovan", rustix::process::getuid().as_raw()));
    let _end_too = Ends(&by_name);
    let own_words = own.to_str().unwrap();
    let start = |socket: &str, name: &str| {
        place.kovan(
            Some(usual.as_os_str()),
            &["start", "--detach", name],
            &[
                ("KOVAN_SERVER_SOCKET", socket),
                ("XDG_STATE_HOME", "/as/it/was"),
            ],
        )
    };

    let made = start(own_words, "one");
    assert!(made.status.success(), "{made:?}");
    let sessions = asked(&own, &["list-sessions", "-F", "#{session_name}"]);
    assert_eq!(sessions.as_deref(), Some("one\n"));
    assert!(!by_name.exists(), "the usual server was begun");

    // A second one goes to the same server, and it is a server of KOVAN's own and no bare tmux.
    let made = start(own_words, "two");
    assert!(made.status.success(), "{made:?}");
    assert_eq!(
        asked(&own, &["list-sessions", "-F", "x"]).as_deref(),
        Some("x\nx\n")
    );
    let folder = root.join("bare");
    fs::DirBuilder::new().mode(0o700).create(&folder).unwrap();
    let bare = place.start(Some(folder.as_os_str()), "bare");
    let options = ["show-options", "-g"];
    assert_ne!(asked(&own, &options), asked(&bare.socket, &options));

    // What the shells in it read is as it was given.
    let surroundings = asked(&own, &["show-environment", "-g"]).unwrap();
    assert!(
        surroundings.contains("XDG_STATE_HOME=/as/it/was\n"),
        "{surroundings}"
    );
    assert!(
        surroundings.contains(&format!("TMUX_TMPDIR={}\n", usual.display())),
        "{surroundings}"
    );

    // A wrong value begins nothing, there or in the usual place.
    let open = root.join("open");
    fs::create_dir(&open).unwrap();
    fs::set_permissions(&open, std::os::unix::fs::PermissionsExt::from_mode(0o777)).unwrap();
    let open = open.join("s");
    for wrong in ["", "s", "./s", open.to_str().unwrap(), "/nowhere/at/all/s"] {
        let said = start(wrong, "wrong");
        let why = text(&said.stderr);
        assert!(!said.status.success(), "{wrong:?}: {said:?}");
        assert!(why.contains("KOVAN_SERVER_SOCKET"), "{wrong:?}: {why}");
    }
    assert!(!by_name.exists() && !open.exists());

    // Without it all is as before.
    let made = place.kovan(
        Some(usual.as_os_str()),
        &["start", "--detach", "usual"],
        &[],
    );
    assert!(made.status.success(), "{made:?}");
    assert!(by_name.exists());

    // The list for a program and the start screen shows the own server, and not the one of every day beside it.
    let groups = root.join("groups.toml");
    fs::write(&groups, "[[group]]\nname = 'work'\nsession = 'one'\n").unwrap();
    let list = ["home", "--groups", groups.to_str().unwrap(), "--json"];
    let sessions = |more: &[(&str, &str)]| {
        let said = place.kovan(Some(usual.as_os_str()), &list, more);
        assert!(said.status.success(), "{said:?}");
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&said.stdout).unwrap();
        let names = rows
            .iter()
            .map(|row| row["session"].as_str().unwrap().to_owned());
        names.collect::<Vec<_>>()
    };
    let every_day = usual.join(format!(
        "tmux-{}/default",
        rustix::process::getuid().as_raw()
    ));
    let _end_day = Ends(&every_day);
    let day = [
        "-f",
        "/dev/null",
        "new-session",
        "-d",
        "-s",
        "day",
        "/bin/cat",
    ];
    assert!(asked(&every_day, &day).is_some());
    assert_eq!(sessions(&[]), ["day", "usual"]);
    assert_eq!(
        sessions(&[("KOVAN_SERVER_SOCKET", own_words)]),
        ["one", "two"]
    );

    // A server that is brought back there is one of KOVAN's own again: it reads no settings of the person.
    let state = root.join("state");
    fs::DirBuilder::new().mode(0o700).create(&state).unwrap();
    fs::write(root.join(".tmux.conf"), "set -g status-left MINE\n").unwrap();
    let there = |words: &[&str]| {
        let words = [&["-S", own_words], words].concat();
        let more = [
            ("KOVAN_SERVER_SOCKET", own_words),
            ("KOVAN_STATE_HOME", state.to_str().unwrap()),
        ];
        let said = place.kovan(Some(usual.as_os_str()), &words, &more);
        assert!(said.status.success(), "{words:?}: {said:?}");
    };
    there(&["-t", "one", "save-workspace", "kept"]);
    let left = ["show-options", "-gv", "status-left"];
    let before = asked(&own, &left);
    assert!(before.is_some() && asked(&own, &["kill-server"]).is_some());
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while asked(&own, &["list-sessions"]).is_some() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    there(&["recover-workspace", "kept", "back", "--json"]);
    assert_eq!(asked(&own, &left), before);

    // A program can look first whether this KOVAN knows the two places.
    let known = place.kovan(None, &["check-up", "--json"], &[]);
    let known: serde_json::Value = serde_json::from_slice(&known.stdout).unwrap();
    assert_eq!(
        known["places"],
        serde_json::json!(["KOVAN_STATE_HOME", "KOVAN_SERVER_SOCKET"])
    );
}
