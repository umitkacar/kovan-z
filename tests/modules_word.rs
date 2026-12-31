//! `kovan modules --json` asks no server, so it answers in a pane as it does outside one.
#![cfg(target_os = "linux")]
mod common;

use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::process::{Command, Output};

fn kovan(home: &common::Root, pane: Option<&str>, args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_kovan"));
    cmd.env_remove("TMUX")
        .env_remove("TMUX_PANE")
        .env("TMUX_TMPDIR", &home.0)
        .env("KOVAN_TEST_HOME", &home.0)
        .args(args);
    if let Some(pane) = pane {
        cmd.env("TMUX", "/nowhere/kovan,1,0").env("TMUX_PANE", pane);
    }
    cmd.output().unwrap()
}

#[test]
fn a_pane_is_no_reason_not_to_answer() {
    let root = std::env::temp_dir().join(format!("kv-mw-{}", std::process::id()));
    DirBuilder::new().mode(0o700).create(&root).unwrap();
    let home = common::Root(root);
    let outside = kovan(&home, None, &["modules", "--json"]);
    assert!(outside.status.success(), "{outside:?}");
    assert!(outside.stdout.starts_with(b"["), "{outside:?}");
    let inside = kovan(&home, Some("%42"), &["modules", "--json"]);
    assert!(inside.status.success(), "{inside:?}");
    assert_eq!(inside.stdout, outside.stdout);
    // Whoever names a server or a session means something that this command does not have.
    for named in [
        &["-S", "/nowhere/kovan"][..],
        &["-L", "nobody"],
        &["-t", "desk"],
    ] {
        let words = [named, &["modules", "--json"]].concat();
        let refused = kovan(&home, Some("%42"), &words);
        assert!(!refused.status.success(), "{words:?}: {refused:?}");
        assert!(refused.stdout.is_empty(), "{words:?}: {refused:?}");
    }
}

#[test]
fn a_count_is_asked_with_whole_words() {
    let root = std::env::temp_dir().join(format!("kv-mc-{}", std::process::id()));
    DirBuilder::new().mode(0o700).create(&root).unwrap();
    let home = common::Root(root);
    // Nobody has added one: that is an error, and no zero.
    for pane in [None, Some("%42")] {
        let none = kovan(&home, pane, &["modules", "count", "mesh-sundial", "--json"]);
        assert_eq!(none.status.code(), Some(1), "{none:?}");
        assert!(none.stdout.is_empty(), "{none:?}");
        let why = String::from_utf8_lossy(&none.stderr).into_owned();
        assert!(why.contains("mesh-sundial does not stand in it"), "{why}");
    }
    for wrong in [
        &["chat"][..],
        &["mesh-Sundial"],
        &["mesh-sundial", "--as", "-x"],
        &["mesh-sundial", "--as", "a b"],
        &["mesh-sundial", "--as", ""],
    ] {
        let words = [&["modules", "count"], wrong, &["--json"]].concat();
        let refused = kovan(&home, None, &words);
        assert_eq!(refused.status.code(), Some(2), "{words:?}: {refused:?}");
        assert!(refused.stdout.is_empty(), "{words:?}: {refused:?}");
    }
    for unfinished in [
        &["modules", "count", "mesh-sundial"][..],
        &["modules", "count", "--json"],
        &["modules", "count", "mesh-sundial", "--as", "--json"],
        &[
            "modules",
            "count",
            "mesh-sundial",
            "--as",
            "a",
            "b",
            "--json",
        ],
    ] {
        let refused = kovan(&home, None, unfinished);
        assert!(!refused.status.success(), "{unfinished:?}: {refused:?}");
        assert!(refused.stdout.is_empty(), "{unfinished:?}: {refused:?}");
    }
}

#[test]
fn the_numbers_of_a_whole_module_are_asked_for_all_names_together() {
    for word in ["questions", "turns", "recent"] {
        asked_for_all_names_together(word);
    }
}

fn asked_for_all_names_together(word: &str) {
    let root = std::env::temp_dir().join(format!("kv-m{word}-{}", std::process::id()));
    DirBuilder::new().mode(0o700).create(&root).unwrap();
    let home = common::Root(root);
    // Nobody has added one: that is an error, and no zero.
    for pane in [None, Some("%42")] {
        let words = ["modules", word, "mesh-sundial", "--json"];
        let none = kovan(&home, pane, &words);
        assert_eq!(none.status.code(), Some(1), "{none:?}");
        assert!(none.stdout.is_empty(), "{none:?}");
        let why = String::from_utf8_lossy(&none.stderr).into_owned();
        assert!(why.contains("mesh-sundial does not stand in it"), "{why}");
    }
    for wrong in [
        &["chat"][..],
        &["mesh-Sundial"],
        &["--as", "codex"],
        &["mesh-sundial", "--as", "codex"],
        &["mesh-sundial", "more"],
    ] {
        let words = [&["modules", word], wrong, &["--json"]].concat();
        let refused = kovan(&home, None, &words);
        assert_eq!(refused.status.code(), Some(2), "{words:?}: {refused:?}");
        assert!(refused.stdout.is_empty(), "{words:?}: {refused:?}");
        let why = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(why.contains("of all names together"), "{words:?}: {why}");
    }
    for unfinished in [
        &["modules", word, "mesh-sundial"][..],
        &["modules", word, "--json"],
        &["-L", "nobody", "modules", word, "mesh-sundial", "--json"],
    ] {
        let refused = kovan(&home, None, unfinished);
        assert!(!refused.status.success(), "{unfinished:?}: {refused:?}");
        assert!(refused.stdout.is_empty(), "{unfinished:?}: {refused:?}");
    }
}
