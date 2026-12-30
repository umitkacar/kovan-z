//! Flow can describe automatic wake policy. This build has no automatic wake sender.
use super::{
    at, folder, open_own, unreadable, Around, AtFlags, Errno, Fault, File, Place, Read, FILE, LIMIT,
};
use crate::i18n::{fill, Lang, Msg};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::time::UNIX_EPOCH;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) enum Priority {
    P0,
    P1,
    P2,
    P3,
}

impl Priority {
    pub(crate) fn requested(word: &str) -> std::io::Result<Self> {
        match word {
            "P0" => Ok(Self::P0),
            "P1" => Ok(Self::P1),
            "P2" => Ok(Self::P2),
            "P3" => Ok(Self::P3),
            _ => Err(std::io::Error::other("expected P0, P1, P2 or P3")),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    priority: Priority,
    tasks: BTreeSet<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Section {
    auto_wake: Option<bool>,
    revision: Option<u64>,
    tasks: BTreeMap<String, Priority>,
    rules: Vec<Rule>,
    released: BTreeSet<String>,
}

#[derive(Deserialize)]
struct Document {
    flow: Section,
}

pub(super) fn section(text: &str) -> Result<Section, Fault> {
    let value = toml::from_str::<Document>(text)
        .map_err(|_| Fault::NotToml)?
        .flow;
    let valid = |key: &String| {
        key.len() == 64
            && key
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    if !value.tasks.keys().chain(&value.released).all(valid)
        || value
            .rules
            .iter()
            .any(|rule| rule.tasks.is_empty() || !rule.tasks.iter().all(valid))
    {
        return Err(Fault::UnknownWord);
    }
    Ok(value)
}

#[derive(Default)]
struct Input {
    section: Section,
    changed_ms: Option<u64>,
}

fn inspect(place: &Place, owner: bool, stopped: &mut bool) -> Result<Input, Fault> {
    let Some(dir) = folder(place)? else {
        return Ok(Input::default());
    };
    // Presence is enough. Never open the marker or follow its target.
    *stopped |= match at::statat(&dir, "QUOTA-STOP", AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => true,
        Err(Errno::NOENT) => false,
        Err(e) => return Err(unreadable(e)),
    };
    let Some(fd) = open_own(&dir, FILE, false, place.owner)? else {
        return Ok(Input::default());
    };
    let file = File::from(fd);
    let metadata = file.metadata().map_err(unreadable)?;
    if metadata.nlink() != 1 {
        return Err(Fault::NotAFile);
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > LIMIT {
        return Err(Fault::TooLarge);
    }
    let parsed = super::parse(&bytes)?;
    if owner && !parsed.unknown.is_empty() {
        return Err(Fault::UnknownKey(parsed.unknown[0].clone()));
    }
    let changed_ms = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| d.as_millis().try_into().ok());
    Ok(Input {
        section: parsed.flow?,
        changed_ms,
    })
}

pub(crate) struct Policy {
    owner: Input,
    reason: &'static str,
    personal_on_ignored: bool,
}

pub(crate) fn read() -> Policy {
    policy(&Around::here())
}

pub(super) fn policy(around: &Around) -> Policy {
    // A missing or unreadable settings file must not hide a present stop.
    let mut stopped = false;
    let owner = inspect(&around.owner, true, &mut stopped);
    let person = around
        .person
        .as_ref()
        .ok_or(Fault::NoHome)
        .and_then(|p| inspect(p, false, &mut stopped));
    let reason = match (&owner, &person) {
        _ if stopped => "quota_stop",
        (Err(Fault::Owner), _) => "wrong_owner",
        (Err(_), _) => "owner_unreadable",
        (_, Err(_)) => "personal_unreadable",
        (_, Ok(i)) if i.section.auto_wake == Some(false) => "personal_off",
        (Ok(i), _) => match i.section.auto_wake {
            None => "owner_unset",
            Some(false) => "owner_off",
            Some(true) => "owner_on",
        },
    };
    Policy {
        owner: owner.unwrap_or_default(),
        reason,
        personal_on_ignored: person.is_ok_and(|p| p.section.auto_wake == Some(true)),
    }
}

pub(crate) fn reason(data: &Value, lang: Lang) -> &'static str {
    match data["reason"].as_str().unwrap_or_default() {
        "quota_stop" => Msg::FlowQuotaStop,
        "owner_unset" => Msg::FlowOwnerUnset,
        "owner_off" => Msg::FlowOwnerOff,
        "owner_on" => Msg::FlowOwnerOn,
        "owner_unreadable" => Msg::FlowOwnerUnreadable,
        "wrong_owner" => Msg::FlowWrongOwner,
        "personal_off" => Msg::FlowPersonOff,
        "personal_unreadable" => Msg::FlowPersonUnreadable,
        "held_backlog" => Msg::FlowHeld,
        "priority_unknown" => Msg::FlowNoLevel,
        "priority_conflict" => Msg::FlowConflict,
        "below_priority_floor" => Msg::FlowBelow,
        "preview_only" => Msg::FlowWouldWake,
        "not_waiting" => Msg::FlowInactive,
        _ => Msg::FlowUnknown,
    }
    .text(lang)
}

pub(crate) fn headline(data: &Value, lang: Lang) -> String {
    let setting = if data["on"] == true {
        Msg::FlowWakeOn
    } else {
        Msg::FlowWakeOff
    };
    let line = fill(
        Msg::FlowWakeSummary.text(lang),
        &[setting.text(lang), reason(data, lang)],
    );
    format!("{} · {line}", Msg::FlowNoWake.text(lang))
}

pub(crate) fn levels(data: &Value, lang: Lang) -> String {
    let level = |field: &str| {
        data[field]
            .as_str()
            .filter(|p| matches!(*p, "P0" | "P1" | "P2" | "P3"))
            .unwrap_or("–")
    };
    let mut line = fill(
        Msg::FlowLevels.text(lang),
        &[level("requested"), level("in_force"), reason(data, lang)],
    );
    if let Some(revision) = data["revision"].as_u64() {
        line.push_str(" · ");
        line.push_str(
            &Msg::FlowRevision
                .text(lang)
                .replace("{}", &revision.to_string()),
        );
    }
    line
}

impl Policy {
    pub(crate) fn on(&self) -> bool {
        self.reason == "owner_on"
    }

    pub(crate) fn summary(&self) -> Value {
        json!({
            "on": self.on(), "reason": self.reason,
            "owner_setting": self.owner.section.auto_wake,
            "revision": self.owner.section.revision,
            "owner_changed_ms": self.owner.changed_ms,
            "personal_on_ignored": self.personal_on_ignored,
            "delivery_enabled": false, "mode": "preview_only", "scope":"flow",
        })
    }

    // Resolve only exact task keys supplied by the owner. Never use a requested
    // level, caller label or unverified claim as a fallback decision.
    fn priority(&self, key: &str) -> (Option<Priority>, &'static str) {
        if let Some(&level) = self.owner.section.tasks.get(key) {
            return (Some(level), "owner");
        }
        let mut matches = self
            .owner
            .section
            .rules
            .iter()
            .filter(|rule| rule.tasks.contains(key));
        match (matches.next(), matches.next()) {
            (None, _) => (None, "none"),
            (Some(rule), None) => (Some(rule.priority), "rule"),
            _ => (None, "conflict"),
        }
    }

    pub(crate) fn for_task(
        &self,
        key: &str,
        requested: Option<Priority>,
        held_while_off: bool,
        pending: bool,
    ) -> Value {
        let (level, source) = self.priority(key);
        let held = held_while_off && !(self.on() && self.owner.section.released.contains(key));
        let reason = if !pending {
            "not_waiting"
        } else if !self.on() {
            self.reason
        } else if held {
            "held_backlog"
        } else {
            match level {
                None if source == "conflict" => "priority_conflict",
                None => "priority_unknown",
                Some(Priority::P2 | Priority::P3) => "below_priority_floor",
                Some(Priority::P0 | Priority::P1) => "preview_only",
            }
        };
        json!({
            "key":key, "requested":requested, "in_force":level, "source":source,
            "revision": self.owner.section.revision, "on": self.on(),
            "held_while_off": held_while_off, "held":held,
            "reason":reason, "delivery_enabled":false, "mode":"preview_only",
        })
    }
}
