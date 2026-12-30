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

// Exercise the coordinator's actual wire reply, including its request echo.
fn remote(root: &Path, action: &[&str]) -> Value {
    use std::io::Write;
    let request = [&["garden"][..], action].concat();
    let mut child = Command::new(env!("CARGO_BIN_EXE_kovan"))
        .env_clear()
        .env("HOME", root)
        .env("PATH", "/usr/bin:/bin")
        .env("KOVAN_TEST_HOME", root)
        .env("KOVAN_TEST_ETC", root.join("etc"))
        .env("KOVAN_STATE_HOME", root.join("state"))
        .arg("-S")
        .arg(root.join("unused"))
        .arg("machine-flow")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&request).unwrap())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(
        out.stdout.len() <= 4 * 1024 * 1024,
        "wire reply: {} bytes",
        out.stdout.len()
    );
    let mut answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(answer["version"], 1);
    assert_eq!(answer["request"], serde_json::json!(request));
    assert!(answer.get("refused").is_none(), "{answer}");
    answer["reply"].take()
}

#[test]
fn remote_status_bounds_every_page_and_keeps_all_waits() {
    let home = room("remote-status");
    let h = &home.0;
    flow(h, &["submit", "t0001", "alice", "review", "Guide"]);
    let path = h.join("state/flow-v1.json");
    let mut db: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let first = db["jobs"][0].clone();
    let expected: Vec<_> = (1..=5000).map(|n| format!("t{n:04}")).collect();
    db["jobs"] = Value::Array(
        expected
            .iter()
            .map(|id| {
                let mut job = first.clone();
                job["id"] = id.clone().into();
                job
            })
            .collect(),
    );
    let original = serde_json::to_vec(&db).unwrap();
    fs::write(&path, &original).unwrap();
    let file = h.join("machines.toml");
    fs::write(
        &file,
        format!(
            "[[machine]]\nname=\"local\"\nsocket=\"{}\"\n",
            h.join("unused").display()
        ),
    )
    .unwrap();
    let via = |op: &str, lang: &str| {
        Command::new(env!("CARGO_BIN_EXE_kovan"))
            .env_clear()
            .env("HOME", h)
            .env("PATH", "/usr/bin:/bin")
            .env("KOVAN_TEST_HOME", h)
            .env("KOVAN_TEST_ETC", h.join("etc"))
            .env("KOVAN_STATE_HOME", h.join("state"))
            .env("KOVAN_LANGUAGE", lang)
            .args(["flow", "--via"])
            .arg(&file)
            .args(["local", "garden", op])
            .output()
            .unwrap()
    };
    let status = via("status", "en");
    if !status.status.success() {
        eprintln!("via status: {}", String::from_utf8_lossy(&status.stderr));
    }
    let mut reply = remote(h, &["status"]);
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&status.stdout).unwrap()["more"],
        true
    );
    assert_eq!(reply["more"], true);
    let mut ids = Vec::new();
    let mut waits = Vec::new();
    let mut review = Vec::new();
    let mut page = 1;
    loop {
        for job in reply["jobs"].as_array().unwrap() {
            assert_eq!(job["wait_reason"], "no_worker");
            assert_eq!(job["wake"]["delivery_enabled"], false);
            ids.push(job["id"].as_str().unwrap().to_owned());
        }
        for wait in reply["waiting"].as_array().unwrap() {
            waits.push(wait["id"].as_str().unwrap().to_owned());
        }
        for id in reply["priority_review"].as_array().unwrap() {
            review.push(id.as_str().unwrap().to_owned());
        }
        if reply["more"] == false {
            break;
        }
        page += 1;
        assert!(page <= 50);
        assert_eq!(reply["next_page"], page);
        reply = remote(h, &["status", "--page", &page.to_string()]);
    }
    assert_eq!(ids, expected);
    assert_eq!(waits, expected);
    assert_eq!(review, expected);
    assert_eq!(remote(h, &["show", "t5000"])["title"], "Guide");
    for lang in ["en", "tr"] {
        let desk = via("desk", lang);
        assert!(
            desk.status.success(),
            "{}",
            String::from_utf8_lossy(&desk.stderr)
        );
        assert!(String::from_utf8(desk.stdout)
            .unwrap()
            .contains("status --page 2"));
    }
    assert_eq!(fs::read(path).unwrap(), original);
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
