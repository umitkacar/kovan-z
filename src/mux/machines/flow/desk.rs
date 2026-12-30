//! Read-only task monitor. Opening a thread never advances an inbox cursor.
use super::super::clean;
use crate::i18n::{fill, flow_state, Lang, Msg};
use crate::rail::fit;
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode::*, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Color::AnsiValue, Print, ResetColor, Stylize},
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use serde_json::Value;
use std::io::{self, Write};
use std::time::{Duration, Instant};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const GOLD: u8 = 222;
const MUTED: u8 = 248;
const INK: u8 = 253;

struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), ResetColor, Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

/// Time to the next refresh: 2 s while reads succeed, then doubling per consecutive failure up
/// to 30 s.
fn refresh_delay(failures: u32) -> Duration {
    Duration::from_secs((2_u64 << failures.min(4)).min(30))
}

fn field(row: &Value, key: &str) -> String {
    clean(row[key].as_str().unwrap_or_default())
}

fn rows<'a>(data: &'a Value, key: &str) -> io::Result<&'a [Value]> {
    data[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| io::Error::other("invalid desk response"))
}

// Each segment is confined to its column even for wide characters.
fn cell(buf: &mut Vec<u8>, text: &str, w: usize, color: u8, selected: bool) -> io::Result<()> {
    let line = fit(text, w);
    let bg = if selected { 238 } else { 234 };
    queue!(buf, Print(line.with(AnsiValue(color)).on(AnsiValue(bg))))
}

fn recipient(job: &Value, lang: Lang) -> String {
    let name = field(job, "worker");
    if name.is_empty() {
        Msg::FlowNobody.text(lang).into()
    } else {
        name
    }
}

pub(super) fn wait_reason(job: &Value, lang: Lang) -> Option<&'static str> {
    wait_words(job).map(|(full, _)| full.text(lang))
}

fn wait_words(job: &Value) -> Option<(Msg, Msg)> {
    Some(match job["wait_reason"].as_str()? {
        "no_worker" => (Msg::FlowNoWorker, Msg::FlowShortNoWorker),
        "worker_paused" => (Msg::FlowWorkerPaused, Msg::FlowShortPaused),
        "worker_busy" => (Msg::FlowWorkerBusy, Msg::FlowShortBusy),
        "worker_unavailable" => (Msg::FlowWorkerUnavailable, Msg::FlowShortUnavailable),
        "awaiting_assignment" => (Msg::FlowAwaitAssignment, Msg::FlowShortAssignment),
        "awaiting_acceptance" => (Msg::FlowAwaitAcceptance, Msg::FlowShortAcceptance),
        "awaiting_start" => (Msg::FlowAwaitStart, Msg::FlowShortStart),
        "awaiting_update" => (Msg::FlowAwaitUpdate, Msg::FlowShortUpdate),
        "awaiting_answer" => (Msg::FlowAwaitAnswer, Msg::FlowShortAnswer),
        "awaiting_stop" => (Msg::FlowAwaitStop, Msg::FlowShortStop),
        "awaiting_review" => (Msg::FlowAwaitReview, Msg::FlowShortReview),
        _ => return None,
    })
}

fn thread(job: &Value, width: usize, lang: Lang) -> io::Result<Vec<String>> {
    let mut lines = Vec::new();
    let mut push = |text: String| {
        let mut line = String::new();
        let mut n = 0;
        for c in text.chars() {
            let size = c.width().unwrap_or_default();
            if n + size > width && n > 0 {
                lines.push(std::mem::take(&mut line));
                n = 0;
            }
            line.push(c);
            n += size;
        }
        lines.push(line);
    };
    let info = |key| field(job, key);
    let mut state = flow_state(&super::state_word(job), false, lang);
    if job["review"] == super::NO_VERSION {
        state.push_str(Msg::FlowNoVersion.text(lang));
    }
    push(format!("{state}   {}", info("title")));
    if let Some(subject) = job["subject"].as_str() {
        push(fill(Msg::FlowVersion.text(lang), &[&clean(subject)]));
    }
    let (origin, worker) = (info("origin"), recipient(job, lang));
    let attempt = job["attempt"].as_u64().unwrap_or_default().to_string();
    push(fill(
        Msg::FlowRoute.text(lang),
        &[&origin, &worker, &attempt],
    ));
    if let Some(server) = job["pin"]["server"].as_u64() {
        push(fill(Msg::FlowServer.text(lang), &[&server.to_string()]));
    }
    if let Some(why) = wait_reason(job, lang) {
        push(why.to_owned());
    }
    if job["wake"].is_object() {
        push(super::policy::levels(&job["wake"], lang));
        push(Msg::FlowNoWake.text(lang).to_owned());
        push(Msg::FlowScope.text(lang).to_owned());
    }
    for (i, e) in rows(job, "events")?.iter().enumerate() {
        super::check(e["seq"] == i + 1, "thread sequence gap")?;
        let sec = e["at_ms"].as_u64().unwrap_or_default() / 1000;
        let (hour, min, seq) = (sec / 3600 % 24, sec / 60 % 60, i + 1);
        let actor = field(e, "actor");
        let kind = field(e, "kind");
        let kind = crate::i18n::flow_event(&kind, lang);
        push(format!("{seq}  {hour:02}:{min:02}Z  {actor} · {kind}"));
        if let Some(body) = e["body"].as_str().filter(|s| !s.is_empty()) {
            push(format!("   {}", clean(body)));
        }
    }
    if let Some(outcome) = job["outcome"].as_str().filter(|s| !s.is_empty()) {
        push(format!("{} · {}", clean(outcome), field(job, "evidence")));
    }
    Ok(lines)
}

fn task_label(row: &Value, state: &str, lang: Lang, width: usize) -> String {
    let id = field(row, "id");
    let owner = recipient(row, lang);
    let title = field(row, "title");
    let reason = wait_words(row);
    let full = match reason {
        Some((why, _)) => format!("{state:<11} {id}  {}  {owner}  {title}", why.text(lang)),
        None => format!("{state:<11} {id}  {owner}  {title}"),
    };
    if full.width() <= width {
        return full;
    }

    // Keep room for the title even when the ID alone would fill the column.
    // Enter opens the full ID, recipient and explanation.
    let why = reason.map_or(String::new(), |(_, short)| format!(" {}", short.text(lang)));
    let room = width.saturating_sub(state.width() + why.width() + 2);
    if room < 2 {
        return full;
    }
    let title_width = title.width();
    let id_width = id.width().min(room - title_width.min(10).min(room / 2));
    let id = crate::board::fit_cells(&id, id_width, true);
    let space = room - id_width;
    if owner.width() + title_width < space {
        format!("{state} {id}{why} {owner} {title}")
    } else {
        let title = crate::board::fit_cells(&title, space, true);
        format!("{state} {id}{why} {title}")
    }
}

fn item(row: &Value, worker: bool, lang: Lang, width: usize) -> (String, u8) {
    let state = if row["stale"] == true {
        "stale".into()
    } else if row["enabled"] == false {
        "paused".into()
    } else if row["overdue"] == true {
        "overdue".into()
    } else {
        super::state_word(row)
    };
    let color = match state.as_str() {
        "stale" | "overdue" | "uncertain" | "needs_input" | "blocked" => 210,
        "verified" | "idle" if !worker || row["eligible"] == true => 114,
        "running" | "working" => 110,
        _ => INK,
    };
    let label = flow_state(&state, worker, lang);
    let label = if worker {
        let mail = row["unread"].as_u64().unwrap_or_default();
        let mark = if row["eligible"] == true { "+" } else { " " };
        let name = field(row, "name");
        let skill = field(row, "skill");
        let server = row["server"]
            .as_u64()
            .map_or_else(|| "?".into(), |n| n.to_string());
        format!("{mark}{mail:>2} {label:<8} {name}@{server} · {skill}")
    } else {
        task_label(row, &label, lang, width)
    };
    (label, color)
}

/// The bottom line. With no room for a list row (three rows or fewer) the lists show
/// only their headings and Enter does nothing, so the line asks for a taller terminal (#67).
fn key_hint(focus: usize, no_jobs: bool, page: usize, lang: Lang) -> &'static str {
    match focus {
        0 | 1 if page < 2 => Msg::FlowSmall,
        0 => Msg::FlowWorkerKeys,
        1 if no_jobs => Msg::FlowNoTaskKeys,
        1 => Msg::FlowTaskKeys,
        _ => Msg::FlowThreadKeys,
    }
    .text(lang)
}

fn empty_hint(column: usize, row: usize, lang: Lang) -> &'static str {
    match (column, row) {
        // The command lines are typed as they stand, in every language.
        (0 | 1, 2) => return "kovan flow PROJECT",
        (0, 3) => return "  enroll NAME SKILL %PANE",
        (1, 3) => return "  submit ID FROM SKILL TITLE",
        (0, 1) => Msg::FlowEnroll,
        (0, 5) => Msg::FlowSameServer,
        (1, 1) => Msg::FlowStart,
        (1, 5) => Msg::FlowApart,
        (1, 6) => Msg::FlowSeparate,
        (1, 7) => Msg::FlowHandoffs,
        _ => return "",
    }
    .text(lang)
}

pub(super) fn run(
    project: &str,
    mut request: impl FnMut(&[&str]) -> io::Result<Value>,
) -> io::Result<()> {
    super::session_name(project)?;
    let lang = Lang::from_env();
    crate::raw::on()?;
    let _screen = Screen;
    let mut out = io::stdout().lock();
    execute!(out, EnterAlternateScreen, Hide)?;
    let mut data = Value::Null;
    let mut next = Instant::now();
    let mut job: Option<String> = None;
    // The view whose data is on screen, the count of failed reads in a row and the last error.
    let mut shown: Option<String> = None;
    let mut failures = 0_u32;
    let mut stale: Option<String> = None;
    let mut column = 1;
    let mut cursor = [0_usize; 3];
    let mut last = Vec::new();
    loop {
        if Instant::now() >= next {
            let reply = match &job {
                Some(id) => request(&["show", id]),
                None => request(&["status"]),
            };
            match reply {
                Ok(reply) => {
                    // Identity checks stay fatal: a different thread or project is not a glitch.
                    if let Some(id) = &job {
                        super::check(reply["id"] == *id, "thread identity changed")?;
                    }
                    super::check(reply["project"] == project, "project changed")?;
                    data = reply;
                    shown.clone_from(&job);
                    failures = 0;
                    stale = None;
                }
                // The first read may still fail out; later ones keep the last good view (#35).
                Err(e) if data.is_null() => return Err(e),
                Err(e) => {
                    failures = failures.saturating_add(1);
                    // Keep asking for the view the user chose; the screen keeps the last good one.
                    stale = Some(clean(&e.to_string()));
                }
            }
            next = Instant::now() + refresh_delay(failures);
        }
        let (cols, h) = terminal::size()?;
        let width = usize::from(cols.saturating_sub(1)).max(1);
        let height = usize::from(h.max(1));
        let page = height.saturating_sub(2);
        let mut frame = Vec::new();
        let mut jobs: &[Value] = &[];
        let limit;
        let mut heading = format!(" KOVAN / {project}");
        // Draw what the data holds (`shown`); `job` is the view requested from the next read.
        let detail = shown.is_some();
        let focus = if detail { 2 } else { column };
        let mut pos = cursor[focus];
        if let Some(id) = &shown {
            let lines = thread(&data, width, lang)?;
            limit = lines.len().saturating_sub(page.max(1));
            pos = pos.min(limit);
            heading = fill(Msg::FlowThread.text(lang), &[id, project]);
            for i in 0..page {
                queue!(frame, MoveTo(0, (i + 1) as u16))?;
                let line = lines.get(pos + i).map_or("", String::as_str);
                cell(&mut frame, line, width, INK, false)?;
            }
        } else {
            let workers = rows(&data, "workers")?;
            jobs = rows(&data, "jobs")?;
            let lists = [workers, jobs];
            limit = lists[column].len().saturating_sub(1);
            pos = pos.min(limit);
            let unread: u64 = workers
                .iter()
                .map(|w| w["unread"].as_u64().unwrap_or_default())
                .fold(0, u64::saturating_add);
            heading.push_str(&fill(Msg::FlowUnread.text(lang), &[&unread.to_string()]));
            heading.push_str(" · ");
            heading.push_str(&super::policy::headline(&data["auto_wake"], lang));
            let left = match (width, column) {
                (75.., _) => (width / 3).clamp(32, 45),
                (_, 0) => width,
                _ => 0,
            };
            for i in 0..page {
                queue!(frame, MoveTo(0, (i + 1) as u16))?;
                for (c, w) in [left, width - left].into_iter().enumerate() {
                    if w == 0 {
                        continue;
                    }
                    let list = lists[c];
                    if i == 0 {
                        let (name, suffix) = if c == 0 {
                            (Msg::FlowWorkers, Msg::FlowMail.text(lang))
                        } else {
                            (Msg::FlowTasks, "")
                        };
                        let name = name.text(lang);
                        let mut text = format!(" {name}  {}{suffix}", list.len());
                        if c == 1 {
                            if let Some(group) = data["priority_review"].as_array() {
                                text.push_str(" · ");
                                text.push_str(
                                    &Msg::FlowReviewCount
                                        .text(lang)
                                        .replace("{}", &group.len().to_string()),
                                );
                            }
                        }
                        let color = if c == column { GOLD } else { MUTED };
                        cell(&mut frame, &text, w, color, true)?;
                        continue;
                    }
                    let selected = cursor[c].min(list.len().saturating_sub(1));
                    let index = selected.saturating_add(2).saturating_sub(page) + i - 1;
                    let picked = index == selected && c == column && !list.is_empty();
                    let (text, color) = match list.get(index) {
                        Some(row) => item(row, c == 0, lang, w - 1),
                        None if list.is_empty() => (empty_hint(c, i, lang).into(), MUTED),
                        _ => (String::new(), MUTED),
                    };
                    let mark = if picked { "▌" } else { " " };
                    cell(&mut frame, &format!("{mark}{text}"), w, color, picked)?;
                }
            }
        }
        if let Some(error) = &stale {
            // First, so a narrow terminal cannot clip the warning away.
            heading = fill(Msg::FlowStale.text(lang), &[error, &heading]);
        }
        queue!(frame, MoveTo(0, 0))?;
        cell(&mut frame, &heading, width, GOLD, false)?;
        if height > 1 {
            let keys = key_hint(focus, jobs.is_empty(), page, lang);
            queue!(frame, MoveTo(0, (height - 1) as u16))?;
            cell(&mut frame, keys, width, MUTED, false)?;
        }
        if frame != last {
            out.write_all(&frame)?;
            out.flush()?;
            last = frame;
        }
        cursor[focus] = pos;
        if !event::poll(next.saturating_duration_since(Instant::now()))? {
            continue;
        }
        match event::read()? {
            Event::Resize(..) => last.clear(),
            Event::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                Char('q') => return Ok(()),
                Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
                Up | Char('k') => cursor[focus] = pos.saturating_sub(1),
                Down | Char('j') => cursor[focus] = (pos + 1).min(limit),
                PageUp => cursor[focus] = pos.saturating_sub(page.saturating_sub(1).max(1)),
                PageDown => cursor[focus] = (pos + page.saturating_sub(1).max(1)).min(limit),
                Home => cursor[focus] = 0,
                End => cursor[focus] = limit,
                Tab if !detail && k.kind == KeyEventKind::Press => column = 1 - column,
                Enter if focus == 1 && page > 1 && !jobs.is_empty() => {
                    let id = field(&jobs[pos], "id");
                    super::session_name(&id)?;
                    job = Some(id);
                    cursor[2] = 0;
                    next = Instant::now();
                }
                Esc if detail || job.is_some() => {
                    job = None;
                    next = Instant::now();
                }
                Char('r') => next = Instant::now(),
                _ => {}
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn refresh_backs_off_to_thirty_seconds() {
        let secs: Vec<_> = (0..8).map(|f| refresh_delay(f).as_secs()).collect();
        assert_eq!(secs, [2, 4, 8, 16, 30, 30, 30, 30]);
        assert_eq!(refresh_delay(u32::MAX).as_secs(), 30);
    }

    #[test]
    fn a_three_row_desk_asks_for_room_instead_of_offering_enter() {
        // #67: at three rows (page 1) no task row is drawn and Enter is ignored.
        let hint = |focus, page| key_hint(focus, false, page, Lang::En);
        assert!(!hint(1, 1).contains("Enter"));
        assert!(hint(1, 1).contains("Enlarge"));
        assert!(hint(0, 1).contains("Enlarge"));
        assert!(hint(1, 2).contains("Enter Open"));
        assert!(hint(2, 1).contains("Esc Back"));
        assert!(!key_hint(1, false, 1, Lang::Tr).contains("Enter"));
    }

    #[test]
    fn empty_flow_offers_distinct_actions() {
        for lang in [Lang::En, Lang::Tr] {
            assert!(empty_hint(0, 3, lang).contains("enroll"));
            assert!(empty_hint(1, 3, lang).contains("submit"));
            assert!(empty_hint(1, 7, lang).contains("inbox"));
        }
    }

    #[test]
    fn task_at_80_columns_keeps_id_title_and_reason() {
        let job = json!({"id":"guide", "title":"Guide", "state":"waiting", "worker":"",
            "wait_reason":"no_worker", "events":[]});
        // One terminal cell is left unused, 32 go to workers, one marks selection.
        let width = 80 - 1 - 32;
        for (lang, short, full) in [
            (Lang::En, "No worker", "No worker for this skill"),
            (Lang::Tr, "Çalışan yok", "Bu beceriye sahip çalışan yok"),
        ] {
            let label = item(&job, false, lang, width - 1).0;
            let visible = fit(&format!("▌{label}"), width);
            assert!(
                visible.contains("guide") && visible.contains("Guide"),
                "{visible:?}"
            );
            assert!(visible.contains(short), "{visible:?}");
            assert!(thread(&job, 79, lang).unwrap().iter().any(|s| s == full));
        }
    }

    #[test]
    fn compact_reasons_leave_room_for_a_wide_title() {
        for code in [
            "no_worker",
            "worker_paused",
            "worker_busy",
            "worker_unavailable",
            "awaiting_assignment",
            "awaiting_acceptance",
            "awaiting_start",
            "awaiting_update",
            "awaiting_answer",
            "awaiting_stop",
            "awaiting_review",
        ] {
            let job = json!({"id":"guide-17", "title":"東京 rehber", "state":"needs_input",
                "worker":"a_long_worker_name", "wait_reason":code, "events":[]});
            for lang in [Lang::En, Lang::Tr] {
                let (full, short) = wait_words(&job).unwrap();
                let text = item(&job, false, lang, 46).0;
                assert!(text.width() <= 46, "{text}");
                assert!(
                    text.contains("guide-17") && text.contains("東京 rehber"),
                    "{text}"
                );
                assert!(text.contains(short.text(lang)), "{text}");
                let detail = thread(&job, 79, lang).unwrap();
                assert!(detail.iter().any(|s| s == full.text(lang)));
                assert!(detail.iter().any(|s| s.contains("a_long_worker_name")));
            }
        }
    }

    #[test]
    fn compact_task_marks_truncated_fields() {
        let job = json!({"id":"x".repeat(48), "title":"図".repeat(40), "state":"waiting",
                         "wait_reason":"no_worker"});
        let text = item(&job, false, Lang::En, 46).0;
        assert_eq!(text.width(), 46);
        assert!(
            text.contains("x… No worker 図") && text.trim_end().ends_with('…'),
            "{text}"
        );
    }

    #[test]
    fn flow_list_explains_the_queue_before_the_wake_setting() {
        let mut db = super::super::Store::default();
        db.jobs.push(super::super::Job::new(
            "studio", "docs", "author", "review", "Guide", 1,
        ));
        let scan = super::super::Scan {
            at: 1,
            rows: vec![],
        };
        let report = db.report("studio", &scan, &super::super::policy::read());
        let job = &report["jobs"][0];
        for (lang, why) in [
            (Lang::En, "No worker for this skill"),
            (Lang::Tr, "Bu beceriye sahip çalışan yok"),
        ] {
            let label = item(job, false, lang, 100).0;
            assert!(label.contains(why), "{label}");
            assert!(
                !label.contains(super::super::policy::reason(&job["wake"], lang)),
                "{label}"
            );
        }
    }

    #[test]
    fn flow_thread_names_the_request_and_the_decision() {
        let job = super::super::Job::new("studio", "docs", "author", "review", "Guide", 1);
        let data = job.reply();
        let en = thread(&data, 80, Lang::En).unwrap().join("\n");
        let tr = thread(&data, 80, Lang::Tr).unwrap().join("\n");
        assert!(en.contains("Requested – · In force –") && en.contains("No automatic wake"));
        assert!(tr.contains("İstenen – · Geçerli –") && tr.contains("Otomatik uyandırma yok"));
        assert!(data["wake"]["held_while_off"] == true);
        assert!(tr.contains("Uyandırma:") && en.contains("Wake:"));
        assert!(!item(&data, false, Lang::Tr, 80).0.contains("Uyandırma:"));
    }

    #[test]
    fn turkish_thread_translates_events_but_keeps_the_message() {
        let mut job = super::super::tests::accepted();
        job.advance("started", "reader", "1", &[], 5).unwrap();
        job.advance("ask", "reader", "1", &["Is this submitted?"], 6)
            .unwrap();
        let data = job.reply();
        let tr = thread(&data, 100, Lang::Tr).unwrap().join("\n");
        for label in [
            "gönderildi",
            "kaydedildi",
            "görüldü",
            "kabul edildi",
            "başladı",
            "soru",
        ] {
            assert!(tr.contains(&format!("· {label}")), "{tr}");
        }
        assert!(tr.contains("reader · soru") && tr.contains("Is this submitted?"));
        let en = thread(&data, 100, Lang::En).unwrap().join("\n");
        assert!(en.contains("author · submitted") && en.contains("reader · question"));
        assert_eq!(data["events"][0]["kind"], "submitted");
    }

    #[test]
    fn the_turkish_view_leaves_no_english_word() {
        let job = json!({"id":"a7","title":"Kart","origin":"ali","worker":"","state":"waiting","review":super::super::NO_VERSION,
            "subject":"9f","attempt":2,"events":[],"pin":{"server":419}});
        let all = |lang| {
            let mut text = thread(&job, 90, lang).unwrap();
            text.push(item(&job, false, lang, 80).0);
            for state in ["idle", "working", "blocked", "unknown", "stale"] {
                let row = json!({"server":419,"name":"ali","skill":"kart","state":state,"stale":state == "stale"});
                text.push(item(&row, true, lang, 32).0);
            }
            for page in [1, 9] {
                for (focus, none) in [(0, false), (1, false), (1, true), (2, false)] {
                    text.push(key_hint(focus, none, page, lang).into());
                }
            }
            for (column, row) in [(0, 1), (0, 5), (1, 1), (1, 5), (1, 6), (1, 7)] {
                text.push(empty_hint(column, row, lang).into());
            }
            for key in [
                Msg::FlowWorkers,
                Msg::FlowTasks,
                Msg::FlowMail,
                Msg::FlowUnread,
                Msg::FlowThread,
                Msg::FlowStale,
            ] {
                text.push(key.text(lang).into());
            }
            text.join("\n")
        };
        let left = crate::i18n::untranslated(
            &all(Lang::En),
            &all(Lang::Tr),
            &["Kart", "kart", "ali", "Flow", "inbox"],
        );
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn waiting_and_assigned_recipients_are_explicit() {
        let mut job = json!({"worker":"","state":"waiting","events":[],"pin":null});
        assert!(item(&job, false, Lang::En, 80).0.contains("Unassigned"));
        assert!(thread(&job, 80, Lang::En).unwrap()[1].contains("To Unassigned"));
        job["worker"] = json!("alice");
        job["pin"] = json!({"server":419});
        let lines = thread(&job, 80, Lang::En).unwrap();
        assert!(lines[1].contains("To alice"));
        assert!(lines[2].contains("PID 419"));
        assert!(item(
            &json!({"server":419,"name":"alice","stale":true}),
            true,
            Lang::En,
            32
        )
        .0
        .contains("alice@419"));
    }
}
