//! KOVAN_STATE_HOME: a place for the state of KOVAN alone. What an outer program sets for KOVAN does not have to change where the
//! shells below it keep their own files. A value that is no whole path is refused: another place without a word would be the journal
//! of somebody else.
#![cfg(unix)]

mod common;

use std::{
    ffi::OsStr,
    fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::Path,
    process::{Command, Output},
};

fn submit(home: &Path, own: Option<&OsStr>, usual: Option<&OsStr>, job: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kovan"));
    for name in ["TMUX", "TMUX_PANE", "KOVAN_STATE_HOME", "XDG_STATE_HOME"] {
        command.env_remove(name);
    }
    command.env("HOME", home).current_dir(home);
    if let Some(own) = own {
        command.env("KOVAN_STATE_HOME", own);
    }
    if let Some(usual) = usual {
        command.env("XDG_STATE_HOME", usual);
    }
    let words = ["flow", "studio", "submit", job, "owner", "verify", "Docs"];
    command.arg("-S").arg(home.join("no-server")).args(words);
    command.output().unwrap()
}

fn jobs(folder: &Path) -> String {
    fs::read_to_string(folder.join("flow-v1.json")).unwrap_or_default()
}

#[test]
fn the_state_of_kovan_goes_where_its_own_variable_says() {
    let root = std::env::temp_dir().join(format!("kv-st-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let root = common::Root(root);
    let usual = root.0.join("usual");
    let own = root.0.join("a place of its own");
    let done = |out: Output| assert!(out.status.success(), "{out:?}");

    // Without it everything is as it was.
    done(submit(&root.0, None, None, "home"));
    done(submit(&root.0, None, Some(usual.as_ref()), "usual"));
    let at_home = root.0.join(".local/state/kovan");
    assert!(jobs(&at_home).contains("\"home\""));
    assert!(jobs(&usual.join("kovan")).contains("\"usual\""));

    // It is the folder itself, it is private, and it goes before the other one.
    done(submit(
        &root.0,
        Some(own.as_ref()),
        Some(usual.as_ref()),
        "own",
    ));
    assert!(jobs(&own).contains("\"own\""));
    assert!(!jobs(&own).contains("\"usual\""));
    assert!(!jobs(&usual.join("kovan")).contains("\"own\""));
    let mode = fs::metadata(&own).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);

    // A wrong value writes nowhere, not even where the state lies without it.
    let before = [jobs(&at_home), jobs(&usual.join("kovan")), jobs(&own)];
    for wrong in ["", "relative", "./relative", "~/state"] {
        let out = submit(&root.0, Some(wrong.as_ref()), Some(usual.as_ref()), "wrong");
        assert!(!out.status.success(), "{wrong:?}: {out:?}");
        let why = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(why.contains("KOVAN_STATE_HOME"), "{wrong:?}: {why}");
        assert!(out.stdout.is_empty(), "{wrong:?}: {out:?}");
    }
    let after = [jobs(&at_home), jobs(&usual.join("kovan")), jobs(&own)];
    assert_eq!(before, after);
    assert!(!root.0.join("relative").exists());
    assert!(!root.0.join("~").exists());
}
