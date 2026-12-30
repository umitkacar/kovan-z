//! Language is local to an account and has no effect on the settings switches.
#![cfg(debug_assertions)]
mod common;

use serde_json::{json, Value};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::process::{Command, Stdio};

#[test]
fn language_checks_the_settings_folder_inside_a_shared_base() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("kv-language-base-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let home = common::Root(root);
    let base = home.0.join(".config");
    fs::create_dir(&base).unwrap();
    fs::set_permissions(&base, Permissions::from_mode(0o775)).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kovan"))
            .env_clear()
            .env("KOVAN_TEST_HOME", &home.0)
            .env("KOVAN_TEST_ETC", home.0.join("etc"))
            .env("KOVAN_LANGUAGE", "en")
            .arg("language")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };
    let imported = run(&["--if-unset", "tr"]);
    assert!(imported.status.success(), "{imported:?}");
    let file = base.join("kovan/language");
    assert_eq!(fs::read(&file).unwrap(), b"tr\n");
    let report: Value = serde_json::from_slice(&run(&["--json"]).stdout).unwrap();
    assert_eq!(report["choice"], "tr");
    assert_eq!(report["language"], "en");
    let saved = run(&["tr"]);
    assert!(saved.status.success());
    assert!(String::from_utf8(saved.stdout)
        .unwrap()
        .contains("takes precedence"));
    fs::set_permissions(base.join("kovan"), Permissions::from_mode(0o775)).unwrap();
    let refused = run(&["en"]);
    assert_eq!(refused.status.code(), Some(1));
    for message in [refused.stderr, run(&[]).stdout] {
        let text = String::from_utf8(message).unwrap();
        assert!(text.contains("~/.config/kovan ·"), "{text}");
    }
    assert_eq!(fs::read(file).unwrap(), b"tr\n");
}

#[test]
fn language_survives_new_processes_and_a_second_migration() {
    let root = std::env::temp_dir().join(format!("kv-language-{}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .unwrap();
    let home = common::Root(root);
    let run = |locale: &str, variable: &str, args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_kovan"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("KOVAN_TEST_HOME", &home.0)
            .env("KOVAN_TEST_ETC", home.0.join("etc"))
            .env("KOVAN_LANGUAGE", variable)
            .env("LANG", locale)
            .stdin(Stdio::null())
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let report = |locale, variable| {
        serde_json::from_str::<Value>(&run(locale, variable, &["language", "--json"])).unwrap()
    };
    let file = home.0.join(".config/kovan/language");
    for locale in ["tr_TR.UTF-8", "de_DE.UTF-8", "en_US.UTF-8"] {
        assert_eq!(
            report(locale, ""),
            json!({
                "language":"en", "decided_by":"default", "choice":null, "fault":null
            })
        );
    }
    assert!(!file.exists());
    let switches = run("C", "", &["settings", "--json"]);
    run("C", "", &["language", "--if-unset", "tr"]);
    run("C", "", &["language", "--if-unset", "en"]);
    assert_eq!(std::fs::read(&file).unwrap(), b"tr\n");
    assert_eq!(file.metadata().unwrap().mode() & 0o777, 0o600);
    assert_eq!(report("C", "")["language"], "tr");
    assert_eq!(
        report("C", "en"),
        json!({
            "language":"en", "decided_by":"variable", "choice":"tr", "fault":null
        })
    );
    assert_eq!(run("C", "", &["settings", "--json"]), switches);
    assert!(run("C", "", &["language", "system"]).contains("kovan start NAME"));
    assert_eq!(report("tr_TR", "")["language"], "tr");
    assert_eq!(report("de_DE", "")["language"], "en");
    assert_eq!(report("de_DE", "")["decided_by"], "choice");
    run("tr_TR", "tr", &["language", "en"]);
    assert_eq!(report("tr_TR", "")["language"], "en");
    assert_eq!(report("tr_TR", "tr")["language"], "tr");
}
