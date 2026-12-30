//! Display-only Flow policy. Each invocation is a fresh process without an agent.
#![cfg(debug_assertions)]
mod common;

use serde_json::Value;
use std::fs::{self, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn room(name: &str) -> common::Root {
    let root = std::env::temp_dir().join(format!("kv-fw-{name}-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let room = common::Root(root);
    for dir in ["etc/kovan", ".config/kovan"] {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(room.0.join(dir))
            .unwrap();
    }
    room
}

fn run(root: &Path, language: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kovan"))
        .env_clear()
        .env("HOME", root)
        .env("PATH", "/usr/bin:/bin")
        .env("KOVAN_TEST_HOME", root)
        .env("KOVAN_TEST_ETC", root.join("etc"))
        .env("KOVAN_STATE_HOME", root.join("state"))
        .env("KOVAN_LANGUAGE", language)
        .arg("-S")
        .arg(root.join("unused"))
        .args(["flow", "garden"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn flow(root: &Path, args: &[&str]) -> Value {
    let result = run(root, "en", args);
    assert!(result.status.success(), "{result:?}");
    serde_json::from_slice(&result.stdout).unwrap()
}

fn settings(root: &Path, file: &str, text: &str) {
    let path = root.join(file).join("settings.toml");
    fs::write(&path, text).unwrap();
    fs::set_permissions(path, Permissions::from_mode(0o600)).unwrap();
}

const OWNER: &str = "etc/kovan";
const PERSON: &str = ".config/kovan";
const ON: &str = "[flow]\nauto_wake = true\nrevision = 7\n";
const OFF: &str = "[flow]\nauto_wake = false\n";

#[test]
fn flow_queue_reason_is_independent_of_wake() {
    let home = room("queue");
    let h = &home.0;
    flow(h, &["submit", "guide", "author", "review", "Guide"]);
    for (setting, wake) in [(OFF, "owner_off"), (ON, "held_backlog")] {
        settings(h, OWNER, setting);
        let data = flow(h, &["status"]);
        let shown = flow(h, &["show", "guide"]);
        for entry in [&data["jobs"][0], &data["waiting"][0], &shown] {
            assert_eq!(entry["wait_reason"], "no_worker");
            assert_eq!(entry["wake"]["reason"], wake);
        }
        for (lang, reason, label) in [
            ("en", "No worker for this skill", "Wake:"),
            ("tr", "Bu beceriye sahip çalışan yok", "Uyandırma:"),
        ] {
            let out = run(h, lang, &["desk"]);
            assert!(out.status.success());
            let text = String::from_utf8(out.stdout).unwrap();
            assert!(text.contains(reason) && text.contains(label), "{text}");
        }
    }
    flow(h, &["cancel", "guide", "author", "1"]);
    let closed = flow(h, &["status"]);
    assert!(closed["jobs"][0]["wait_reason"].is_null());
    assert_eq!(closed["waiting"], serde_json::json!([]));
    let text = String::from_utf8(run(h, "en", &["desk"]).stdout).unwrap();
    assert!(
        !text.contains("Requested") && !text.contains("Wake:"),
        "{text}"
    );
}

#[test]
fn flow_owner_and_quota_precedence() {
    let home = room("precedence");
    let h = &home.0;
    let policy = || flow(h, &["status"])["auto_wake"].clone();
    assert_eq!(policy()["reason"], "owner_unset");
    settings(h, PERSON, ON);
    assert_eq!(policy()["on"], false);
    settings(h, OWNER, OFF);
    assert_eq!(policy()["reason"], "owner_off");
    settings(h, OWNER, ON);
    assert_eq!(policy()["on"], true);
    assert_eq!(policy()["delivery_enabled"], false);
    settings(h, PERSON, OFF);
    assert_eq!(policy()["reason"], "personal_off");
    fs::write(h.join(OWNER).join("QUOTA-STOP"), "").unwrap();
    assert_eq!(policy()["reason"], "quota_stop");
    let job = flow(
        h,
        &["submit", "blocked", "author", "review", "Recorded even now"],
    );
    assert_eq!(job["state"], "waiting");
    assert_eq!(job["wake"]["reason"], "quota_stop");
}

#[test]
fn flow_unreadable_owner_still_records() {
    let home = room("unreadable");
    let h = &home.0;
    settings(h, OWNER, ON);
    let path = h.join(OWNER).join("settings.toml");
    fs::set_permissions(&path, Permissions::from_mode(0o000)).unwrap();
    let result = run(
        h,
        "en",
        &["submit", "draft", "author", "review", "Keep the draft"],
    );
    fs::write(h.join(PERSON).join("QUOTA-STOP"), "").unwrap();
    assert_eq!(flow(h, &["status"])["auto_wake"]["reason"], "quota_stop");
    fs::set_permissions(path, Permissions::from_mode(0o600)).unwrap();
    assert!(result.status.success());
    let value: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(value["wake"]["reason"], "owner_unreadable");
    assert_eq!(flow(h, &["show", "draft"])["wake"]["held"], true);
}

#[test]
fn flow_tick_holds_pending_work_when_the_switch_changes() {
    let home = room("paused");
    let h = &home.0;
    settings(h, OWNER, ON);
    let job = flow(h, &["submit", "one", "author", "review", "First"]);
    assert_eq!(job["wake"]["held"], false);
    let key = job["wake"]["key"].as_str().unwrap();
    settings(h, PERSON, OFF);
    assert_eq!(flow(h, &["tick"])["jobs"][0]["wake"]["held"], true);
    settings(h, PERSON, ON);
    settings(h, OWNER, &format!("{ON}[flow.tasks]\n\"{key}\" = \"P0\"\n"));
    let data = flow(h, &["status"]);
    assert_eq!(data["auto_wake"]["personal_on_ignored"], true);
    assert_eq!(data["jobs"][0]["wake"]["reason"], "held_backlog");
    let settings = Command::new(env!("CARGO_BIN_EXE_kovan"))
        .env_clear()
        .env("KOVAN_TEST_HOME", h)
        .env("KOVAN_TEST_ETC", h.join("etc"))
        .args(["settings", "--json"])
        .output()
        .unwrap();
    assert!(settings.status.success(), "{settings:?}");
    let page: Value = serde_json::from_slice(&settings.stdout).unwrap();
    assert_eq!(page["flow_auto_wake"], data["auto_wake"]);
}

#[test]
fn flow_off_backlog_and_individual_release_survive_restart() {
    let home = room("backlog");
    let h = &home.0;
    settings(h, OWNER, OFF);
    let a = flow(
        h,
        &[
            "submit",
            "one",
            "author",
            "review",
            "First",
            "--priority",
            "P0",
        ],
    );
    let b = flow(h, &["submit", "two", "author", "review", "Second"]);
    let key = a["wake"]["key"].as_str().unwrap();
    let other = b["wake"]["key"].as_str().unwrap();
    let on = format!("{ON}[flow.tasks]\n\"{key}\" = \"P0\"\n\"{other}\" = \"P1\"\n");
    settings(h, OWNER, &on);
    assert_eq!(flow(h, &["show", "one"])["wake"]["reason"], "held_backlog");
    settings(
        h,
        OWNER,
        &on.replace(
            "[flow.tasks]",
            &format!("released = [\"{key}\"]\n[flow.tasks]"),
        ),
    );
    let tick = flow(h, &["tick"]);
    assert_eq!(tick["jobs"][0]["wake"]["reason"], "preview_only");
    assert_eq!(tick["jobs"][1]["wake"]["reason"], "held_backlog");
    assert_eq!(tick["waiting"][0]["wake"]["delivery_enabled"], false);
    for id in ["one", "two"] {
        let job = flow(h, &["show", id]);
        assert_eq!(job["state"], "waiting");
        assert_eq!(job["events"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn flow_retry_needs_a_new_decision() {
    let home = room("retry");
    let h = &home.0;
    let args = [
        "submit",
        "first",
        "author",
        "review",
        "A task",
        "--priority",
        "P0",
    ];
    let job = flow(h, &args);
    let key = job["wake"]["key"].as_str().unwrap();
    settings(
        h,
        OWNER,
        &format!("{ON}released = [\"{key}\"]\n[flow.tasks]\n\"{key}\" = \"P1\"\n"),
    );
    assert_eq!(flow(h, &args)["wake"]["reason"], "preview_only");
    let closed = flow(h, &["cancel", "first", "author", "1"]);
    assert_eq!(closed["wake"]["reason"], "not_waiting");
    let new = flow(h, &["retry", "first", "author", "1", "second"]);
    assert_ne!(new["wake"]["key"], key);
    assert_eq!(new["wake"]["requested"], "P0");
    assert!(new["wake"]["in_force"].is_null());
    assert_eq!(new["wake"]["reason"], "held_backlog");
    assert_eq!(
        flow(h, &["status"])["priority_review"],
        serde_json::json!(["second"])
    );
}

#[test]
fn flow_priority_is_the_owners_decision() {
    let home = room("levels");
    let h = &home.0;
    settings(h, OWNER, ON);
    let mut owner = format!("{ON}[flow.tasks]\n");
    let levels = ["P0", "P1", "P2", "P3"];
    for level in levels {
        let args = [
            "submit",
            level,
            "author",
            "review",
            "A request",
            "--priority",
            "P0",
        ];
        let first = flow(h, &args);
        assert_eq!(first["wake"]["requested"], "P0");
        assert!(first["wake"]["in_force"].is_null());
        assert_eq!(first["wake"]["reason"], "priority_unknown");
        let key = first["wake"]["key"].as_str().unwrap();
        assert_eq!(flow(h, &args)["wake"]["key"], key);
        owner += &format!("\"{key}\" = \"{level}\"\n");
    }
    let none = flow(h, &["submit", "none", "author", "review", "No request"]);
    let key = none["wake"]["key"].as_str().unwrap();
    settings(h, PERSON, &format!("[flow.tasks]\n\"{key}\" = \"P0\"\n"));
    settings(h, OWNER, &owner);
    let data = flow(h, &["status"]);
    for (i, level) in levels.iter().enumerate() {
        let wake = &data["jobs"][i]["wake"];
        assert_eq!(wake["in_force"], *level);
        assert_eq!(wake["requested"], "P0");
        assert_eq!(wake["source"], "owner");
        assert_eq!(
            wake["reason"],
            if i < 2 {
                "preview_only"
            } else {
                "below_priority_floor"
            }
        );
        assert_eq!(wake["delivery_enabled"], false);
        assert_eq!(*wake, flow(h, &["show", level])["wake"]);
    }
    assert_eq!(data["auto_wake"]["revision"], 7);
    assert_eq!(data["priority_review"], serde_json::json!(["none"]));
    let args = [
        "submit",
        "P0",
        "author",
        "review",
        "A request",
        "--priority",
        "P2",
    ];
    assert!(!run(h, "en", &args).status.success());
    let rule = format!("[[flow.rules]]\npriority=\"P1\"\ntasks=[\"{key}\"]\n");
    settings(h, OWNER, &format!("{owner}{rule}"));
    assert_eq!(flow(h, &["show", "none"])["wake"]["source"], "rule");
    settings(h, OWNER, &format!("{owner}{rule}{rule}"));
    assert_eq!(
        flow(h, &["show", "none"])["wake"]["reason"],
        "priority_conflict"
    );
    for (lang, notice) in [
        ("en", "No automatic wake"),
        ("tr", "Otomatik uyandırma yok"),
    ] {
        let out = run(h, lang, &["desk"]);
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains(notice) && text.contains("P3"), "{text}");
        let preview = if lang == "tr" {
            "Alıcı hazırsa uyandırırdı"
        } else {
            "Would wake a ready recipient"
        };
        assert_eq!(text.matches(preview).count(), 2, "{text}");
    }
}
