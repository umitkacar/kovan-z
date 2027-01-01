//! Explicit endpoints only. All inventory and handoff traffic is bounded JSON.
//! Interactive terminals always own a separate PTY.
mod desk;
mod flow;
mod fresh;
mod keep;
mod link;
mod roster;
use self::fresh::{InputReceipt, InputReceipts, Sent, Stands, Target, Timing};
use super::{
    attached::{self, Right},
    copies::{self, Copies, Counts, News, COUNTED, COUNTS},
    hook,
    inbox::clean,
    journal, lifecycle,
    paint::{Frame, Screen},
    parse_rows,
    past::Past,
    question, session_name,
    typed::{self, Kind, Typed, FIRST, PASTE_END, PASTE_START, PRESENT},
    Mux,
};
use crate::detect::launcher::{self, Front};
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashSet,
    env, fs,
    io::{self, Read, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use wait_timeout::ChildExt;

const LIMIT: u64 = 4 * 1024 * 1024;
/// Transfer protocol. A bump must keep older journal records reading: Proposal::check(Gate::Stored)
/// accepts 1..=PROTOCOL, but serde and the field rules still apply to old rows, so a bump that adds a
/// required field or tightens a rule needs a migration of stored records (#62 follow-up).
pub(super) const PROTOCOL: u8 = 1;
/// The document of `machines FILE --config --json`. It does not follow the transfer protocol.
const CONFIG_VERSION: u8 = 1;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    machine: Vec<Machine>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Aliases {
    Single(String),
    Ordered(Vec<String>),
}

#[derive(Clone, Deserialize)]
#[serde(from = "Aliases")]
struct Routes {
    aliases: Vec<String>,
    state: Arc<Mutex<Preference>>,
    link: Arc<link::Link>,
}

impl Serialize for Routes {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.aliases.serialize(serializer)
    }
}

impl From<Aliases> for Routes {
    fn from(aliases: Aliases) -> Self {
        Self {
            aliases: match aliases {
                Aliases::Single(alias) => vec![alias],
                Aliases::Ordered(list) => list,
            },
            state: Arc::default(),
            link: Arc::default(),
        }
    }
}

#[cfg(test)]
impl From<&str> for Routes {
    fn from(alias: &str) -> Self {
        Self::from(Aliases::Single(alias.to_owned()))
    }
}

#[derive(Default)]
struct Preference {
    current: usize,
    retry: Option<Instant>,
}

impl Preference {
    fn start(&mut self, now: Instant) -> usize {
        if self.retry.is_some_and(|when| now >= when) {
            self.retry = Some(now + Duration::from_secs(60));
            return 0;
        }
        self.current
    }

    fn connected(&mut self, index: usize, now: Instant) {
        if index == 0 {
            self.retry = None;
        } else if index > self.current {
            self.retry = Some(now + Duration::from_secs(60));
        }
        self.current = index;
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Machine {
    name: String,
    // Display metadata only. SSH and keyboard permissions are independent.
    colony: Option<Colony>,
    #[serde(default)]
    ssh: Option<Routes>,
    #[serde(default)]
    program: Option<String>,
    #[serde(default)]
    socket: Option<String>,
    #[serde(default)]
    server: Option<String>,
    #[serde(default)]
    input: bool,
    #[serde(default)]
    operator: bool,
    /// Whether a window may begin a shell there. It guards against a mistake: who can log in there can begin anything without KOVAN.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    start: bool,
    /// Whether the desk may keep one SSH connection. Without a word it does, except where a key can want a touch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keep: Option<bool>,
}

/// One checked entry of the file, with the values that KOVAN itself would use.
#[derive(Serialize)]
struct Configured<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    colony: Option<Colony>,
    /// The routes in their order. Absent for a machine on this computer.
    #[serde(skip_serializing_if = "Option::is_none")]
    ssh: Option<&'a [String]>,
    /// The program at the other end of the route.
    #[serde(skip_serializing_if = "Option::is_none")]
    program: Option<&'a str>,
    /// Either a socket or a server name says which tmux server it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    socket: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    server: Option<&'a str>,
    input: bool,
    operator: bool,
    /// Only when it is allowed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    start: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep: Option<bool>,
}

impl<'a> From<&'a Machine> for Configured<'a> {
    fn from(m: &'a Machine) -> Self {
        Self {
            name: &m.name,
            colony: m.colony,
            ssh: m.ssh.as_ref().map(|routes| routes.aliases.as_slice()),
            program: m.ssh.as_ref().map(|_| m.program()),
            socket: m.socket.as_deref(),
            server: m.socket.is_none().then(|| m.server()),
            input: m.input,
            operator: m.operator,
            start: m.start,
            keep: m.keep,
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Colony {
    Ours,
    Outside,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Operator {
    socket: String,
    keyboard: bool,
    sessions: Vec<String>,
    #[serde(default)]
    group: Vec<Team>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Team {
    session: String,
    name: String,
    #[serde(default)]
    windows: Vec<String>,
}

/// Which grant file is not there, for whoever runs KOVAN on this computer. A view that is opened from
/// another one does not come here: its screen stands at the other end, and the path is none of its business.
pub(in crate::mux) fn name_grant(e: io::Error, file: &Path) -> io::Error {
    if e.kind() != io::ErrorKind::NotFound {
        return e;
    }
    io::Error::other(format!(
        "no grant file at {}; each installation has its own",
        clean(&file.to_string_lossy())
    ))
}

pub(super) enum SiteLabels {
    Granted(Operator),
    Denied(String),
}

impl Operator {
    /// Input authorization (`machine-join --operator`, and whatever else changes something there): requires `keyboard = true`.
    pub(super) fn load() -> io::Result<Self> {
        Self::read()?.checked(true)
    }
    /// Inventory only: a `keyboard = false` grant may still name sessions and teams.
    pub(super) fn load_labels() -> io::Result<Self> {
        let file = Self::file()?;
        Self::read()
            .map_err(|e| name_grant(e, &file))?
            .checked(false)
    }
    /// An endpoint of this computer is this very program, so its grant file is ours. The words go into a
    /// list that may be passed on, so they name the file and not the folder.
    fn missing_here() -> Option<io::Error> {
        let gone = fs::symlink_metadata(Self::file().ok()?).err()?;
        (gone.kind() == io::ErrorKind::NotFound)
            .then(|| io::Error::other("no machine-operator.toml in lib/kovan of this installation"))
    }
    fn file() -> io::Result<PathBuf> {
        let exe = crate::companion::program()?;
        let prefix = exe
            .parent()
            .filter(|d| d.ends_with("bin"))
            .and_then(Path::parent)
            .ok_or_else(|| io::Error::other("Install the operator endpoint first"))?;
        Ok(prefix.join("lib/kovan/machine-operator.toml"))
    }
    /// For whoever has to say what this file allows: its server, whether somebody may type, and the sessions. Read as for the grant.
    pub(super) fn told(file: &Path) -> io::Result<(String, bool, Vec<String>)> {
        let grant = Self::parse_file(&Self::private_contents(file)?)?.checked(false)?;
        Ok((grant.socket, grant.keyboard, grant.sessions))
    }
    fn read() -> io::Result<Self> {
        Self::read_at(&Self::file()?)
    }
    /// Whether this file still lets somebody type at this server, in the session where they stand now.
    fn right(file: &Path, socket: &str, session: impl FnOnce() -> Option<String>) -> Right {
        let grant = match Self::private_contents(file).and_then(|text| Self::parse_file(&text)) {
            Ok(grant) => grant,
            Err(why) => return attached::unread(&why, file),
        };
        // Another server is a no, whatever its path is: the name comes before the look at the place.
        let Some(grant) = grant.checked(true).ok().filter(|g| g.is_for(socket)) else {
            return Right::Gone;
        };
        if let Err(why) = super::validate_socket(&grant.socket) {
            return attached::unread(&why, file);
        }
        // The file is good. A tmux that does not say where the client stands has said nothing against it, and looks without a file from before
        // are over.
        match session() {
            Some(session) if !grant.permits(socket, &session) => Right::Gone,
            _ => Right::Good,
        }
    }
    fn read_at(file: &Path) -> io::Result<Self> {
        let contents = Self::private_contents(file)?;
        let grant = Self::parse_file(&contents)?;
        super::validate_socket(&grant.socket)?;
        Ok(grant)
    }
    /// Check whether a grant can authorize listing before inspecting a socket.
    /// Malformed TOML and endpoint errors remain configuration or transport failures.
    pub(super) fn site_labels(requested: &str) -> io::Result<SiteLabels> {
        let file = Self::file()?;
        // Use the original read, never reopen the file for a diagnosis. Only
        // report the installation path, never grant contents or socket names.
        let deny = |reason: &str| {
            Ok(SiteLabels::Denied(format!(
                "{reason}: {}",
                clean(&file.to_string_lossy())
            )))
        };
        let contents = match Self::private_contents(&file) {
            Ok(contents) => contents,
            Err(error) => {
                return deny(match error.kind() {
                    io::ErrorKind::NotFound => "file missing",
                    io::ErrorKind::Other if error.raw_os_error().is_none() => {
                        "expected a private operator file"
                    }
                    _ => "cannot read file",
                });
            }
        };
        let grant = Self::parse_file(&contents)?;
        if grant.sessions.is_empty() {
            return deny("no sessions configured");
        }
        if !grant.is_for(requested) {
            return deny("different socket");
        }
        let grant = grant.checked(false)?;
        super::validate_socket(&grant.socket)?;
        Ok(SiteLabels::Granted(grant))
    }
    fn private_contents(file: &Path) -> io::Result<String> {
        use std::os::unix::fs::MetadataExt;
        let m = fs::symlink_metadata(file)?;
        if !m.is_file()
            || m.mode() & 0o077 != 0
            || m.uid() != rustix::process::geteuid().as_raw()
            || m.len() > 65536
        {
            return Err(io::Error::other("Expected a private operator file"));
        }
        fs::read_to_string(file)
    }
    fn parse_file(contents: &str) -> io::Result<Self> {
        toml::from_str(contents)
            .map_err(|_| io::Error::other("Invalid machine operator configuration"))
    }
    fn checked(self, keyboard: bool) -> io::Result<Self> {
        if self.sessions.is_empty() {
            return Err(io::Error::other("No operator sessions configured"));
        }
        if keyboard && !self.keyboard {
            return Err(io::Error::other("Machine keyboard disabled"));
        }
        for session in &self.sessions {
            session_name(session)?;
        }
        Ok(self)
    }
    pub(super) fn is_for(&self, socket: &str) -> bool {
        self.socket == socket
    }
    pub(super) fn site_socket(&self) -> &str {
        &self.socket
    }
    /// Inventory scope only: which rows a grant names. Input stays behind `permits`.
    pub(super) fn lists(&self, socket: &str, session: &str) -> bool {
        self.socket == socket && self.sessions.iter().any(|s| s == session)
    }
    pub(super) fn permits(&self, socket: &str, session: &str) -> bool {
        self.keyboard && self.socket == socket && self.sessions.iter().any(|s| s == session)
    }
    /// Position of the first `[[group]]` table of the grant that claims this window.
    pub(super) fn slot(&self, session: &str, window: &str) -> Option<usize> {
        self.group.iter().position(|g| {
            g.session == session && (g.windows.is_empty() || g.windows.iter().any(|s| s == window))
        })
    }
    pub(super) fn team(&self, session: &str, window: &str) -> Option<String> {
        self.slot(session, window)
            .map(|i| clean(&self.group[i].name))
    }
    /// tmux reports sessions by name; the desk reads in grant order (#145).
    /// Stable: panes keep their tmux order inside a group, ungrouped panes go last.
    fn arrange(&self, rows: &mut [Row]) {
        rows.sort_by_key(|r| self.slot(&r.session, &r.window).unwrap_or(usize::MAX));
    }
}

fn load(file: &str) -> io::Result<Vec<Machine>> {
    let meta = fs::symlink_metadata(file)?;
    if !meta.is_file() || meta.len() > 65536 {
        return Err(io::Error::other(
            "expected a regular machines file under 64 KiB",
        ));
    }
    let config: Config = toml::from_str(&fs::read_to_string(file)?)
        .map_err(|_| io::Error::other("invalid machines TOML"))?;
    validate(&config.machine)?;
    Ok(config.machine)
}
/// A whole path that every shell reads as it is written.
fn plain_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.split('/').any(|part| part == ".." || part == ".")
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
}
fn validate(hosts: &[Machine]) -> io::Result<()> {
    if !(1..=16).contains(&hosts.len()) {
        return Err(io::Error::other("configure 1–16 machines"));
    }
    let mut names = HashSet::new();
    let mut routes = HashSet::new();
    for m in hosts {
        session_name(&m.name)?;
        session_name(m.server())?;
        if let Some(ssh) = &m.ssh {
            if ssh.aliases.is_empty() {
                return Err(io::Error::other("SSH route list must not be empty"));
            }
            for alias in &ssh.aliases {
                if !crate::extras::host_name(alias) {
                    return Err(io::Error::other("empty or invalid SSH route"));
                }
                if !routes.insert((Some(alias), &m.socket, m.server())) {
                    return Err(io::Error::other("duplicate SSH route for this server"));
                }
            }
        }
        if m.start && !m.input {
            return Err(io::Error::other(
                "start needs input: nobody can use a shell in which they cannot type",
            ));
        }
        if m.start && m.operator {
            return Err(io::Error::other(
                "start does not go with operator: a grant names its sessions, and a new one is in none",
            ));
        }
        if m.keep.is_some() && m.ssh.is_none() {
            return Err(io::Error::other("keep belongs to a machine with ssh"));
        }
        if !names.insert(m.name.to_ascii_lowercase())
            || (m.ssh.is_none() && !routes.insert((None, &m.socket, m.server())))
            || m.program
                .as_deref()
                .is_some_and(|p| m.ssh.is_none() || !p.ends_with("/kovan") || !plain_path(p))
            || m.socket.as_ref().is_some_and(|p| {
                // Behind ssh a shell reads the path.
                (m.ssh.is_some() && !plain_path(p))
                    || m.server.is_some()
                    || !Path::new(p).is_absolute()
                    || p.contains(';')
                    || p.chars().any(char::is_control)
            })
        {
            return Err(io::Error::other(
                "duplicate or invalid machine name, endpoint or socket",
            ));
        }
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Pin {
    server: u32,
    started: u64,
    session: u32,
    window: u32,
    pane: u32,
    pub(super) pid: u32,
}
impl Pin {
    /// Bind the desk's selection to the same six fields as machine-join.
    pub(super) fn for_desk(mux: &Mux, dest: &str) -> io::Result<Self> {
        let raw = mux.query(&[
            "-N",
            "display-message",
            "-p",
            "-t",
            dest,
            "#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}",
        ])?;
        let pin = Self::parse(&raw.replace(['$', '@', '%'], ""))?;
        if pin.dest() != dest {
            return Err(io::Error::other("Pane moved"));
        }
        check_target(mux, &pin)?;
        Ok(pin)
    }

    pub(super) fn desk_row(&self) -> (String, String) {
        (format!("${}", self.session), self.id())
    }

    pub(super) fn encode(&self) -> String {
        format!(
            "{}.{}.{}.{}.{}.{}",
            self.server, self.started, self.session, self.window, self.pane, self.pid
        )
    }
    pub(super) fn parse(raw: &str) -> io::Result<Self> {
        let fields: Vec<_> = raw.split('.').collect();
        let bad = || io::Error::other("invalid pane identity");
        let [a, b, c, d, e, f] = fields.as_slice() else {
            return Err(bad());
        };
        let p = Self {
            server: a.parse().map_err(|_| bad())?,
            started: b.parse().map_err(|_| bad())?,
            session: c.parse().map_err(|_| bad())?,
            window: d.parse().map_err(|_| bad())?,
            pane: e.parse().map_err(|_| bad())?,
            pid: f.parse().map_err(|_| bad())?,
        };
        if p.encode() != raw || p.server == 0 || p.started == 0 {
            return Err(bad());
        }
        Ok(p)
    }
    fn id(&self) -> String {
        format!("%{}", self.pane)
    }
    /// The same pane, by whatever session it was found.
    pub(super) fn same_pane(&self, other: &Self) -> bool {
        (self.server, self.started, self.pane, self.pid)
            == (other.server, other.started, other.pane, other.pid)
    }
    fn reserve_view(&self, word: &str, job: Option<(u32, u64)>) -> io::Result<()> {
        let identity = format!(
            "{} {} ${} @{} %{} {}",
            self.server, self.started, self.session, self.window, self.pane, self.pid
        );
        super::snapshot::views::reserve(word, &identity, job)
    }
    pub(super) fn dest(&self) -> String {
        format!("${}:@{}.%{}", self.session, self.window, self.pane)
    }

    // Compare the pin and attach in one tmux queue turn. The operator name
    // is already validated by Operator::checked. The branch takes only IDs.
    fn attach_args(&self, session: Option<&str>) -> Vec<String> {
        let dest = self.dest();
        let mut fields = String::from(concat!(
            "#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}",
            ".#{pane_dead}.#{pane_in_mode}.#{?@kovan-sidebar,1,0}.#{detach-on-destroy}"
        ));
        let mut expected = format!(
            "{}.{}.${}.@{}.%{}.{}.0.0.0.on",
            self.server, self.started, self.session, self.window, self.pane, self.pid
        );
        if let Some(name) = session {
            fields.push_str(".#{session_name}");
            expected.push('.');
            expected.push_str(name);
        }
        vec![
            "-N".into(),
            "if-shell".into(),
            "-F".into(),
            "-t".into(),
            dest.clone(),
            format!("#{{==:{fields},{expected}}}"),
            format!("attach-session -E -f ignore-size -t '{dest}'"),
            "display-message -p 'target moved, closed or unavailable'; run-shell 'exit 1'".into(),
        ]
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct Row {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    work_mode: Option<super::home::activity::WorkMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    viewport: Option<(u16, u16)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    team: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    jobs: Option<usize>,
    session: String,
    name: String,
    state: String,
    /// The open question is a permission. Absent from an older far side, which then reads as unknown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    permission: bool,
    /// The last turn of the agent ended at an error, and `state` is `unknown`. An older far side does not say so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    turn_failed: bool,
    /// The agent rests with a line in its box that nobody has sent. An older far side does not say so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    draft: bool,
    task: String,
    pin: Pin,
    #[serde(default)]
    active: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    target: String,
    available: bool,
    #[serde(skip)]
    source: String,
    #[serde(skip)]
    safe_idle: bool,
    #[serde(skip)]
    window: String,
}
#[derive(Serialize, Deserialize)]
struct Inventory {
    version: u8,
    panes: Vec<Row>,
}

fn inventory(mux: &Mux) -> io::Result<Inventory> {
    scan_inventory(mux, None)
}

fn scan_inventory(mux: &Mux, selected: Option<&[&Pin]>) -> io::Result<Inventory> {
    read_rows(mux, selected, None)
}

fn remote_state(kind: super::Kind, state: String) -> String {
    if kind == super::Kind::Terminal && state == "unknown" {
        "shell".to_owned()
    } else {
        state
    }
}

fn read_rows(
    mux: &Mux,
    selected: Option<&[&Pin]>,
    operator: Option<&Operator>,
) -> io::Result<Inventory> {
    let format = format!(
        "#{{pid}} #{{start_time}} #{{window_width}} #{{window_height}} #{{status}} #{{s/[\x01-\x1f\x7f]/ /:session_name}}\t{}",
        super::PANE_FORMAT
    );
    let raw = mux.query(&["-N", "list-panes", "-a", "-F", &format])?;
    let mut panes = vec![];
    let feed = super::home::activity::Feed::load();
    let bad = || io::Error::other("invalid pane inventory");
    let now = lifecycle::now();
    for (prefix, e) in parse_rows(&raw, true)? {
        let mut head = prefix.splitn(6, ' ');
        let mut number = || head.next().ok_or_else(bad);
        let server = number()?.parse().map_err(|_| bad())?;
        let started = number()?.parse().map_err(|_| bad())?;
        let width: u16 = number()?.parse().map_err(|_| bad())?;
        let height: u16 = number()?.parse().map_err(|_| bad())?;
        let status = match number()? {
            "off" => 0,
            "on" => 1,
            n => n.parse::<u16>().unwrap_or(1).min(5),
        };
        let session = clean(number()?);
        if operator.is_some_and(|o| !o.lists(e.socket_path, e.session_name)) {
            continue;
        }
        let pin = Pin {
            server,
            started,
            session: e.session[1..].parse().map_err(|_| bad())?,
            window: e.window[1..].parse().map_err(|_| bad())?,
            pane: e.id[1..].parse().map_err(|_| bad())?,
            pid: e.pid,
        };
        if selected.is_some_and(|pins| !pins.contains(&&pin)) {
            continue;
        }
        let p = mux.classify_entry(&e, now, Duration::from_secs(2), &feed);
        let display_label = if operator.is_some() && e.label.is_empty() {
            super::home::pretty(&p)
        } else {
            p.name.clone()
        };
        let finer = crate::i18n::Finer::of(&p.state, &p.detail);
        let state = remote_state(p.kind, p.state);
        // Dispatch requires an independently observed empty composer.
        // A report or title may update the UI, but cannot establish availability.
        let safe_idle = selected.is_some()
            && state == "idle"
            && p.activity.permits_idle()
            && !e.sample
            && !e.in_mode
            && p.task.is_empty()
            && p.agent.as_deref().is_some_and(|kind| {
                mux.query(&["capture-pane", "-p", "-J", "-t", &pin.dest()])
                    .is_ok_and(|screen| flow::empty_composer(kind, &screen))
            });
        panes.push(Row {
            work_mode: p.activity.work_mode,
            viewport: Some((width, height.saturating_add(status))),
            team: operator.and_then(|o| o.team(e.session_name, e.window_name)),
            jobs: operator.and(p.activity.job_count),
            source: p.activity.state_source.to_owned(),
            safe_idle,
            window: e.window_name.to_owned(),
            session,
            name: clean(&display_label),
            state,
            permission: finer == crate::i18n::Finer::Permission,
            turn_failed: finer == crate::i18n::Finer::TurnFailed,
            draft: p.draft,
            task: p.task,
            pin,
            active: e.active,
            target: String::new(),
            available: !e.dead && !e.in_mode && e.pid > 0,
        });
    }
    if let Some(grant) = operator {
        grant.arrange(&mut panes);
    }
    Ok(Inventory {
        version: PROTOCOL,
        panes,
    })
}

/// Only a number that is known to be older counts. A build of another name is tried.
fn before_3_6(version: &str) -> bool {
    let Some((major, rest)) = version.split_once('.') else {
        return false;
    };
    let minor = rest.trim_end_matches(|c: char| !c.is_ascii_digit());
    match (major.parse::<u32>(), minor.parse::<u32>()) {
        (Ok(major), Ok(minor)) => (major, minor) < (3, 6),
        _ => false,
    }
}
fn too_old(version: &str, needed: &str) -> io::Error {
    let version: String = clean(version).chars().take(20).collect();
    io::Error::other(format!(
        "this tmux is {version}. KOVAN shows what runs there, and opens it only on tmux {needed} or newer or on its own server: kovan start"
    ))
}

/// Check before replacing a working pane view and again inside machine-join.
pub(super) fn check_attachment(mux: &Mux, dest: &str) -> io::Result<()> {
    // The client of our core cannot attach to a server before 3.6, and it ends without a word.
    let version = mux.query(&["-N", "display-message", "-p", "#{version}"])?;
    if before_3_6(&version) {
        return Err(too_old(&version, "3.6"));
    }
    // The word on this is the user's and holds for the whole session. tmux has none for one client.
    let word = ["-N", "show-options", "-Av", "-t", dest, "detach-on-destroy"];
    let word = mux.query(&word)?;
    if word != "on" {
        return Err(io::Error::other(format!(
                    "when this session ends tmux would move the terminal to another one, and the keys with it \
                     (detach-on-destroy {word}); use --own-window, for a shell with --follow-pane"
                )));
    }
    Ok(())
}

pub(super) fn check_target(mux: &Mux, pin: &Pin) -> io::Result<()> {
    let target = pin.dest();
    let identity=mux.query(&["-N","display-message","-p","-t",&target,
        "#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid} #{pane_dead} #{pane_in_mode} #{?@kovan-sidebar,1,0}"])?;
    let expected = format!(
        "{}.{}.${}.@{}.%{}.{} 0 0 0",
        pin.server, pin.started, pin.session, pin.window, pin.pane, pin.pid
    );
    if identity != expected || pin.pid == 0 {
        return Err(io::Error::other("target moved, closed or unavailable"));
    }
    Ok(())
}

/// The SSH configuration that the person has named, from outside of the work.
pub(super) fn ssh_config() -> io::Result<Option<std::ffi::OsString>> {
    let Some(config) = env::var_os("KOVAN_SSH_CONFIG") else {
        return Ok(None);
    };
    let path = Path::new(&config);
    if !path.is_absolute() || !path.is_file() || config.to_string_lossy().contains(';') {
        return Err(io::Error::other("expected an absolute SSH config path"));
    }
    // Such a file can start programs: ProxyCommand, Match exec.
    if crate::tools::of_the_work(path)? {
        return Err(io::Error::other(
            "KOVAN_SSH_CONFIG names a file of this repository or the folder here; keep it elsewhere",
        ));
    }
    Ok(Some(config))
}

impl Machine {
    fn program(&self) -> &str {
        self.program.as_deref().unwrap_or("kovan")
    }
    fn server(&self) -> &str {
        self.server.as_deref().unwrap_or("kovan")
    }
    fn command(&self, verb: &str, pin: Option<&Pin>, tty: bool) -> io::Result<Command> {
        if let Some(routes) = &self.ssh {
            let start = routes.state.lock().unwrap().start(Instant::now());
            let view = tty && self.input && verb == "machine-join";
            let kept = view
                .then(|| routes.link.control(&routes.aliases[start]))
                .flatten();
            if view {
                // Keep connection attempts in the attachment client, off the rail thread. It keeps what somebody types meanwhile, too.
                let pin = pin.ok_or_else(|| io::Error::other("missing join pin"))?;
                let mut client = Command::new(crate::companion::program()?);
                client.env_remove("TMUX").env_remove("TMUX_PANE");
                client.args([
                    "internal-machines",
                    "join-routes",
                    &serde_json::to_string(self)?,
                    &pin.encode(),
                    &start.to_string(),
                ]);
                client.args(kept);
                return Ok(client);
            }
        }
        self.command_at(verb, pin, tty, 0)
    }

    fn command_at(
        &self,
        verb: &str,
        pin: Option<&Pin>,
        tty: bool,
        index: usize,
    ) -> io::Result<Command> {
        self.command_over(verb, pin, tty, index, None)
    }

    /// With `over` it goes over the connection that stands behind this socket, or not at all: ssh would make a login of its own when
    /// the connection takes no call, and would tell nobody.
    fn command_over(
        &self,
        verb: &str,
        pin: Option<&Pin>,
        tty: bool,
        index: usize,
        over: Option<&Path>,
    ) -> io::Result<Command> {
        let mut cmd = if let (Some(routes), Some(control)) = (&self.ssh, over) {
            let mut c = keep::ssh(control)?;
            c.args([
                if tty { "-tt" } else { "-T" },
                "-o",
                "ControlMaster=no",
                "-o",
                "ProxyCommand=false",
                "--",
                &routes.aliases[index],
            ]);
            if verb == "true" {
                c.arg("true");
                return Ok(c);
            }
            c.arg(self.program());
            c
        } else if let Some(routes) = &self.ssh {
            let host = &routes.aliases[index];
            let mut c = crate::tools::command("ssh")?;
            c.env_remove("TMUX").env_remove("TMUX_PANE");
            if let Some(config) = ssh_config()? {
                c.arg("-F").arg(config);
            }
            // Authenticated connections emit SSH's own login diagnostic. A
            // remote stderr line alone must never masquerade as a dial error.
            if routes.aliases.len() > 1 && !tty {
                c.args(["-o", "LogLevel=VERBOSE"]);
            }
            // Only fixed words, validated server names and numeric pins go
            // through the remote command line. Operator text travels on stdin.
            c.args([
                if tty { "-tt" } else { "-T" },
                "-o",
                "BatchMode=yes",
                "-o",
                if index + 1 == routes.aliases.len() {
                    "ConnectTimeout=4"
                } else {
                    "ConnectTimeout=2"
                },
                "-o",
                "ServerAliveInterval=5",
                "-o",
                "ServerAliveCountMax=2",
                "--",
                host,
            ]);
            if verb == "true" {
                c.arg("true");
                return Ok(c);
            }
            c.arg(self.program());
            c
        } else {
            Command::new(crate::companion::program()?)
        };
        cmd.env_remove("TMUX").env_remove("TMUX_PANE");
        if let Some(socket) = &self.socket {
            cmd.args(["-S", socket]);
        } else {
            cmd.args(["-L", self.server()]);
        }
        cmd.arg(verb);
        if let Some(p) = pin {
            cmd.arg(p.encode());
        }
        if verb == "machine-join" {
            if !self.input || !tty || pin.is_none() {
                return Err(io::Error::other(
                    "monitor only: explicit input required for this machine",
                ));
            }
            cmd.arg(if self.operator {
                "--operator"
            } else {
                "--interactive"
            });
        }
        Ok(cmd)
    }
    fn request(
        &self,
        verb: &str,
        pin: Option<&Pin>,
        input: Option<Vec<u8>>,
    ) -> io::Result<Vec<u8>> {
        let command = if let Some(routes) = &self.ssh {
            let start = routes.state.lock().unwrap().start(Instant::now());
            let index = self.input_route(routes, start)?;
            self.command_at(verb, pin, false, index)?
        } else {
            self.command(verb, pin, false)?
        };
        if verb == "machine-receive" {
            // Allow the destination's bounded journal wait before giving
            // up on a definite receipt. No retries of the request body.
            exchange_with_timeout(command, input, EXCHANGE_TIMEOUT + journal::LOCK_TIMEOUT)
        } else {
            exchange(command, input)
        }
    }

    /// A reading over the connection that the desk keeps. None when none stands, or when it did not answer: then the reading goes alone,
    /// which it may, since it changes nothing.
    fn over(
        &self,
        routes: &Routes,
        index: usize,
        verb: &str,
        pin: Option<&Pin>,
    ) -> Option<io::Result<Vec<u8>>> {
        let control = routes.link.control(&routes.aliases[index])?;
        let answer = self
            .command_over(verb, pin, false, index, Some(&control))
            .and_then(|command| exchange_with_timeout(command, None, OVER_TIMEOUT));
        let silent = matches!(&answer, Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::ConnectionRefused));
        routes.link.went(!silent);
        (!silent).then_some(answer)
    }

    /// What one agent there asks, in a sentence. It reads and changes nothing. An older KOVAN that knows no such question gives none.
    fn question(&self, pin: &Pin) -> Option<String> {
        let answer = if let Some(routes) = &self.ssh {
            let index = routes.state.lock().unwrap().current;
            self.over(routes, index, "question", Some(pin))
                .unwrap_or_else(|| {
                    exchange(self.command_at("question", Some(pin), false, index)?, None)
                })
        } else {
            self.command("question", Some(pin), false)
                .and_then(|command| exchange(command, None))
        };
        super::question::heard(&answer.ok()?)
    }

    /// Behind a reading that went well. Only the desk calls it, so a single command never opens one.
    fn tend(&self) {
        if self.keep == Some(false) {
            return;
        }
        if let (Some(routes), Some(host)) = (&self.ssh, self.current_route()) {
            routes.link.tend(host, self.keep == Some(true));
        }
    }

    fn current_route(&self) -> Option<&str> {
        let routes = self.ssh.as_ref()?;
        Some(&routes.aliases[routes.state.lock().unwrap().current])
    }

    // Never place a request body or an interactive terminal on a retryable
    // command. After a successful probe, a dropped connection is final.
    fn input_route(&self, routes: &Routes, start: usize) -> io::Result<usize> {
        if routes.aliases.len() == 1 {
            return Ok(0);
        }
        self.try_routes(routes, start, "true", |index, _| Ok(index))
    }

    fn try_routes<T>(
        &self,
        routes: &Routes,
        start: usize,
        verb: &str,
        decode: impl FnOnce(usize, &[u8]) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut failures = Vec::new();
        for (index, alias) in routes.aliases.iter().enumerate().skip(start) {
            let attempt = self
                .command_at(verb, None, false, index)
                .and_then(|command| exchange(command, None));
            match attempt {
                Ok(bytes) => {
                    routes
                        .state
                        .lock()
                        .unwrap()
                        .connected(index, Instant::now());
                    return decode(index, &bytes).map_err(|error| {
                        failures.push(format!("{alias}: {error}"));
                        io::Error::new(error.kind(), failures.join(", "))
                    });
                }
                Err(error) => {
                    let retry = error
                        .get_ref()
                        .is_some_and(|cause| cause.is::<DialFailure>());
                    failures.push(format!("{alias}: {error}"));
                    if !retry || index + 1 == routes.aliases.len() {
                        return Err(io::Error::new(error.kind(), failures.join(", ")));
                    }
                }
            }
        }
        Err(io::Error::other("invalid SSH route index"))
    }
    fn snapshot(&self) -> io::Result<Vec<Row>> {
        let verb = if self.operator {
            "operator-inventory"
        } else {
            "machine-inventory"
        };
        if let Some(routes) = &self.ssh {
            let start = routes.state.lock().unwrap().start(Instant::now());
            if let Some(answer) = self.over(routes, start, verb, None) {
                return answer
                    .and_then(|bytes| self.decode_inventory(&bytes))
                    .map_err(|error| {
                        let alias = &routes.aliases[start];
                        io::Error::new(error.kind(), format!("{alias}: {error}"))
                    });
            }
            return self.try_routes(routes, start, verb, |_, bytes| self.decode_inventory(bytes));
        }
        let data = exchange(self.command(verb, None, false)?, None).map_err(|e| {
            let missing = self.operator.then(Operator::missing_here).flatten();
            missing.unwrap_or(e)
        })?;
        self.decode_inventory(&data)
    }

    fn decode_inventory(&self, data: &[u8]) -> io::Result<Vec<Row>> {
        let mut snap: Inventory =
            serde_json::from_slice(data).map_err(|_| io::Error::other("invalid inventory"))?;
        let mut seen = HashSet::new();
        if snap.version != PROTOCOL {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "incompatible endpoint",
            ));
        }
        for row in &mut snap.panes {
            if !seen.insert((row.pin.session, row.pin.pane))
                || row.pin.server == 0
                || row.pin.started == 0
                || !matches!(
                    row.state.as_str(),
                    "idle" | "working" | "blocked" | "down" | "done" | "unknown" | "shell"
                )
            {
                return Err(io::Error::other("malformed inventory"));
            }
            row.target = format!("{}/{}", self.name, row.pin.encode());
            row.session = clean(&row.session);
            row.name = clean(&row.name);
            row.team = row.team.as_deref().map(clean);
            row.task = clean(&row.task);
        }
        Ok(snap.panes)
    }
}
#[derive(Serialize)]
struct Status {
    machine: String,
    mode: &'static str,
    online: bool,
    route: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    panes: Vec<Row>,
}
/// The file as it is, after the same checks as before a contact.
fn configured(file: &str) -> io::Result<()> {
    let machines = load(file)?;
    let machines: Vec<Configured<'_>> = machines.iter().map(Configured::from).collect();
    println!(
        "{}",
        serde_json::json!({"version": CONFIG_VERSION, "machines": machines})
    );
    Ok(())
}

fn list(file: &str, json: bool) -> io::Result<()> {
    let machines = load(file)?;
    let rows = thread::scope(|s| {
        let workers: Vec<_> = machines
            .iter()
            .map(|m| s.spawn(move || m.snapshot()))
            .collect();
        workers
            .into_iter()
            .zip(&machines)
            .map(|(h, m)| {
                let result = h.join().map_err(|_| io::Error::other("worker stopped"))?;
                Ok(Status {
                    machine: m.name.clone(),
                    mode: if m.input { "interactive" } else { "monitor" },
                    online: result.is_ok(),
                    route: result
                        .as_ref()
                        .ok()
                        .and_then(|_| m.current_route().map(str::to_owned)),
                    error: result.as_ref().err().map(ToString::to_string),
                    panes: result.unwrap_or_default(),
                })
            })
            .collect::<io::Result<Vec<_>>>()
    })?;
    let complete = rows.iter().all(|h| h.online);
    if json {
        println!(
            "{}",
            serde_json::json!({"version":PROTOCOL,"complete":complete,"machines":rows})
        );
    } else {
        for host in rows {
            match (host.route, host.error) {
                (Some(route), _) => println!("{} · online via {route}", host.machine),
                (_, Some(error)) => println!("{} · unavailable: {error}", host.machine),
                _ => println!("{} · online", host.machine),
            }
            for p in host.panes {
                println!(
                    "  {}/{}  {}  {}  {}",
                    host.machine,
                    p.pin.encode(),
                    p.session,
                    p.name,
                    super::home::activity::label(&p.state, p.work_mode)
                );
            }
        }
    }
    if !complete {
        return Err(io::Error::other("one or more machines unavailable"));
    }
    Ok(())
}
/// The own view looks again this soon after a key, and this soon after a change. While nothing changes
/// each wait is twice the last one, up to the longest. Behind a key it waits as long as the last look took, between these two:
/// a look that starts no program takes less than a millisecond.
const AT_ONCE: Duration = Duration::from_millis(1);
const SOON: Duration = Duration::from_millis(5);
const FLOWING: Duration = Duration::from_millis(40);
const LONGEST: Duration = Duration::from_millis(400);
/// How long a key is offered again while the program writes between our look and the sending.
/// It bounds when another try is begun after a refusal, not when the last one ends: each try asks the age and the question anew.
const OFFERED: Duration = Duration::from_millis(300);
/// The same where nothing was asked and nothing is. A program that draws without a pause is ahead of us again and again when the computer
/// gives us little time, and there is no question that the key could answer. Its receipt has to be good all the while.
const OFFERED_CALM: Duration = Duration::from_secs(1);
/// At most so many bytes of letters go to a program at once when they have waited here. Nobody looks between two of them: if the first
/// one opened a question, the others would go into it. In the box of an agent a letter does not do that. Enter does, so it goes alone.
const TOGETHER: usize = 64;
/// Codex takes letters that come at once for a paste, and an Enter less than some 130 ms behind them for a line of it: nothing is sent, and
/// the person has to press it again. A hand leaves that much, but not when its letters had to wait here and then went out close together. So
/// the Enter behind such letters comes no sooner than this.
const PAUSE: Duration = Duration::from_millis(200);
/// Letters that took longer than this from the hand to the program, in milliseconds, had to wait.
const HELD_UP: u64 = 30;
/// With receipts a key may lie here for two seconds, and behind that it and all the others are refused. When an Enter has lain here for so long,
/// in milliseconds, tmux is not asked once more whether the letters have left it: where it stands still again and again, each question takes a
/// halt, and the keys behind it wait as well.
const LAIN_LONG: u64 = 300;
/// How long we remember whether an agent stands in a pane that a view follows.
const ASKED_AGAIN: Duration = Duration::from_millis(500);
/// So long a key waits while nobody can say who stands in front. A program has stopped or ended there, and its shell comes back to the
/// terminal when the computer lets it.
const UNCLEAR: Duration = Duration::from_millis(500);
/// While only the program writes, a view shows twelve pictures in a second. Behind a key it is FLOWING.
const HANDS: Duration = Duration::from_secs(1);
const WRITING: Duration = Duration::from_millis(80);
/// With twelve, running text is seen to jump. Whoever wants more has to say so: it is twice as much for the line, and one of 80 kB in a
/// second has no room for the keys then, unless its ssh compresses.
const SMOOTH: Duration = Duration::from_millis(33);
/// So long the last whole picture stays while a program is in the middle of the next one. A program that forgets to say that it is done
/// must not stop the view. A computer that looks seldom can meet the middle of several pictures one behind the other and miss the whole
/// ones between them, so this is longer than one picture takes. tmux itself makes its terminals wait for a second.
const HALF: Duration = Duration::from_millis(400);

/// So long a paste waits for a program that wants no paste marks just now. A shell wants them at its prompt alone, and people paste one
/// command behind the other: the terminal hears a moment later that a command runs, and what it has marked until then is for the next prompt.
const PROMPT: Duration = Duration::from_millis(300);

/// So long a view waits for a server that does not answer. A computer under load stands still for some seconds, and its agents live on.
const STANDS: Duration = Duration::from_secs(30);

/// So long a view that has to end waits for a terminal that takes nothing, and so long until it lets go of what is left again.
const UNREAD: Duration = Duration::from_secs(2);
const AGAIN: Duration = Duration::from_millis(500);

fn this_thread() -> libc::pthread_t {
    // SAFETY: it asks for nothing and cannot fail.
    unsafe { libc::pthread_self() }
}

/// A window can hang and not be gone. Nobody reads its terminal then, and the view stands in a write that never comes back: it could not
/// even hear that it has to end. macOS waits in the same way when the terminal gets its old settings back. So what lies there unread is
/// thrown away, again and again, until the view has ended by its own way out. A terminal that is read slowly keeps the last words, which
/// give it back to whoever comes next: only one in which nothing moves is meant.
fn give_up_the_terminal(viewer: libc::pthread_t) {
    use rustix::termios::{tcflush, QueueSelector};
    let (mut lay, mut since, mut waits) = (0, Instant::now(), UNREAD);
    loop {
        let mut look = libc::pollfd {
            fd: libc::STDOUT_FILENO,
            events: libc::POLLOUT,
            revents: 0,
        };
        // How much lies there. Linux says nothing of it for a terminal of a window, only whether there is room.
        let mut lies: libc::c_int = 0;
        // SAFETY: one record of this function, for the time of each call.
        let room = unsafe {
            libc::ioctl(libc::STDOUT_FILENO, libc::TIOCOUTQ, &raw mut lies);
            libc::poll(&mut look, 1, 0) != 0
        };
        if (room && lies == 0) || lies != lay {
            (lay, since) = (lies, Instant::now());
        } else if since.elapsed() >= waits {
            let _ = tcflush(io::stdout(), QueueSelector::OFlush);
            // Linux wakes nobody for the room that this has made. A signal does, and this one says only that the size is to be looked at.
            // SAFETY: the thread of the view lives as long as this process.
            unsafe { libc::pthread_kill(viewer, libc::SIGWINCH) };
            (since, waits) = (Instant::now(), AGAIN);
        }
        thread::sleep(FLOWING);
    }
}

/// The letters that have gone to the program last, for the Enter behind them.
#[derive(Default)]
struct Letters {
    /// No Enter before this, by our own clocks, and by tmux's answer behind them.
    until: Option<Instant>,
    behind: Option<Instant>,
    /// When tmux said yes to them, and whether something has shown since then that they have left it.
    yes: Option<Instant>,
    left: bool,
    /// When the last of them came to us, and what stood in the pane in front of the first one that came with it.
    came: Option<u64>,
    front: String,
}

impl Letters {
    /// `late`: they had to wait on their way from the hand. `came`: the first and the last of them.
    fn sent(&mut self, late: bool, came: [Option<u64>; 2], front: String, now: Instant) {
        if late {
            self.until = Some(now + PAUSE);
        }
        if !self.together(came[0]) {
            self.front = front;
        }
        self.came = came[1];
        (self.yes, self.left) = (Some(now), false);
    }
    /// Whether a key came so soon behind them that no hand has typed it there: they have waited somewhere on their way to us, and nobody
    /// has said so.
    fn together(&self, came: Option<u64>) -> bool {
        let gap = came
            .zip(self.came)
            .map(|(key, last)| key.saturating_sub(last));
        gap.is_some_and(|gap| gap < HELD_UP)
    }
    /// An Enter is here, and it would go right behind them. Then it is judged by what stood in front of them: who typed it has seen no more.
    fn soon(&mut self, came: Option<u64>, now: Instant) -> bool {
        let Some(yes) = self.yes else {
            return false;
        };
        let held_up = Duration::from_millis(HELD_UP);
        let soon = self.together(came) || now.saturating_duration_since(yes) < held_up;
        if soon {
            self.until = self.until.max(Some(yes + PAUSE));
        }
        soon
    }
    /// tmux says yes to a key first and writes it to the program with its next breath. When the computer halts it in between, the letter
    /// lies there and our pause runs out meanwhile. An answer to what was asked behind the yes comes behind the letter. One that took long,
    /// or was asked for late, does not say when that was: then they have left just now.
    fn answered(&mut self, asked: Instant, now: Instant) {
        let Some(yes) = self.yes.filter(|_| !self.left) else {
            return;
        };
        self.left = true;
        let long = now.saturating_duration_since(asked) > Duration::from_millis(HELD_UP);
        if long || asked.saturating_duration_since(yes) > FLOWING * 2 {
            self.behind = Some(now + PAUSE);
        }
    }
    /// `lain`: the Enter has lain here for long and goes by our own clocks alone.
    fn pause(&self, lain: bool, now: Instant) -> Duration {
        self.until
            .max(self.behind.filter(|_| !lain))
            .map_or(Duration::ZERO, |until| until.saturating_duration_since(now))
    }
    /// Whether an Enter of now may have to wait.
    fn hold(&self, lain: bool, now: Instant) -> bool {
        self.asks(lain) || !self.pause(lain, now).is_zero()
    }
    /// Whether tmux has to be asked, for nothing has shown yet that they have left it.
    fn asks(&self, lain: bool) -> bool {
        self.yes.is_some() && !self.left && !lain
    }
}

/// Since when a program has been in the middle of one picture.
#[derive(Default)]
struct Middle(Option<Instant>);

impl Middle {
    /// Whether the picture of now has to wait. `whole`: somebody waits for the picture of now, whatever it is.
    fn waits(&mut self, half: bool, whole: bool, now: Instant) -> bool {
        if !half {
            self.0 = None;
            return false;
        }
        let since = *self.0.get_or_insert(now);
        !whole && now.saturating_duration_since(since) < HALF
    }
}

/// So long a pane has to be smaller than our terminal before the view says so: a size that somebody is just pulling at is no news.
const SMALL: Duration = Duration::from_millis(500);

/// Whether the pane is smaller than our terminal, and what we have said about it.
#[derive(Default)]
struct Small {
    since: Option<((usize, usize), Instant)>,
    said: Option<(usize, usize)>,
}

impl Small {
    /// The size to say now, if there is something to say: that of the pane, or zeros when it fits again. `shared`: other panes stand in
    /// its window, and then a smaller one is what somebody has made.
    fn word(
        &mut self,
        pane: (usize, usize),
        terminal: (u16, u16),
        shared: bool,
        now: Instant,
    ) -> Option<(usize, usize)> {
        let small = pane.0 < usize::from(terminal.0) || pane.1 < usize::from(terminal.1);
        if shared || !small {
            self.since = None;
            return self.said.take().map(|_| (0, 0));
        }
        let since = match self.since {
            Some((size, since)) if size == pane => since,
            _ => {
                self.since = Some((pane, now));
                now
            }
        };
        if self.said == Some(pane) || now.saturating_duration_since(since) < SMALL {
            return None;
        }
        self.said = Some(pane);
        self.said
    }
}

/// Keep at most one changed picture on the wire. Do not block the input
/// reader, or keep a queue of pictures that will already be out of date.
#[derive(Default)]
struct FramePace {
    requested: bool,
    enabled: bool,
    sent: Option<(u64, Instant)>,
    pending: bool,
    /// The pane has been read after a key. Only a changed picture spends this turn.
    echo: bool,
}

impl FramePace {
    fn new(enabled: bool) -> Self {
        Self {
            requested: enabled,
            enabled,
            ..Self::default()
        }
    }

    fn receipt(&mut self, n: u64, now: Instant) -> bool {
        // A queued word can be read after the deadline even if the timer
        // never fired. It must not restart fast output on a silent line.
        if !self.pending || !self.sent.is_some_and(|(id, _)| id == n) {
            return false;
        }
        self.hold(now);
        if !self.pending {
            return false;
        }
        self.enabled = true;
        self.pending = false;
        true
    }

    fn hold(&mut self, now: Instant) -> Option<Duration> {
        let (_, sent) = self.sent?;
        let age = now.saturating_duration_since(sent);
        if self.pending && age >= LONGEST {
            // A silent window still gets the ordinary pace. Late words stay local.
            self.enabled = false;
            self.pending = false;
            self.sent = None;
            return None;
        }
        if !self.enabled {
            return None;
        }
        if self.pending {
            return Some(LONGEST - age);
        }
        // A key can shorten the pause, never the wait for the preceding receipt.
        (!self.echo && age < SMOOTH).then(|| SMOOTH - age)
    }

    fn mark(&mut self, out: &mut impl Write, n: u64) -> io::Result<()> {
        // Keep numbering at the ordinary pace too. Only a fresh receipt
        // for the latest picture can restore pacing after a slow resize.
        if self.requested {
            write!(out, "\x1b]5682;frame;{n}\x1b\\")?;
            out.flush()?;
            self.sent = Some((n, Instant::now()));
            self.pending = true;
            self.echo = false;
        }
        Ok(())
    }
}
/// Nobody sees our terminal. Each look starts a program, and many views stay open for hours behind the one in front. The
/// first look when somebody sees it again comes at once.
const UNSEEN: Duration = Duration::from_secs(5);
/// So long a question may stand on a screen on which something else moves, before we say that it cannot be answered from here.
const MOVING: Duration = Duration::from_secs(1);
/// KOVAN makes its sidebar and marks it a moment later, by a call of its own. Until then it looks like a neighbour, and no key passes.
/// On a busy computer that call takes longer than a moment: we look again so often, and for so long.
const MARKED: Duration = Duration::from_millis(100);
const MARKED_LATE: Duration = Duration::from_secs(1);

/// A size of our terminal counts when it has stood still this long. A window that opens or is pulled has many, and the
/// program in the pane draws itself anew for each.
const SETTLED: Duration = Duration::from_millis(120);
/// While the size of the pane is somebody else's, we ask for ours at most this often.
const THEIRS: Duration = Duration::from_secs(1);

/// When a pane gets the size of our terminal: once for each size that our terminal has, and again when somebody types here
/// and another view has changed it since. So the size follows the hands, as tmux does it with its clients.
struct Fit {
    size: (u16, u16),
    since: Instant,
    asked: Option<Instant>,
    /// The pane has got our size, and whether another view has taken it since.
    had: bool,
    lost: bool,
}

impl Fit {
    // A cached picture may still have our size after another view took it.
    fn after_key(typed: &mut Option<Instant>, looked: Instant) -> bool {
        typed.take_if(|sent| *sent <= looked).is_some()
    }

    fn new(now: Instant) -> Self {
        Self {
            size: (0, 0),
            since: now,
            asked: None,
            had: false,
            lost: false,
        }
    }

    /// Beside a neighbour the size is the neighbour's as well. When the pane stands alone again, ours is asked for anew, whatever became
    /// of the last asking. But where another view had taken the size before, the hands are there, and it stays with them.
    fn beside(&mut self, now: Instant) {
        if !self.lost {
            *self = Self::new(now);
        }
    }

    /// `typed`: keys have just gone to the program. `looked`: when the pane had the size that is given here.
    fn due(
        &mut self,
        size: (u16, u16),
        pane: (usize, usize),
        typed: bool,
        now: Instant,
        looked: Instant,
    ) -> bool {
        if self.size != size {
            *self = Self {
                size,
                ..Self::new(now)
            };
        }
        // Nobody works in a terminal like that. It is one that has not got its size yet, or a corner of a window, and the pane
        // would keep the size when it is closed.
        let small = size.0 < 40 || size.1 < 10;
        if small || pane == (size.0.into(), size.1.into()) {
            // There is nothing to ask for this size any more. If somebody changes the pane later, only typing asks again.
            // An older picture is no proof: the pane may have got the size before this one meanwhile, by our own wish.
            if small || looked >= self.since {
                self.asked.get_or_insert(now);
                self.had = !small;
                self.lost = false;
            }
            return false;
        }
        self.lost |= self.had;
        let due = match self.asked {
            None => now.duration_since(self.since) >= SETTLED,
            Some(asked) => typed && now.duration_since(asked) >= THEIRS,
        };
        if due {
            self.asked = Some(now);
        }
        due
    }

    /// Whether our terminal has a size that nobody has asked for yet.
    fn waits(&self) -> bool {
        self.asked.is_none()
    }
}

/// What one request asks of tmux.
#[derive(Clone, Copy)]
enum Ask<'a> {
    /// The screen, or these lines of the pane.
    Picture(Option<(isize, isize)>),
    /// Keys, and whether the program has to want paste marks for them.
    Keys(&'a [u8], bool, bool, Option<&'a InputReceipt>),
    /// One digit, the look before it, and what `question::ANSWERED` says behind it: only while the pane has written nothing since that
    /// look, and no other view has given it a digit.
    Answer(u32, &'a question::Look, &'a str),
    /// The colours of our terminal, `RRGGBB` each: the text and the ground.
    Look(&'a str, &'a str),
    /// Columns for the pane, the size that its window needs for that, and how many panes are in it.
    Fit(u16, (usize, usize), usize),
}

// A grouped session still shares the window's active pane. Keep the view
// entirely local instead. Never attach an input-capable client to the source.
/// What `machine-join` takes for an own view on this system, for a program that opens one. It is named by `snapshot --views`.
/// `find`, `name`, `begin` and `say` are no flags: they say that there is a `kovan find`, a `kovan name`, a `machine-begin` and a `kovan say` for the same panes, and
/// `name-input` that the name can come through the input of the command.
/// A new word goes to the end: there is a window that reads the first sixteen alone, and what it knows has to stay among them.
pub(super) const OWN_VIEW: &[&str] = if cfg!(any(target_os = "linux", target_os = "macos")) {
    &[
        "--own-window",
        "--follow-pane",
        "--fit",
        "--sight",
        "--present",
        "--last",
        "--answer",
        "--beside",
        "--past",
        "--links",
        "--escape",
        "find",
        "name",
        "name-input",
        "begin",
        "--copies",
        "--smooth",
        "--frame-ack",
        "--sizes",
        "--look",
        "say",
    ]
} else {
    &[]
};

/// The session of the pane, when the grant of an operator names it. Without `operator` nothing is asked for, and a managed
/// machine is closed.
fn granted(mux: &Mux, pin: &Pin, socket: &str, operator: bool) -> io::Result<Option<String>> {
    if !operator {
        return if super::home::desk::managed(socket) {
            Err(io::Error::other("managed machine is monitor only"))
        } else {
            Ok(None)
        };
    }
    let grant = Operator::load()?;
    let dest = pin.dest();
    let ask = [
        "-N",
        "display-message",
        "-p",
        "-t",
        &dest,
        "#{session_name}",
    ];
    let session = mux.query(&ask)?;
    if !grant.permits(socket, &session) {
        return Err(io::Error::other("Operator session not authorized"));
    }
    check_target(mux, pin)?;
    Ok(Some(session))
}

/// The session in which this client stands now: tmux's own keys can take it from one to another. None: tmux does not say.
fn session_of(mux: &Mux, client: u32) -> Option<String> {
    let rows = mux.query(&["-N", "list-clients", "-F", "#{client_pid} #{session_name}"]);
    rows.ok()?.lines().find_map(|row| {
        let (pid, session) = row.split_once(' ')?;
        (pid.parse() == Ok(client)).then(|| session.to_owned())
    })
}

/// The first line is the window's value of `synchronize-panes`. A tmux that had no time left says nothing there, and that is neither `on`
/// nor `off`.
fn picture_complete(reply: &str) -> bool {
    let mut lines = reply.split('\n');
    lines.next().is_some_and(|sync| !sync.is_empty())
        && lines.next().is_some_and(super::whole::line_is_whole)
}

pub(super) struct OwnWindow<'a> {
    mux: &'a Mux,
    pin: &'a Pin,
    /// The program that gets the keys. None: whatever runs in the pane, as in a terminal.
    subject: Option<(u32, u64)>,
    /// Whether the pane gets the size of our terminal while nobody else looks at it.
    fit: bool,
    /// Whether it may stand beside panes of somebody else. Pictures and keys are of this one pane alone, whatever stands beside it. Who
    /// started this view has to know it: with a neighbour the size is nobody's to change from here.
    beside: bool,
    /// Whether our terminal says who sees it, and whether it wants to know when the picture of now is there.
    sight: bool,
    present: bool,
    sizes: bool,
    /// Whether it says its colours, for a program that asks which ground it is painted on.
    look: bool,
    /// Whether it may ask us to answer a question that somebody has read elsewhere.
    answer: bool,
    /// Whether it has a bar beside our picture, which says how far back that is and can be pulled at.
    past: bool,
    /// Whether it wants what the program in the pane copies, and what the last look has told of that.
    copies: bool,
    counted: Cell<Option<Counts>>,
    /// Whether it says behind each Escape that this is a key.
    escape: bool,
    /// Whether it wants running text to run, some thirty pictures in a second.
    smooth: bool,
    frame_ack: bool,
    fresh_input: bool,
    /// Who stood in front here, and when that was asked.
    agent: Cell<Option<(Instant, Stands)>>,
    /// A key has waited for that in vain, and nothing has been found out since. The next one does not wait again.
    unclear: Cell<bool>,
    /// The last keys that went to the program, for `fresh_input` alone.
    sent: RefCell<Sent>,
    /// Whether our terminal wants to know the address behind words.
    links: bool,
    /// What `pane_output_generation` was behind the last keys that went from here to the program, or `question::UNKNOWN`.
    typed: Cell<Option<u64>>,
    /// Where the last keys are.
    hand: Cell<Hand>,
    /// Who started this view says that nothing reads the terminal after it.
    last: bool,
    stopping: Arc<AtomicBool>,
    /// The end mark of a paste is on its way. No wish to stop comes before it, however often it is said.
    closing: Cell<bool>,
    /// Whether tmux can say of a row that it goes on in the next one. Asked once: the pin names the server.
    marks: OnceCell<bool>,
    socket: &'a str,
    operator_session: Option<String>,
}

/// Where the last keys of somebody are, for the last words of a view that ends because tmux does not answer.
#[derive(Clone, Copy, Default, PartialEq)]
enum Hand {
    /// There are none, or something was seen behind them, or it was said what has become of them.
    #[default]
    Empty,
    /// Taken from our terminal, and tmux has not said yet that it has them.
    Held,
    /// tmux has said so. It writes them to the program behind that word, so only a picture shows that it went on.
    Sent,
}

impl OwnWindow<'_> {
    /// For somebody who only reads: the same looks at the pin as a view has, and no keys, no size and no end to wait for.
    /// `operator`: by the grant, as `machine-join --operator`. Without it a managed machine is closed.
    pub(super) fn with<T>(
        mux: &Mux,
        pin: &Pin,
        (follow, operator): (bool, bool),
        stopping: Arc<AtomicBool>,
        read: impl FnOnce(&OwnWindow) -> io::Result<T>,
    ) -> io::Result<T> {
        check_target(mux, pin)?;
        let socket = mux.query(&["display-message", "-p", "-t", &pin.dest(), "#{socket_path}"])?;
        let operator_session = granted(mux, pin, &socket, operator)?;
        let subject = crate::detect::launcher::subject(pin.pid);
        if subject.is_none() && !follow {
            return Err(io::Error::other(
                "own-window foreground identity unavailable",
            ));
        }
        read(&OwnWindow {
            mux,
            pin,
            stopping,
            closing: Cell::new(false),
            marks: OnceCell::new(),
            subject: subject.filter(|_| !follow),
            fit: false,
            beside: true, // who only reads does nothing to a neighbour
            sight: false,
            present: false,
            sizes: false,
            look: false,
            answer: false,
            past: false,
            copies: false,
            counted: Cell::new(None),
            escape: false,
            smooth: false,
            frame_ack: false,
            fresh_input: false,
            agent: Cell::new(None),
            unclear: Cell::new(false),
            sent: RefCell::default(),
            links: false,
            typed: Cell::new(None),
            hand: Cell::default(),
            last: false,
            socket: &socket,
            operator_session,
        })
    }

    /// Whether keys need a receipt here. What can go wrong is that a late one answers another question of an agent. A shell and its
    /// programs change their picture as they like, and get what is typed as they always did, also below the last question of an agent
    /// that has ended.
    fn guards(&self, frame: &Frame) -> bool {
        match self.stands() {
            Stands::Nobody => false,
            Stands::Behind => self.asks(frame).is_question(),
            _ => true,
        }
    }

    fn asks(&self, frame: &Frame) -> Target {
        Target::read(self.stands(), frame.captured_text())
    }

    fn boxed(&self, frame: &Frame) -> bool {
        Target::boxed(self.stands(), frame)
    }

    /// Twice in a second at most the pane is asked for its agent. A question that a reader knows counts before that.
    fn stands(&self) -> Stands {
        if let Some((at, stands)) = self.agent.get() {
            if at.elapsed() < ASKED_AGAIN {
                return stands;
            }
        }
        let stands = match launcher::front(self.pin.pid) {
            Some(Front::Agent(agent)) => Stands::Agent(agent),
            // A view that does not follow its pane was opened for one agent.
            Some(Front::Other) if self.subject.is_none() => Stands::Nobody,
            Some(Front::Door) if self.subject.is_none() => Stands::Behind,
            _ => Stands::Doubt,
        };
        self.agent.set(Some((Instant::now(), stands)));
        if stands != Stands::Doubt {
            self.unclear.set(false);
        }
        stands
    }

    /// Before a key: in doubt it is asked anew until somebody is found, for a shell needs no receipt. Whether time has gone by with that, so
    /// that the last look is an old one. A view that does not follow its pane was opened for one agent and stays in doubt.
    fn settles(&self) -> bool {
        let begun = Instant::now();
        let mut waited = false;
        while self.subject.is_none() && !self.unclear.get() && self.stands() == Stands::Doubt {
            if begun.elapsed() >= UNCLEAR {
                self.unclear.set(true);
            } else {
                thread::sleep(AT_ONCE);
                self.agent.set(None);
            }
            waited = true;
        }
        waited
    }

    fn check_subject(&self) -> io::Result<()> {
        if self.stopping.load(Ordering::Relaxed) && !self.closing.get() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        if self.subject.is_some() && crate::detect::launcher::subject(self.pin.pid) != self.subject
        {
            return Err(io::Error::other(
                "own-window foreground process changed or unavailable",
            ));
        }
        Ok(())
    }

    pub(super) fn check(&self) -> io::Result<()> {
        check_target(self.mux, self.pin)?;
        self.check_window()?;
        if let Some(name) = &self.operator_session {
            if !Operator::load()?.permits(self.socket, name) {
                return Err(io::Error::other("Operator session not authorized"));
            }
        } else if super::home::desk::managed(self.socket) {
            return Err(io::Error::other("managed machine is monitor only"));
        }
        Ok(())
    }

    /// The state, when no pane beside this one waits for its mark any more, or when it has had its time.
    fn window_state_marked(&self) -> io::Result<String> {
        let begun = Instant::now();
        loop {
            let state = self.window_state()?;
            if self.beside || !state.contains("\nxx") || begun.elapsed() >= MARKED_LATE {
                return Ok(state);
            }
            thread::sleep(MARKED);
        }
    }

    fn check_window(&self) -> io::Result<()> {
        let state = self.window_state_marked()?;
        let Some((window, pane)) = state.split_once('\n') else {
            return Err(io::Error::other("could not verify synchronize-panes"));
        };
        let Some((pane, version)) = pane.split_once(" paste=") else {
            return Err(io::Error::other("could not verify the paste mode"));
        };
        // Before 3.7 tmux does not tell whether the program marks a paste. Without that the line
        // ends of a paste would act as Enter.
        if let Some(version) = version.strip_prefix(' ') {
            return Err(too_old(version, "3.7"));
        }
        if !self.beside && !pane.starts_with("x ") {
            return Err(io::Error::other(
                "--own-window requires a single-pane window, or --beside",
            ));
        }
        if window != "off" || pane.trim_start_matches('x') != " 0" {
            return Err(Self::synchronized());
        }
        Ok(())
    }
    /// The window's own value of `synchronize-panes`, then one x for each pane but KOVAN's sidebar, and the pane's value.
    fn window_state(&self) -> io::Result<String> {
        // A pane override can mask the window option in a pane format.
        // Inspect the inherited window value and the effective pane value.
        let dest = self.pin.dest();
        let ask = [
            "-N",
            "show-options",
            "-Awv",
            "-t",
            &dest,
            "synchronize-panes",
            ";",
            "display-message",
            "-p",
            "-t",
            &dest,
            "#{P:#{?@kovan-sidebar,,x}} #{?synchronize-panes,1,0} paste=#{bracket_paste_flag} #{version}",
        ];
        for _ in 0..super::whole::TRIES {
            let state = self.mux.query(&ask)?;
            // An empty first line: tmux had no time for the option. The mark behind the format says nothing about that one.
            if !state.starts_with('\n') {
                return Ok(state);
            }
            thread::sleep(super::whole::PAUSE);
        }
        Err(super::whole::unanswered())
    }

    fn synchronized() -> io::Error {
        io::Error::other("--own-window requires synchronize-panes off on both window and pane")
    }

    /// Why tmux refused. The picture and the keys share one condition, so its parts are asked for one by one.
    fn refused(&self) -> io::Error {
        self.check().err().unwrap_or_else(|| {
            io::Error::other(if self.beside {
                "--own-window needs the original live, unsynchronized target"
            } else {
                "--own-window needs the original live, single-pane, unsynchronized target"
            })
        })
    }

    /// The end of the program in the pane says more than the condition that failed by it.
    fn ended(&self, why: io::Error) -> io::Error {
        use rustix::process::{test_kill_process, Pid};
        let pid = i32::try_from(self.pin.pid).ok().and_then(Pid::from_raw);
        let gone = pid.is_none_or(|pid| test_kill_process(pid) == Err(rustix::io::Errno::SRCH));
        if gone && why.kind() != io::ErrorKind::Interrupted {
            io::Error::other("the program in this pane has ended")
        } else {
            why
        }
    }

    fn too_late(kind: Kind) -> io::Error {
        io::Error::other(match kind {
            Kind::Marked => "the program changed its paste mode under a paste; a part of it may have arrived; look before you paste again",
            _ => "the program changed its paste mode while text was on its way; a part of it may have arrived; look before you send it again",
        })
    }

    /// Input behind a receipt. tmux takes it only when the pane has written nothing since our look, and a program at work writes
    /// again and again. A refusal has sent no byte, so the input is offered anew at the next look, as long as the receipt is good
    /// and the same question stands there. The answer comes with the receipt that it went by.
    /// A shell wants paste marks at its prompt and none while a program runs, so that wish changes at every command. A key means the
    /// same under both. A paste that has not begun waits for the prompt; `inside` one the marks can no longer come back.
    /// An agent can write faster than anybody looks. Ctrl+C has to stop it, so where no question was answered and none stands it
    /// goes without that counter.
    fn offer(
        &self,
        batch: &typed::Batch,
        inside: bool,
        mouse_utf8: bool,
        frame: &mut Frame,
        looked: &mut Instant,
        receipt: Option<InputReceipt>,
    ) -> io::Result<Option<(String, InputReceipt)>> {
        let begun = Instant::now();
        let Some(receipt) = receipt else {
            return Ok(None);
        };
        loop {
            // A partial synchronized redraw cannot decide what a key answers. Wait briefly for its end.
            while frame.half && begun.elapsed() < LONGEST {
                thread::sleep(AT_ONCE);
                *frame = self.look(None)?;
                *looked = Instant::now();
            }
            let good = receipt.clone().check_age(hook::since_boot()).ok();
            let asks = |frame: &Frame| self.asks(frame);
            let boxed = |frame: &Frame| self.boxed(frame);
            let undrawn = good
                .as_ref()
                .is_some_and(|r| r.waits_for(frame, asks, boxed));
            if undrawn && begun.elapsed() < OFFERED {
                thread::sleep(SOON);
                *frame = self.look(None)?;
                *looked = Instant::now();
                continue;
            }
            let Some(receipt) =
                good.and_then(|r| r.moved_to(frame, asks, boxed, &self.sent, &batch.bytes))
            else {
                return Ok(None);
            };
            let marks = frame.bracketed();
            if !batch.outdated(marks) {
                let free = batch.stops() && matches!(self.asks(frame), Target::Ordinary);
                let counted = (!free).then_some(&receipt);
                let keys = Ask::Keys(&batch.bytes, marks, mouse_utf8, counted);
                if let Some(answer) = self.guarded(keys)? {
                    return Ok(Some((answer, receipt)));
                }
            } else if inside || batch.kind != Kind::Marked {
                return Ok(None);
            } else {
                thread::sleep(AT_ONCE);
            }
            let calm = receipt.is_calm() && !inside && matches!(self.asks(frame), Target::Ordinary);
            let most = if calm { OFFERED_CALM } else { OFFERED };
            if begun.elapsed() >= most {
                return Ok(None);
            }
            *frame = self.look(None)?;
            *looked = Instant::now();
        }
    }

    // Run the condition and its immediate branch on the same server queue.
    // Only numeric pin fields, a validated operator session name and hex
    // bytes enter the command. No key material goes in the process arguments.
    // None: tmux refused, and nothing was sent.
    fn guarded(&self, ask: Ask) -> io::Result<Option<String>> {
        use super::whole;
        let p = self.pin;
        let dest = p.dest();
        let mut fields = concat!(
            "#{pid}.#{start_time}.#{session_id}.#{window_id}.#{pane_id}.#{pane_pid}",
            ".#{pane_dead}.#{pane_in_mode}.#{?@kovan-sidebar,1,0}",
            ".#{pane_input_off}.#{?synchronize-panes,1,0}"
        )
        .to_string();
        let mut expected = format!(
            "{}.{}.${}.@{}.%{}.{}.0.0.0.0.0",
            p.server, p.started, p.session, p.window, p.pane, p.pid
        );
        // One x for each pane but our sidebar. Another size takes room from a neighbour, so for that the pane has to stand alone.
        if !self.beside || matches!(ask, Ask::Fit(..)) {
            fields.push_str(".#{P:#{?@kovan-sidebar,,x}}");
            expected.push_str(".x");
        }
        if let Some(name) = &self.operator_session {
            session_name(name)?;
            fields.push_str(".#{session_name}");
            expected.push('.');
            expected.push_str(name);
        }
        let action = match ask {
            Ask::Keys(bytes, bracketed, _, receipt) => {
                if let Some(r) = receipt {
                    // Check the output counter in the same tmux command as the input.
                    // Re-reading the pane in the client would leave a race here.
                    fields.push_str(".#{pane_output_generation}.#{pane_width}.#{pane_height}");
                    expected.push_str(&format!(".{}.{}.{}", r.generation, r.size.0, r.size.1));
                }
                // Never forward an input batch under a different paste mode
                // from the one advertised to the local terminal.
                fields.push_str(".#{bracket_paste_flag}");
                expected.push_str(if bracketed { ".1" } else { ".0" });
                use std::fmt::Write;
                let mut keys = format!("send-keys -t '{dest}' -H");
                for byte in bytes {
                    write!(keys, " {byte:02x}").unwrap();
                }
                // The number is a line of its own: tmux can leave it unfinished, and the keys have gone all the same. Whole, it has a
                // dot behind it.
                format!("{keys} ; display-message -p ok ; display-message -p -t '{dest}' '#{{pane_output_generation}}.'")
            }
            Ask::Answer(n, look, answered) => {
                let option = question::ANSWERED;
                fields.push_str(".#{pane_output_generation}:#{pane_width}:#{pane_height}");
                fields.push_str(&format!(".#{{{option}}}"));
                expected.push_str(&format!(".{}.{}", look.output, look.answered));
                format!("set-option -p -t '{dest}' {option} {answered} ; send-keys -t '{dest}' {n} ; display-message -p ok")
            }
            // tmux answers a program with the colours of an attached client, and a view is none. The value for all others is the best guess
            // for a program that begins before anybody looks at it. Who may see one session alone says nothing about the rest.
            Ask::Look(text, ground) => {
                let look = format!("@kovan-look '#{text},#{ground}'");
                let all = if self.operator_session.is_none() {
                    format!("set-option -gw {look} ; ")
                } else {
                    String::new()
                };
                format!("{all}set-option -p -t '{dest}' {look} ; display-message -p ok")
            }
            // Only while no client of tmux has this window, in its session, one of the same group or another one: it would
            // draw what they see anew. The option goes back at once, so that the next client decides on the size, as always.
            Ask::Fit(columns, (width, height), panes) => {
                fields.push_str(".#{window_panes}.#{window_zoomed_flag}.#{window_linked_sessions}.#{session_attached}.#{?session_group_attached,1,0}.#{==:#{window-size},manual}");
                expected.push_str(&format!(".{panes}.0.1.0.0.0"));
                // Beside the own sidebar of KOVAN tmux shares the new columns out between the two. They are all for the pane.
                let all = if panes > 1 {
                    format!(" ; resize-pane -t '{dest}' -x {columns}")
                } else {
                    String::new()
                };
                format!(
                    "resize-window -t '{dest}' -x {width} -y {height}{all} ; set-option -wu -t '{dest}' window-size ; display-message -p ok"
                )
            }
            // The window's own value of synchronize-panes is no part of the
            // condition above, so it is the first line of the answer.
            Ask::Picture(lines) => {
                let lines = lines
                    .map(|(first, last)| format!(" -S {first} -E {last}"))
                    .unwrap_or_default();
                let marks = if self.marks() { " -F" } else { "" };
                let counts = if self.copies {
                    format!(
                        "display-message -p -t '{dest}' '{COUNTS}{}' ; ",
                        whole::MARK
                    )
                } else {
                    String::new()
                };
                format!(
                    "{counts}show-options -Awv -t '{dest}' synchronize-panes ; display-message -p -t '{dest}' '{}{}' ; capture-pane -e -N{marks} -p -t '{dest}'{lines}",
                    if self.fresh_input {
                        format!("#{{pane_output_generation}} {}", Frame::format())
                    } else {
                        Frame::format()
                    },
                    whole::MARK
                )
            }
        };
        // tmux can leave the condition unfinished, too, and that is no refusal. So the other branch says 'refused' only when
        // it has worked out to the end that something differs. Until then neither branch has done anything, and the same is
        // asked again.
        let request = format!(
            "if-shell -F -t '{dest}' '#{{==:{fields},{expected}}}' {{ {action} }} {{ \
             if-shell -F -t '{dest}' '#{{&&:#{{!=:{fields},{expected}}},#{{?pid,1,}}}}' \
             {{ display-message -p refused }} {{ display-message -p cut }} }}\n"
        );
        for _ in 0..whole::TRIES {
            self.check_subject()?;
            if let Ask::Keys(_, _, _, Some(r)) = ask {
                if !r.is_young(hook::since_boot()) {
                    return Ok(None);
                }
            }
            let mut reply = self.tell(&request)?;
            let mut counts = None;
            if self.copies && matches!(ask, Ask::Picture(_)) {
                // A line of its own before all others, but for a refusal.
                if let Some(end) = reply.iter().position(|b| *b == b'\n') {
                    let line = String::from_utf8_lossy(&reply[..end]).into_owned();
                    if let Some(line) = line.strip_prefix(COUNTED) {
                        if !whole::line_is_whole(line) {
                            thread::sleep(whole::PAUSE);
                            continue;
                        }
                        counts = Some(Counts::read(&whole::unmarked(line)));
                        reply.drain(..=end);
                    }
                }
            }
            let reply = String::from_utf8_lossy(&reply);
            match (&*reply, ask) {
                ("refused\n", _) => return Ok(None),
                ("cut\n", _) => {}
                (_, Ask::Picture(_)) => {
                    // The second line is the one of `Frame::format`. What a pane shows is copied, and not worked out.
                    if picture_complete(&reply) {
                        if self.hand.get() == Hand::Sent {
                            self.hand.set(Hand::Empty);
                        }
                        self.counted.set(counts.flatten());
                        return Ok(Some(reply.replacen(whole::SHOWN, "", 1)));
                    }
                }
                (_, Ask::Keys(keys, _, utf8, _)) if reply.starts_with("ok\n") => {
                    if self.fresh_input {
                        self.sent.borrow_mut().push(keys, hook::since_boot());
                    }
                    if !typed::of_the_mouse(utf8, keys) {
                        self.hand.set(Hand::Sent);
                        self.typed.set(Some(question::behind_keys(&reply[3..])));
                    }
                    return Ok(Some(reply.into_owned()));
                }
                ("ok\n", _) => return Ok(Some(reply.into_owned())),
                _ => return Err(io::Error::other("unexpected answer from tmux")),
            }
            thread::sleep(whole::PAUSE);
        }
        Err(whole::unanswered())
    }

    fn tell(&self, request: &str) -> io::Result<Vec<u8>> {
        tell(self.mux, request)
    }

    /// `capture-pane -F`: an older tmux refuses the whole request for a letter that it does not know.
    fn marks(&self) -> bool {
        const ASK: [&str; 3] = ["-N", "list-commands", "capture-pane"];
        *self.marks.get_or_init(|| {
            self.mux.query(&ASK).is_ok_and(|usage| {
                let mut words = usage.split(['[', ']']);
                words.any(|word| word.starts_with('-') && !word.contains(' ') && word.contains('F'))
            })
        })
    }

    pub(super) fn look(&self, lines: Option<(isize, isize)>) -> io::Result<Frame> {
        let picture = Ask::Picture(lines);
        let sent = self.sent.borrow().end();
        let reply = match self.guarded(picture)? {
            Some(reply) => reply,
            None => {
                thread::sleep(MARKED);
                // Only a neighbour without a mark gets more time. Whatever else is wrong ends the view now.
                self.window_state_marked()?;
                self.guarded(picture)?.ok_or_else(|| self.refused())?
            }
        };
        self.check_subject()?;
        match reply.split_once('\n') {
            Some(("off", line)) if self.fresh_input => {
                let (generation, body) = line.split_once(' ').ok_or_else(fresh::stale)?;
                let mut frame = Frame::parse(body, self.marks())?;
                frame.generation = Some(generation.parse().map_err(|_| fresh::stale())?);
                frame.sent = sent;
                Ok(frame)
            }
            Some(("off", frame)) => Frame::parse(frame, self.marks()),
            _ => Err(Self::synchronized()),
        }
    }

    fn run(&self, view: Option<&str>) -> io::Result<()> {
        use crossterm::{cursor, execute, terminal};
        use std::io::IsTerminal;
        use std::sync::mpsc::{channel, sync_channel};
        self.check()?;
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(io::Error::other("--own-window requires a terminal"));
        }
        // Before the first byte: a window that opened this view asks for its name as soon as something comes. When it is not
        // there yet, the window waits for its next reading, and takes no key until then.
        let frame = self.look(None)?;
        if let Some(word) = view {
            let job = self.subject.unwrap_or(super::snapshot::views::ANY);
            self.pin.reserve_view(word, Some(job))?;
        }
        use rustix::termios::{self, OptionalActions};
        struct Reset {
            saved: termios::Termios,
            /// Whether our terminal made arrow keys of the wheel before.
            arrows: bool,
        }
        impl Drop for Reset {
            fn drop(&mut self) {
                let _ = Screen::reset(&mut io::stdout(), self.arrows);
                let _ = execute!(io::stdout(), cursor::Show, terminal::LeaveAlternateScreen);
                // Restore and discard unread input in the same tty operation.
                if termios::tcsetattr(io::stdin(), OptionalActions::Flush, &self.saved).is_err() {
                    let _ = termios::tcflush(io::stdin(), termios::QueueSelector::IFlush);
                    let _ = termios::tcsetattr(io::stdin(), OptionalActions::Now, &self.saved);
                }
            }
        }
        // This command owns the process until exit. Leave tty cleanup to
        // Reset on the main thread, never to the signal handler.
        use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
        for sig in [SIGTERM, SIGHUP, SIGINT, SIGQUIT] {
            signal_hook::flag::register(sig, Arc::clone(&self.stopping))?;
        }
        let saved = termios::tcgetattr(io::stdin())?;
        let mut raw = saved.clone();
        raw.make_raw();
        let mut reset = Reset {
            saved,
            arrows: false,
        };
        termios::tcsetattr(io::stdin(), OptionalActions::Now, &raw)?;
        // Read ahead while tmux checks a batch. SIGKILL discards bytes
        // already in this process, but cannot flush the tty for the caller.
        // Bound read-ahead even on a slow server. Keep command batches small.
        const CHUNK: usize = 256;
        let capacity = if self.fresh_input {
            128 * 1024
        } else {
            16 * 1024
        } / CHUNK;
        let (tx, rx) = sync_channel(capacity);
        // The times never hold the reading up. On the way out nobody takes them any more, and what our terminal still sends has to be read
        // to its end all the same, or the next program gets it. They are eight bytes for each part of the text.
        let (stamp, times) = channel();
        // Another size of our terminal is an empty read, and so is the wish to stop: the view may rest for seconds. When the
        // terminal is gone both threads end, and the channel with them.
        let wakes = [
            signal_hook::consts::SIGWINCH,
            SIGTERM,
            SIGHUP,
            SIGINT,
            SIGQUIT,
        ];
        let mut signals = signal_hook::iterator::Signals::new(wakes)?;
        let (gone, woken) = (signals.handle(), tx.clone());
        let viewer = this_thread();
        thread::spawn(move || {
            let mut told = false;
            for signal in signals.forever() {
                if signal != signal_hook::consts::SIGWINCH && !std::mem::replace(&mut told, true) {
                    thread::spawn(move || give_up_the_terminal(viewer));
                }
                if woken.send(Vec::new()).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            let mut buf = [0; CHUNK];
            let mut stdin = io::stdin().lock();
            while let Ok(n) = stdin.read(&mut buf) {
                let _ = stamp.send(hook::since_boot());
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
            gone.close();
        });
        let mut typed = Typed::new(rx);
        typed.arrivals = Some(times);
        if self.sight {
            typed.sight();
        }
        if self.frame_ack {
            typed.frame_ack();
        }
        if self.answer {
            typed.answer();
        }
        if self.past {
            typed.past();
        }
        if self.escape {
            typed.escape();
        }
        if self.look {
            typed.look();
        }
        let mut out = io::stdout();
        let mut pasting = false;
        let ended = self
            .watch(frame, &mut out, &mut typed, &mut pasting)
            .map_err(|why| self.ended(why));
        // tmux has not answered, and somebody has typed: nobody knows what has become of that.
        let silent = matches!(&ended, Err(why) if why.kind() == io::ErrorKind::TimedOut);
        let lost = silent && (self.hand.get() != Hand::Empty || typed.lies_here());
        if pasting {
            // The program waits for the end mark, and would take the next keys of somebody else as text. The same
            // conditions hold as for a key, but for the wish to stop.
            self.closing.set(true);
            if self.check().is_ok() {
                let _ = self.guarded(Ask::Keys(PASTE_END, true, false, None));
            }
        }
        // Our terminal may be in the middle of a paste too. What it still sends belongs to nobody, and must not
        // reach the shell behind us, also when our display is gone.
        reset.arrows = typed.arrows();
        let _ = Screen::reset(&mut out, reset.arrows);
        let lang = crate::i18n::Lang::from_env();
        // A view with a word was opened by a program, and that one says that nobody is behind it.
        let alone = self.last || (view.is_some() && attached::nobody_behind(false));
        let sure = alone || typed.drain(&mut out, lang);
        drop(reset);
        if !sure {
            // The terminal may be gone, so this must not fail.
            let _ = writeln!(
                io::stderr(),
                "kovan: nothing came for 30 seconds; what is left of a paste reaches the next program"
            );
        }
        ended.map_err(|why| {
            if lost {
                let keys = crate::i18n::Msg::LastKeys.text(lang);
                io::Error::new(why.kind(), format!("{why}\n{keys}"))
            } else {
                why
            }
        })
    }

    /// The present, or the lines of the past that somebody looks at. The pane may write on meanwhile, and the same
    /// lines have other numbers then.
    fn look_at(&self, past: &mut Past, rows: usize) -> io::Result<Frame> {
        for _ in 0..3 {
            let Some(lines) = past.lines(rows) else { break };
            let frame = self.look(Some(lines))?;
            if frame.other_screen {
                past.gone();
                break;
            }
            if !past.moved(frame.lengths, rows) {
                return Ok(frame);
            }
        }
        // It writes more quickly than anybody reads: one more try would not be better than the last one.
        self.look(past.lines(rows))
    }

    /// `said` is `HASH;N`: gives the question with that hash that digit, or says why not. The look and the key are two steps, and tmux
    /// sends the key only when the pane has written nothing since the look. What the program has decided and not written yet nobody
    /// can know. Something that turns on the screen makes that number move under the same question, so we look again for a while.
    ///
    /// While a digit for the same question is on its way, from this view or another one, we say no, a moment later: the next question
    /// may come up while we look.
    fn give_answer(&self, said: &[u8]) -> io::Result<&'static str> {
        use question::{look, verdict, Verdict};
        let Some((hash, n)) = std::str::from_utf8(said)
            .ok()
            .and_then(|said| said.split_once(';'))
            .and_then(|(hash, n)| Some((hash, n.parse().ok()?)))
        else {
            return Ok("refused");
        };
        let begun = Instant::now();
        let mut word = "moving";
        while begun.elapsed() < MOVING {
            // What is wrong ends the view at its next look.
            if self.check().is_err() {
                return Ok("refused");
            }
            let Ok(look) = look(self.mux, self.pin) else {
                return Ok("refused");
            };
            match verdict(look.question.as_deref(), hash, n) {
                Verdict::Go => {}
                Verdict::Changed => return Ok("changed"),
                Verdict::Refused => return Ok("refused"),
            }
            // A key that somebody has typed here can be the answer already, and the program has written nothing since.
            let now = hook::since_boot();
            if self.typed.get() == Some(question::UNKNOWN) {
                self.typed.set(look.generation());
            }
            let after = look.after_a_digit(hash, self.typed.get(), now);
            let Some(after) = after else {
                word = "refused";
                thread::sleep(SOON);
                continue;
            };
            word = "moving";
            if self.guarded(Ask::Answer(n, &look, &after))?.is_some() {
                return Ok("sent");
            }
            thread::sleep(AT_ONCE);
        }
        Ok(word)
    }

    /// What the program in the pane has copied since the last look goes to our terminal as a program's own word for it, or why it does not.
    /// When another pane has copied in the same moment nobody can say whose the buffer is, and nobody gets the text of another agent.
    fn hand_on(
        &self,
        out: &mut io::Stdout,
        copies: &mut Copies,
        now: Counts,
        unseen: bool,
    ) -> io::Result<()> {
        let word = match copies.news(now, unseen) {
            News::None => return Ok(()),
            News::Unseen => copies::said("unseen"),
            // tmux keeps the last fifty. One that is gone already was copied long ago.
            News::Look(name) => {
                let ask = self.mux.client(&["-N", "show-buffer", "-b", &name]);
                let text = exchange(ask, None);
                text.map_or_else(|_| copies::said("unsure"), |text| copies::word(&text))
            }
            News::Unsure => copies::said("unsure"),
            News::Off => copies::said("off"),
        };
        out.write_all(word.as_bytes())?;
        out.flush()
    }

    /// Whether somebody has decided on the size of this window, by a value of its own for `window-size`. Then it is not
    /// ours to change, and the value is not ours to take away. Asked each time, because they can do it at any time.
    fn fixed(&self) -> bool {
        let dest = self.pin.dest();
        let own = ["-N", "show-options", "-wqv", "-t", &dest, "window-size"];
        self.mux.query(&own).map_or(true, |value| !value.is_empty())
    }

    /// Shows the pane and sends the keys, until somebody leaves or a condition fails.
    fn watch(
        &self,
        mut frame: Frame,
        out: &mut io::Stdout,
        typed: &mut Typed,
        pasting: &mut bool,
    ) -> io::Result<()> {
        use crossterm::{cursor, execute, terminal};
        use std::sync::mpsc::RecvTimeoutError;
        execute!(
            out,
            terminal::EnterAlternateScreen,
            terminal::DisableLineWrap,
            cursor::Hide
        )?;
        write!(out, "{}{FIRST}", Screen::NO_ARROWS)?;
        out.flush()?;
        typed.asked(false);
        let mut screen = Screen::new(self.links);
        let mut pace = FramePace::new(self.frame_ack);
        let mut receipts = InputReceipts::default();
        let mut refused_paste = false;
        let mut admitted: Option<InputReceipt> = None;
        let mut tail = None;
        let mut middle = Middle::default();
        // Since when the server has not answered.
        let mut late = None;
        let mut wait = FLOWING;
        let mut looked = Instant::now();
        let mut took = SOON;
        // When the last picture had gone out, and how long our terminal took to take it.
        let mut drawn = looked;
        let mut drew = Duration::ZERO;
        // When somebody typed last.
        let mut hands = looked;
        let mut tries = 0;
        let mut past = Past::default();
        // Where the bar beside our picture stands, by our last word, and the wish of it that still wants an answer.
        let mut place = (0, 0);
        let mut wish = None;
        let mut typing = None;
        let mut key_since_look = false;
        let mut letters = Letters::default();
        let mut unseen = false;
        let mut answers = 0usize;
        let mut fit = self.fit.then(|| Fit::new(Instant::now()));
        let mut copies = Copies::default();
        let mut small = Small::default();
        // Whether text without marks has got them from us, and our terminal does not know yet that they are wanted.
        let mut given = false;
        // What our terminal has said of its colours, until tmux has it.
        let mut colours: Option<String> = None;
        let lang = crate::i18n::Lang::from_env();
        loop {
            if let Some(now) = self.counted.take() {
                self.hand_on(out, &mut copies, now, unseen)?;
            }
            if let Some((text, ground)) = colours.as_deref().and_then(|both| both.split_once(';')) {
                // It says them once. The view is good without them, and the next look says what is really wrong.
                if let Ok(Some(_)) = self.guarded(Ask::Look(text, ground)) {
                    colours = None;
                }
            }
            let size = terminal::size()?;
            let typed_now = Fit::after_key(&mut typing, looked);
            if let Some(fit) = fit.as_mut().filter(|_| past.below().is_none()) {
                if frame.others > 0 {
                    fit.beside(Instant::now());
                } else if fit.due(size, frame.size(), typed_now, Instant::now(), looked) {
                    // Refused: somebody looks at it. It may also fail, for example by a hook of the user. The view is good
                    // without it, and the next look says what is really wrong.
                    if let Some(window) = frame.window_for(size).filter(|_| !self.fixed()) {
                        fit.had |= matches!(
                            self.guarded(Ask::Fit(size.0, window, frame.panes)),
                            Ok(Some(_))
                        );
                    }
                    wait = FLOWING;
                } else if fit.waits() {
                    wait = wait.min(FLOWING);
                }
            }
            // The last row says that this is the past.
            let rows = usize::from(size.1).saturating_sub(1);
            let hold = pace.hold(Instant::now());
            if hold.is_none() && (!self.frame_ack || !unseen) {
                let previous = screen.paints;
                screen.arrows(out, self.subject.is_none() && frame.other_screen)?;
                let painting = Instant::now();
                let marks = if let Some(below) = past.below() {
                    let note = crate::i18n::Msg::LookingBack.text(lang);
                    screen.show_past(out, &frame, (below, note), size)?
                } else {
                    screen.show(out, &frame, size)?
                };
                // Where nothing has changed nothing is written, and the last picture still counts.
                if painting.elapsed() > AT_ONCE {
                    drew = painting.elapsed();
                    drawn = Instant::now();
                } else if drawn < looked {
                    drew = Duration::ZERO;
                }
                // A click sent before we entered history can still be in flight.
                if screen.mouse() {
                    typed.mouse_utf8 = screen.mouse_utf8();
                    past.mouse_utf8 = typed.mouse_utf8;
                }
                if let Some(marks) = marks {
                    typed.asked(marks);
                }
                let pane = (!frame.other_screen).then_some(frame.lengths);
                let now = pane.map_or((0, 0), |pane| past.place(pane, rows));
                let led = wish.take().map(|n: usize| format!(";{n}"));
                if self.past && (std::mem::replace(&mut place, now) != now || led.is_some()) {
                    let led = led.unwrap_or_default();
                    write!(out, "\x1b]5682;past;{};{}{led}\x1b\\", now.0, now.1)?;
                    out.flush()?;
                }
                if self.fresh_input {
                    if *pasting || refused_paste || frame.half {
                        // A client can only return a receipt on the same byte
                        // stream. Never request one between paste delimiters.
                        // A literal OSC inside the user's text stays literal.
                    } else if past.below().is_some() {
                        receipts.invalidate();
                    } else if let Some(id) = receipts.issue(
                        &frame,
                        screen.paints != previous,
                        hook::since_boot(),
                        |frame| self.asks(frame),
                    )? {
                        pace.mark(out, id)?;
                    }
                } else if screen.paints != previous {
                    pace.mark(out, screen.paints)?;
                }
                for _ in 0..std::mem::take(&mut answers) {
                    write!(out, "{PRESENT}")?;
                    out.flush()?;
                }
            }
            // A deadline crossed during this iteration must not add
            // another full poll interval to a withheld picture.
            let timeout = match (hold, pace.hold(Instant::now())) {
                (Some(_), None) => Duration::ZERO,
                (_, Some(left)) => wait.min(left),
                _ => wait,
            };
            let mut came = typed.next(timeout);
            // All the receipts that lie here are taken at once. Each look asks for one more, so with one for each look the line would never
            // grow shorter again, and the keys lie behind them.
            let mut received = None;
            while let Ok(typed::Batch {
                kind: Kind::FrameAck(n),
                ..
            }) = came
            {
                received = Some(pace.receipt(n, Instant::now()));
                if self.fresh_input && !unseen {
                    receipts.accept(n, typed.arrived.unwrap_or_else(hook::since_boot));
                }
                came = typed.next(Duration::ZERO);
            }
            match came {
                Err(RecvTimeoutError::Timeout) if received.is_some() => {
                    if received == Some(false) || unseen || pace.hold(Instant::now()).is_some() {
                        continue;
                    }
                    // The last read may itself be old. Take a new one before painting.
                }
                Ok(batch) if batch.kind == Kind::Look => {
                    colours = String::from_utf8(batch.bytes).ok();
                    wait = wait.min(SOON);
                    continue;
                }
                Ok(typed::Batch {
                    kind: Kind::Resume(n),
                    ..
                }) => {
                    if self.fresh_input && !unseen && receipts.resume(n, hook::since_boot()) {
                        write!(out, "\x1b]5682;resumed;{n}\x1b\\")?;
                        out.flush()?;
                    }
                    continue;
                }
                Ok(batch) if batch.kind == Kind::Unseen => {
                    receipts.invalidate();
                    unseen = true;
                    copies.away = true;
                    wait = UNSEEN;
                    continue;
                }
                // Somebody who pulls at the edge of a window makes many sizes in a moment.
                Ok(batch) if batch.kind == Kind::Woken => {
                    self.check_subject()?;
                    wait = wait.min(FLOWING.saturating_sub(looked.elapsed()).max(SOON));
                    continue;
                }
                Ok(batch) if batch.kind == Kind::Seen => {
                    unseen = false;
                    answers += usize::from(self.present);
                }
                Ok(batch) if batch.kind == Kind::Answer => {
                    // Who does not see this view has not read what stands here now.
                    let word = if unseen
                        || (self.fresh_input && receipts.current(hook::since_boot()).is_err())
                    {
                        "refused"
                    } else {
                        self.give_answer(&batch.bytes)?
                    };
                    let hash = String::from_utf8_lossy(&batch.bytes[..64]);
                    write!(out, "\x1b]5682;answered;{hash};{word}\x1b\\")?;
                    out.flush()?;
                    if word == "sent" {
                        typing = Some(Instant::now());
                        past.leave();
                    }
                    wait = took.clamp(AT_ONCE, SOON);
                    continue;
                }
                // The view alone moves. Who does not see it has not pulled, and a program with the other screen has no past.
                Ok(batch) if batch.kind == Kind::Past => {
                    let n = std::str::from_utf8(&batch.bytes);
                    wish = n.ok().and_then(|n| n.parse().ok());
                    if let Some(n) = wish.filter(|_| !unseen && !frame.other_screen) {
                        hands = Instant::now();
                        past.to(n, frame.lengths, rows);
                    }
                }
                Ok(mut batch) => {
                    let mut suffix = tail.take();
                    hands = Instant::now();
                    self.check_subject()?;
                    if refused_paste {
                        // A rejected paste cannot turn into ordinary keys, even
                        // when its last delimiter arrives across several reads.
                        if batch.kind != Kind::Marked {
                            return Err(fresh::stale());
                        }
                        refused_paste = batch.open;
                        continue;
                    }
                    if batch.bytes.contains(&0x1d) {
                        return Ok(());
                    }
                    // What is for the view alone, or is refused and said, says nothing of the keys before it.
                    let before = self.hand.get();
                    if batch.by_hand(typed.mouse_utf8) {
                        self.hand.set(Hand::Held);
                    }
                    // Who types is there, also when our terminal forgets to say so. What came meanwhile is not on the screen.
                    let old = std::mem::take(&mut unseen) && {
                        let next = self.look_at(&mut past, rows)?;
                        looked = Instant::now();
                        std::mem::replace(&mut frame, next) != frame
                    };
                    let pane = (!frame.other_screen).then_some(frame.lengths);
                    let looking = past.below().is_some();
                    if !looking {
                        past.first_below = frame.first_below(rows);
                    }
                    if batch.kind == Kind::Marked {
                        past.leave();
                    } else {
                        let (first, view) =
                            past.takes(&batch.bytes, pane, rows, screen.mouse(), old);
                        // A return key can leave the rest of this same read
                        // queued behind the repaint. Never let its suffix
                        // submit a partial or default answer to an unseen
                        // prompt. An identified paste goes to the program
                        // as a whole and does not take this transition.
                        let returning = view && (looking || old) && past.below().is_none();
                        if !returning || !batch.bytes.iter().any(|b| matches!(b, b'\r' | b'\n')) {
                            typed.split(&mut batch, first);
                        }
                        if view {
                            // For the view alone. The picture of it is the next one.
                            self.hand.set(before);
                            frame = self.look_at(&mut past, rows)?;
                            looked = Instant::now();
                            wait = FLOWING;
                            continue;
                        }
                    }
                    // A line that stands still for a moment brings the letters and the Enter behind them at once. Codex takes that for a
                    // paste, so the Enter goes by itself.
                    let behind = batch.enter_behind().filter(|_| suffix.is_none());
                    if let Some(first) = behind {
                        if self.stands() == Stands::Agent("codex") {
                            typed.split(&mut batch, first);
                        }
                    }
                    let enters = batch.kind == Kind::Keys && batch.bytes.first() == Some(&b'\r');
                    let soon = enters && letters.soon(typed.arrived, Instant::now());
                    let here = |at| hook::since_boot().saturating_sub(at);
                    let lain = self.fresh_input && typed.arrived.map_or(0, here) > LAIN_LONG;
                    let hold = soon || enters && letters.hold(lain, Instant::now());
                    if hold && self.stands() == Stands::Agent("codex") {
                        let before = if soon {
                            Target::read(self.stands(), &letters.front)
                        } else {
                            self.asks(&frame)
                        };
                        let asked = Instant::now();
                        if letters.asks(lain) {
                            self.look_at(&mut past, rows)?;
                            letters.answered(asked, Instant::now());
                        }
                        thread::sleep(letters.pause(lain, Instant::now()));
                        let waited = Instant::now();
                        frame = self.look_at(&mut past, rows)?;
                        // Half a picture does not say whether something is asked. A program that forgets its end holds nobody up for long.
                        while frame.half && waited.elapsed() < LONGEST {
                            thread::sleep(AT_ONCE);
                            frame = self.look_at(&mut past, rows)?;
                        }
                        looked = Instant::now();
                        // It was typed for the line. A question that has come while it waited here gets no yes of it: the words stay in the
                        // box, and the person sees the question first. With receipts that is decided below, and said. But a window can say
                        // that it shows the question before an Enter comes that was typed with its letters: that receipt does not count.
                        if before.is_followed_by(&self.asks(&frame)) {
                            if !self.fresh_input {
                                self.hand.set(Hand::Empty);
                                wait = AT_ONCE;
                                continue;
                            }
                            if soon {
                                receipts.lock();
                            }
                        }
                    }
                    // Of letters that go together the first one has waited longest.
                    let from_hand = typed.arrived;
                    let mut last = from_hand;
                    let front = batch.plain().then(|| frame.captured_text().to_owned());
                    self.check()?;
                    // While a picture waits for its receipt nobody looks, and that is just when a line is silent. What stands there now
                    // decides whether a question of an agent is on the screen.
                    if self.fresh_input
                        && (self.subject.is_none() || batch.stops())
                        && !*pasting
                        && past.below().is_none()
                        && looked.elapsed() > SOON
                    {
                        frame = self.look_at(&mut past, rows)?;
                        looked = Instant::now();
                    }
                    let came = hook::since_boot();
                    if self.fresh_input && !*pasting && !receipts.locked && self.settles() {
                        // The time that we have waited does not make a key late.
                        let seen = || receipts.current(came).ok();
                        suffix = suffix.or_else(|| Some(seen()?.with(Timing::Suffix(came))));
                        frame = self.look_at(&mut past, rows)?;
                        looked = Instant::now();
                    }
                    // A paste ends as it began. Behind a refusal nothing goes on by itself.
                    let mut guarded = self.fresh_input
                        && if *pasting {
                            admitted.is_some()
                        } else {
                            receipts.locked || self.guards(&frame)
                        };
                    // Behind a receipt it is refused and said, and the view goes on.
                    if guarded && *pasting && batch.outdated(frame.bracketed()) {
                        return Err(Self::too_late(batch.kind));
                    }
                    wait = took.clamp(AT_ONCE, SOON);
                    let sent = if guarded {
                        // Never fall back to unguarded keys, even while the first
                        // receipt, a resized view or an idle refresh is in flight.
                        let receipt = if *pasting {
                            // A bracketed paste is one input. Its opening was
                            // authorized while fresh. Echo and time spent copying
                            // do not invalidate its tail. Pin and mode still apply.
                            // The rest of the text never goes to a different question.
                            if batch.kind != Kind::Marked {
                                return Err(fresh::stale());
                            }
                            admitted.clone().map(|r| r.with(Timing::PasteContinuation))
                        } else {
                            // The age of a key right behind a paste was judged at its
                            // arrival, not when a slow tmux has finished the paste.
                            // So is that of a key that waited for who stands in front.
                            suffix
                                .filter(|_: &InputReceipt| {
                                    !receipts.locked
                                        && batch.kind == Kind::Keys
                                        && batch.bytes.len() <= 32
                                        && !batch.open
                                })
                                .or_else(|| receipts.typed(typed.arrived, hook::since_boot()).ok())
                                .or_else(|| {
                                    let now = hook::since_boot();
                                    let came = batch.stops().then_some(typed.arrived)?;
                                    receipts.stopping(came, now).ok()
                                })
                                // The rest of a text that got its marks from us is no key, whatever it looks like.
                                .filter(|_| !given || batch.wants_marks(given).is_none())
                        };
                        // Beside a program that draws without a pause each sending is a race. With one for each letter a slow view falls
                        // behind the hand, further with every key. So the letters that wait here go together, by the receipt of the first
                        // and oldest. Each has to have a good one of its own that asked nothing: what was typed at a question waits.
                        let calm = !*pasting && receipt.as_ref().is_some_and(InputReceipt::is_calm);
                        while calm && batch.plain() && batch.bytes.len() < TOGETHER {
                            match typed.next(Duration::ZERO) {
                                Ok(typed::Batch {
                                    kind: Kind::FrameAck(n),
                                    ..
                                }) => {
                                    pace.receipt(n, Instant::now());
                                    receipts
                                        .accept(n, typed.arrived.unwrap_or_else(hook::since_boot));
                                }
                                Ok(next) => {
                                    let own = receipts.typed(typed.arrived, hook::since_boot());
                                    let fits = batch.bytes.len() + next.bytes.len() <= TOGETHER;
                                    if fits && next.plain() && own.is_ok_and(|r| r.is_calm()) {
                                        batch.bytes.extend(next.bytes);
                                        last = typed.arrived;
                                    } else {
                                        typed.back(next);
                                        break;
                                    }
                                }
                                Err(_) => break,
                            }
                        }
                        let sent = self.offer(
                            &batch,
                            *pasting,
                            typed.mouse_utf8,
                            &mut frame,
                            &mut looked,
                            receipt,
                        )?;
                        given = false;
                        sent.map(|(_, receipt)| admitted = batch.open.then_some(receipt))
                            .is_some()
                    } else {
                        // The program has nothing of a paste before its first part, so that one can wait. Of the later ones nobody knows what
                        // it makes of them under another mode.
                        let begun = Instant::now();
                        let waits =
                            |kind| kind == Kind::Marked && !*pasting && begun.elapsed() < PROMPT;
                        loop {
                            let bracketed = frame.bracketed();
                            let marks = batch.wants_marks(given).filter(|_| bracketed);
                            let mut paste = Vec::new();
                            if let Some((first, text)) = marks {
                                typed.split(&mut batch, first);
                                if text {
                                    paste = [PASTE_START, &batch.bytes, PASTE_END].concat();
                                }
                            }
                            if marks.is_none() && batch.outdated(bracketed) {
                                if !waits(batch.kind) {
                                    return Err(Self::too_late(batch.kind));
                                }
                                thread::sleep(SOON);
                            } else {
                                let bytes = if paste.is_empty() {
                                    &batch.bytes
                                } else {
                                    &paste
                                };
                                let keys = Ask::Keys(bytes, bracketed, typed.mouse_utf8, None);
                                let sent = self.guarded(keys)?.is_some();
                                if sent || !waits(batch.kind) {
                                    given = bracketed && !batch.marks && (given || marks.is_some());
                                    break sent;
                                }
                            }
                            frame = self.look(None)?;
                            looked = Instant::now();
                            // A program that began meanwhile can be an agent with a question, and the paste was not made for that. Who
                            // stood here when the paste came says nothing about it, so that is asked anew.
                            if self.fresh_input && !*pasting {
                                self.agent.set(None);
                                if self.settles() {
                                    frame = self.look(None)?;
                                    looked = Instant::now();
                                }
                                if self.guards(&frame) {
                                    guarded = true;
                                    break false;
                                }
                            }
                        }
                    };
                    if !sent {
                        if guarded {
                            // No replay. Ask the client for a new receipt. Do
                            // not expose the bytes or count them as characters.
                            write!(out, "\x1b]5682;refused;stale;{}\x1b\\", batch.bytes.len())?;
                            out.flush()?;
                            self.hand.set(before);
                            if *pasting {
                                // Close the bracket only, never send the tail.
                                if self
                                    .guarded(Ask::Keys(PASTE_END, true, false, None))?
                                    .is_none()
                                {
                                    return Err(fresh::stale());
                                }
                                *pasting = false;
                            }
                            admitted = None;
                            refused_paste = batch.open;
                            receipts.lock();
                            frame = self.look_at(&mut past, rows)?;
                            looked = Instant::now();
                            wait = FLOWING;
                            continue;
                        }
                        // The look has every condition but the paste mode, so it ends the view when one of
                        // them fails. Otherwise the program changed that mode since our last look, as a prompt
                        // does at each line. Keys mean the same under both, so they go out again.
                        frame = self.look(None)?;
                        // Text without marks is what it was, where the program has just left them. The program may have the
                        // first part of a paste with marks already.
                        if batch.kind == Kind::Marked
                            || (batch.outdated(frame.bracketed())
                                && batch.wants_marks(false).is_none())
                        {
                            return Err(Self::too_late(batch.kind));
                        }
                        tries += 1;
                        if tries > 5 {
                            return Err(self.refused());
                        }
                        if pace.hold(Instant::now()).is_none() {
                            let previous = screen.paints;
                            if let Some(marks) = screen.show(out, &frame, terminal::size()?)? {
                                typed.asked(marks);
                            }
                            if screen.paints != previous && !self.fresh_input {
                                pace.mark(out, screen.paints)?;
                            } else if screen.paints != previous && !*pasting && !frame.half {
                                // The numbers of receipts are of another count than those of pictures.
                                let now = hook::since_boot();
                                let id = receipts.issue(&frame, true, now, |f| self.asks(f))?;
                                id.map_or(Ok(()), |id| pace.mark(out, id))?;
                            }
                        }
                        typed.again(batch);
                        continue;
                    }
                    tries = 0;
                    typing = Some(Instant::now());
                    let on_the_way = |at| hook::since_boot().saturating_sub(at);
                    if let Some(front) = front {
                        // Letters that came in one read have waited before us.
                        let late = from_hand.is_some_and(|at| on_the_way(at) > HELD_UP);
                        let late = late || batch.many();
                        letters.sent(late, [from_hand, last], front, Instant::now());
                    }
                    key_since_look |= batch.kind == Kind::Keys;
                    if guarded && *pasting && !batch.open && typed.has_ready_keys() {
                        tail = typed.arrived.and_then(|at| {
                            Some(receipts.current(at).ok()?.with(Timing::Suffix(at)))
                        });
                    }
                    *pasting = batch.open;
                    // While keys come one behind the other the program writes, and somebody watches it. So a look is owed as soon as after a
                    // picture that flows, and later only where a look takes long: the keys go first, and looks have a quarter of the time.
                    // The last picture of somebody who has just come back is one of the past.
                    // Over a slow line it is the picture that takes long, and the keys lie behind it: they get their time from its end on.
                    let owed = FLOWING.max((took + drew) * 3).min(LONGEST);
                    if looked.max(drawn).elapsed() < owed && !looking {
                        continue;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
                Err(RecvTimeoutError::Timeout) => (),
            }
            let begun = Instant::now();
            let next = match self.look_at(&mut past, rows) {
                Ok(next) => next,
                // A look changes nothing, so it can be asked again. The last picture stays meanwhile. A key is another matter:
                // when nobody answers it, nobody knows whether it has arrived, and the view ends.
                Err(why)
                    if why.kind() == io::ErrorKind::TimedOut
                        && late.get_or_insert(begun).elapsed() < STANDS =>
                {
                    wait = FLOWING;
                    continue;
                }
                Err(why) => return Err(why),
            };
            late = None;
            looked = Instant::now();
            took = looked - begun;
            letters.answered(begun, looked);
            // The past stands still, and who has just come back or asks for the picture of now gets it as it is.
            let whole = unseen || answers > 0 || wish.is_some() || past.below().is_some();
            if middle.waits(next.half, whole, looked) {
                wait = SOON;
                continue;
            }
            pace.echo |= std::mem::take(&mut key_since_look);
            wait = if unseen {
                UNSEEN
            } else if next != frame {
                if self.smooth && (!self.frame_ack || pace.enabled) {
                    SMOOTH
                } else if hands.elapsed() < HANDS {
                    FLOWING
                } else {
                    WRITING
                }
            } else {
                LONGEST.min(wait * 2)
            };
            if self.sizes && !unseen && past.below().is_none() {
                if let Some((columns, rows)) =
                    small.word(next.size(), size, next.others > 0, looked)
                {
                    write!(out, "\x1b]5682;size;{columns};{rows}\x1b\\")?;
                    out.flush()?;
                }
            }
            frame = next;
        }
    }
}

pub(super) fn run(mux: &Mux, op: &str, args: &[&str]) -> io::Result<()> {
    match (op, args) {
        ("flow", args) => flow::run(mux, args),
        ("machine-flow", []) => flow::receive(mux),
        ("machines", ["--help" | "-h"]) => {
            println!(
                "kovan machines FILE [--json]   Show configured endpoints and pane identities\n\
                 kovan machines FILE --config --json   Print the checked file, contact nobody"
            );
            Ok(())
        }
        ("machines", [file]) => list(file, false),
        ("machines", [file, "--json"]) => list(file, true),
        ("machines", [file, "--config", "--json"] | [file, "--json", "--config"]) => {
            configured(file)
        }
        ("roster", ["--local"]) => roster::list_with_local(mux, false),
        ("roster", ["--local", "--json"] | ["--json", "--local"]) => {
            roster::list_with_local(mux, true)
        }
        ("roster", []) => roster::list(false),
        ("roster", ["--json"]) => roster::list(true),
        ("desk", [file]) => desk::open(file, false),
        ("desk", [file, "--mesh"]) => desk::open(file, true),
        ("internal-machines", [file, "local"]) => desk::rail(mux, file, false),
        ("internal-machines", [file, "mesh"]) => desk::rail(mux, file, true),
        ("internal-machines", ["keep", control, host]) => keep::run(control, host),
        ("internal-machines", ["join-routes", raw, encoded, start, kept @ ..])
            if kept.len() < 2 =>
        {
            keep_keys();
            let machine: Machine = serde_json::from_str(raw)?;
            validate(std::slice::from_ref(&machine))?;
            let pin = Pin::parse(encoded)?;
            let routes = machine
                .ssh
                .as_ref()
                .filter(|_| machine.input)
                .ok_or_else(|| io::Error::other("explicit SSH input required"))?;
            let start = start.parse().map_err(io::Error::other)?;
            // One question first, and then ssh once: it reads the terminal by itself, so nobody could say which keys it has taken.
            if let Some(control) = kept.first().map(Path::new) {
                let over =
                    |verb, pin, tty| machine.command_over(verb, pin, tty, start, Some(control));
                if start < routes.aliases.len()
                    && over("true", None, false)
                        .and_then(|command| exchange_with_timeout(command, None, OVER_TIMEOUT))
                        .is_ok()
                {
                    return Err(over("machine-join", Some(&pin), true)?.exec());
                }
            }
            let index = machine.input_route(routes, start)?;
            Err(machine
                .command_at("machine-join", Some(&pin), true, index)?
                .exec())
        }
        ("machine-inventory", []) => {
            serde_json::to_writer(io::stdout().lock(), &inventory(mux)?)?;
            Ok(())
        }
        ("operator-inventory", []) => {
            let grant = Operator::load_labels()?;
            serde_json::to_writer(io::stdout().lock(), &read_rows(mux, None, Some(&grant))?)?;
            Ok(())
        }

        ("machine-join", [_]) => Err(io::Error::other("explicit input required for machine-join")),
        ("machine-join", [encoded, mode @ ("--interactive" | "--operator"), extra @ ..]) => {
            let (mut own, mut follow, mut fit, mut beside) = (false, false, false, false);
            let (mut sight, mut present, mut last, mut answer) = (false, false, false, false);
            let mut past = false;
            let mut copies = false;
            let mut sizes = false;
            let mut look = false;
            let mut escape = false;
            let mut smooth = false;
            let mut frame_ack = false;
            let mut fresh_input = false;
            let mut links = false;
            let mut view = None;
            let mut rest = extra;
            while !rest.is_empty() {
                rest = match rest {
                    ["--own-window", rest @ ..] if !own => {
                        own = true;
                        rest
                    }
                    ["--follow-pane", rest @ ..] if !follow => {
                        follow = true;
                        rest
                    }
                    ["--fit", rest @ ..] if !fit => {
                        fit = true;
                        rest
                    }
                    ["--beside", rest @ ..] if !beside => {
                        beside = true;
                        rest
                    }
                    ["--sight", rest @ ..] if !sight => {
                        sight = true;
                        rest
                    }
                    ["--present", rest @ ..] if !present => {
                        present = true;
                        rest
                    }
                    ["--sizes", rest @ ..] if !sizes => {
                        sizes = true;
                        rest
                    }
                    ["--look", rest @ ..] if !look => {
                        look = true;
                        rest
                    }
                    ["--answer", rest @ ..] if !answer => {
                        answer = true;
                        rest
                    }
                    ["--past", rest @ ..] if !past => {
                        past = true;
                        rest
                    }
                    ["--copies", rest @ ..] if !copies => {
                        copies = true;
                        rest
                    }
                    ["--escape", rest @ ..] if !escape => {
                        escape = true;
                        rest
                    }
                    ["--fresh-input", rest @ ..] if !fresh_input => {
                        fresh_input = true;
                        rest
                    }
                    ["--frame-ack", rest @ ..] if !frame_ack => {
                        frame_ack = true;
                        rest
                    }
                    ["--smooth", rest @ ..] if !smooth => {
                        smooth = true;
                        rest
                    }
                    ["--links", rest @ ..] if !links => {
                        links = true;
                        rest
                    }
                    ["--last", rest @ ..] if !last => {
                        last = true;
                        rest
                    }
                    ["--view", word, rest @ ..] if view.is_none() => {
                        view = Some(*word);
                        rest
                    }
                    _ => return Err(io::Error::other("invalid machine-join flags")),
                };
            }
            if (follow || fit || beside || sight || last || links || smooth) && !own {
                return Err(io::Error::other(
                    "--follow-pane, --fit, --beside, --sight, --last, --links and --smooth need --own-window",
                ));
            }
            if fresh_input && !(frame_ack && last) {
                return Err(io::Error::other(
                    "--fresh-input needs --frame-ack and --last",
                ));
            }
            if frame_ack && !(smooth && sight && own) {
                return Err(io::Error::other(
                    "--frame-ack needs --own-window --smooth --sight",
                ));
            }
            if present && !sight {
                return Err(io::Error::other("--present needs --sight"));
            }
            if sizes && !present {
                return Err(io::Error::other("--sizes needs --present"));
            }
            if look && !sight {
                return Err(io::Error::other("--look needs --sight"));
            }
            if answer && !sight {
                return Err(io::Error::other("--answer needs --sight"));
            }
            if past && !sight {
                return Err(io::Error::other("--past needs --sight"));
            }
            if copies && !sight {
                return Err(io::Error::other("--copies needs --sight"));
            }
            if escape && !sight {
                return Err(io::Error::other("--escape needs --sight"));
            }
            let p = Pin::parse(encoded)?;
            check_target(mux, &p)?;
            let socket =
                mux.query(&["display-message", "-p", "-t", &p.dest(), "#{socket_path}"])?;
            let operator_session = granted(mux, &p, &socket, *mode == "--operator")?;
            if own {
                let subject = crate::detect::launcher::subject(p.pid);
                if subject.is_none() && !follow {
                    return Err(io::Error::other(
                        "own-window foreground identity unavailable",
                    ));
                }
                return OwnWindow {
                    mux,
                    pin: &p,
                    stopping: Arc::new(AtomicBool::new(false)),
                    closing: Cell::new(false),
                    marks: OnceCell::new(),
                    subject: subject.filter(|_| !follow),
                    fit,
                    beside,
                    sight,
                    present,
                    sizes,
                    look,
                    answer,
                    past,
                    copies,
                    counted: Cell::new(None),
                    escape,
                    smooth,
                    frame_ack,
                    fresh_input,
                    agent: Cell::new(None),
                    unclear: Cell::new(false),
                    sent: RefCell::default(),
                    links,
                    typed: Cell::new(None),
                    hand: Cell::default(),
                    last,
                    socket: &socket,
                    operator_session,
                }
                .run(view);
            }
            check_attachment(mux, &p.dest())?;
            if attached::is_watched() {
                if let Some(word) = view {
                    p.reserve_view(word, None)?;
                }
                let mut client = Command::new(crate::core_path());
                client.args(&mux.socket);
                client.args(p.attach_args(operator_session.as_deref()));
                client.env_remove("TMUX").env_remove("TMUX_PANE");
                return Err(attached::become_client(client));
            }
            if operator_session.is_some() {
                let (file, mux) = (Operator::file()?, mux.clone());
                return attached::watch(move |client| {
                    Operator::right(&file, &socket, || session_of(&mux, client))
                });
            }
            let file =
                super::home::activity::file().ok_or_else(|| io::Error::other("Invalid path"))?;
            attached::watch(move |_| super::home::activity::right(&file, &socket))
        }
        ("transfer", rest) => transfer(rest),
        ("machine-receive", [encoded]) => receive(mux, &Pin::parse(encoded)?),
        _ => Err(io::Error::other("see kovan --help for machine commands")),
    }
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Proposal {
    pub version: u8,
    pub request: String,
    pub origin: String,
    pub from: String,
    pub destination: String,
    pub to: String,
    pub title: String,
    pub note: String,
    pub stage: String,
}
fn endpoint<'a>(hosts: &'a [Machine], arg: &str) -> io::Result<(&'a Machine, Pin)> {
    let (name, raw) = arg
        .split_once('/')
        .ok_or_else(|| io::Error::other("use the machine/pin value from machines FILE"))?;
    let host = hosts
        .iter()
        .find(|m| m.name == name)
        .ok_or_else(|| io::Error::other("unknown machine"))?;
    Ok((host, Pin::parse(raw)?))
}
fn transfer(args: &[&str]) -> io::Result<()> {
    let [file, from, to, "--id", request, "--note", note, options @ ..] = args else {
        return Err(io::Error::other(
            "transfer FILE FROM TO --id REQUEST --note TEXT [--stage STAGE]",
        ));
    };
    let stage = match options {
        [] => "build",
        ["--stage", label] => label,
        _ => return Err(io::Error::other("invalid stage flag")),
    };
    session_name(request)?;
    let hosts = load(file)?;
    let (src, a) = endpoint(&hosts, from)?;
    let (dst, b) = endpoint(&hosts, to)?;
    if src.name == dst.name {
        return Err(io::Error::other("choose distinct machines"));
    }
    let row = src
        .snapshot()?
        .into_iter()
        .find(|row| row.pin == a && row.available)
        .ok_or_else(|| io::Error::other("source changed or unavailable"))?;
    let proposal = Proposal {
        version: PROTOCOL,
        request: request.to_string(),
        origin: src.name.clone(),
        from: a.encode(),
        destination: dst.name.clone(),
        to: b.encode(),
        title: row.task,
        note: note.to_string(),
        stage: stage.to_string(),
    };
    proposal.validate()?;
    let output = dst
        .request(
            "machine-receive",
            Some(&b),
            Some(serde_json::to_vec(&proposal)?),
        )
        .map_err(|_| {
            io::Error::other(
                "no confirmed receipt; check destination history before retrying with the same ID",
            )
        })?;
    if let Some(code) = refusal(&output) {
        let hint = match code {
            "conflict" => "conflict: this request ID is taken by another proposal; use a new ID",
            "busy" => "busy: the target holds a task or handoff; retry later with the same ID",
            "unavailable" => "unavailable: the target cannot be confirmed; refresh its pin",
            _ => "recheck the target, task and request ID",
        };
        return Err(io::Error::other(format!(
            "destination refused the proposal; {hint}"
        )));
    }
    let receipt: Receipt = serde_json::from_slice(&output)?;
    if receipt.request != *request
        || receipt.to != b.encode()
        || !super::valid_id(&receipt.id, 'h')
        || !matches!(
            receipt.state.as_str(),
            "pending" | "assigning" | "accepted" | "cancelled" | "restored" | "expired"
        )
    {
        return Err(io::Error::other("invalid destination receipt"));
    }
    println!("{}", serde_json::to_string(&receipt)?);
    Ok(())
}
/// Where a proposal comes from: the wire must speak the current protocol; a record already in the
/// handoff journal was written under its own version and must still read after a bump (#62).
#[derive(Clone, Copy)]
enum Gate {
    Wire,
    Stored,
}
impl Proposal {
    pub(super) fn validate(&self) -> io::Result<()> {
        self.check(PROTOCOL, Gate::Wire)
    }
    /// For a transfer read back from the handoff journal by a build whose protocol is `current`
    /// (PROTOCOL in production): any version that build knows (1..=current), with every
    /// field still checked. A record from a newer build is refused with a message that says so.
    pub(super) fn validate_stored_at(&self, current: u8) -> io::Result<()> {
        self.check(current, Gate::Stored)
    }
    fn check(&self, current: u8, gate: Gate) -> io::Result<()> {
        if matches!(gate, Gate::Stored) && self.version > current {
            return Err(io::Error::other(format!(
                "a handoff record was written by a newer KOVAN (transfer protocol {}, this build {}); \
                 run that version or newer",
                self.version, current
            )));
        }
        session_name(&self.origin)?;
        session_name(&self.destination)?;
        session_name(&self.request)?;
        Pin::parse(&self.from)?;
        Pin::parse(&self.to)?;
        let known = match gate {
            Gate::Wire => self.version == current,
            Gate::Stored => (1..=current).contains(&self.version),
        };
        if !known
            || self.origin == self.destination
            || !journal::stage(&self.stage)
            || !journal::printable(&self.note, 1000)
            || !journal::printable(&self.title, 120)
            || self.title.ends_with(';')
        {
            return Err(io::Error::other(
                "check task title, stage, destination and note",
            ));
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Receipt {
    pub request: String,
    pub id: String,
    pub to: String,
    pub state: String,
}
/// A refusal with a stable reason code (#59): "conflict", "busy", "unavailable" or, for a flow, "repeated". The code
/// lives in the error itself, so an operating system error is never mistaken for one.
#[derive(Debug)]
struct Refusal(&'static str, String);
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}
impl std::error::Error for Refusal {}
/// Tag `e` with a reason code. Its kind and message stay as they were.
pub(super) fn refuse(code: &'static str, e: io::Error) -> io::Error {
    io::Error::new(e.kind(), Refusal(code, e.to_string()))
}
/// The code of a tagged refusal. `None` is an unknown reason; it is never guessed.
fn reason(e: &io::Error) -> Option<&'static str> {
    e.get_ref()
        .and_then(|inner| inner.downcast_ref::<Refusal>())
        .map(|r| r.0)
}
/// The reason in a destination's refusal line. An older destination sends no code and a
/// newer one may send another: both read as "refused", reason unknown.
fn refusal(output: &[u8]) -> Option<&'static str> {
    let code = output.strip_prefix(b"refused")?.strip_suffix(b"\n")?;
    match code {
        b" conflict" => Some("conflict"),
        b" busy" => Some("busy"),
        b" unavailable" => Some("unavailable"),
        _ if code.is_empty() || code[0] == b' ' => Some("refused"),
        _ => None,
    }
}
fn receive(mux: &Mux, pin: &Pin) -> io::Result<()> {
    let mut body = vec![];
    io::stdin().take(32769).read_to_end(&mut body)?;
    if body.len() > 32768 {
        return Err(io::Error::other("proposal too large"));
    }
    let p: Proposal = serde_json::from_slice(&body)?;
    p.validate()?;
    if pin.encode() != p.to {
        return Err(io::Error::other("unexpected target"));
    }
    let from = Pin::parse(&p.from)?;
    let mut session = mux.clone();
    session.anchor = Some(format!("${}:", pin.session));
    let receipt = match journal::propose(&session, p, &from.id(), &pin.id(), || {
        check_target(&session, pin).map_err(|_| {
            let e = io::Error::new(io::ErrorKind::InvalidInput, "target unavailable");
            refuse("unavailable", e)
        })
    }) {
        Ok(row) => row,
        Err(e) if e.kind() == io::ErrorKind::InvalidInput || reason(&e) == Some("busy") => {
            match reason(&e) {
                Some(code) => println!("refused {code}"),
                None => println!("refused"),
            }
            return Ok(());
        }
        Err(e) => return Err(e),
    };
    println!("{}", serde_json::to_string(&receipt)?);
    Ok(())
}

/// Reason class of a failed endpoint call, carried as the error kind so a
/// caller can name it (#148). SSH reports its own failures as 255, after
/// ConnectTimeout=4 when the host never answered, and the remote shell reports
/// a missing or non-executable program as 127 or 126.
fn fault(ssh: bool, code: Option<i32>, elapsed: Duration) -> io::ErrorKind {
    match code {
        Some(255) if ssh && elapsed >= Duration::from_secs(4) => io::ErrorKind::TimedOut,
        Some(255) if ssh => io::ErrorKind::ConnectionRefused,
        Some(126 | 127) if ssh => io::ErrorKind::NotFound,
        _ => io::ErrorKind::Other,
    }
}

#[derive(Debug)]
struct DialFailure(&'static str);

impl std::fmt::Display for DialFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for DialFailure {}

fn jump_forwarding_failed(message: &str) -> bool {
    // One authenticated hop can precede a failed stdio channel. A second
    // login, target refusal or unrelated diagnostic makes the result ambiguous.
    let mut lines = message.lines().peekable();
    lines.next_if(|line| line.starts_with("Authenticated to "));
    let Some(reason) = lines
        .next()
        .and_then(|line| line.strip_prefix("channel 0: open failed: "))
    else {
        return false;
    };
    if !(reason.starts_with("connect failed: ")
        || reason == "administratively prohibited"
        || reason.starts_with("administratively prohibited: "))
        || lines.next() != Some("stdio forwarding failed")
    {
        return false;
    }
    // The outer SSH client can also report its interrupted key exchange.
    lines.next_if_eq(&"kex_exchange_identification: Connection closed by remote host");
    lines.next_if_eq(&"Connection closed by UNKNOWN port 65535");
    lines.next().is_none()
}

fn banner_exchange_timed_out(message: &str) -> bool {
    let mut lines = message.lines().peekable();
    // A jump login can precede the target banner, but never a second login.
    lines.next_if(|line| {
        line.strip_prefix("Authenticated to ")
            .is_some_and(|hop| !hop.trim().is_empty() && !hop.contains('\r'))
    });
    if lines.next() != Some("Connection timed out during banner exchange") {
        return false;
    }
    let Some(detail) = lines.next() else {
        return true;
    };
    let Some((host, port)) = detail
        .strip_prefix("Connection to ")
        .and_then(|s| s.strip_suffix(" timed out"))
        .and_then(|s| s.rsplit_once(" port "))
    else {
        return false;
    };
    !host.trim().is_empty()
        && !host.contains('\r')
        && !port.is_empty()
        && port.bytes().all(|b| b.is_ascii_digit())
        && lines.next().is_none()
}

fn connection_failure(stderr: &[u8]) -> Option<&'static str> {
    // Ambiguous exits, authentication failures and disconnects after login
    // must stop. Never publish raw SSH diagnostics (hosts, paths, banners).
    if stderr.len() > 4096 {
        return None;
    }
    let message = std::str::from_utf8(stderr).ok()?;
    if banner_exchange_timed_out(message) {
        return Some("connection timed out");
    }
    let message = message.trim_end();
    if message.contains(['\r', '\n']) {
        return jump_forwarding_failed(message).then_some("jump forwarding failed");
    }
    if message.starts_with("ssh: Could not resolve hostname ") {
        return Some("name resolution failed");
    }
    let (_, reason) = message
        .strip_prefix("ssh: connect to host ")?
        .rsplit_once(": ")?;
    match reason {
        "Connection refused" => Some("connection refused"),
        "Connection timed out" | "Operation timed out" => Some("connection timed out"),
        "No route to host" | "Network is unreachable" | "Host is down" => Some("unreachable"),
        _ => None,
    }
}

/// Whether the desk can keep a connection to another computer here. See `keep`.
pub(crate) fn can_keep_connections() -> bool {
    keep::has_place()
}

const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(7);

/// Until ssh stands, a new terminal is one for lines: it makes a line end of Enter, takes Backspace for itself and shows what somebody types. ssh
/// sends on whatever lies there by then, and for an agent over there that line end is a new line and not "send". So the keys stay what they
/// are. ssh gives the terminal over there the same modes, where they would lie a moment as well. Ctrl+C still ends the wait.
fn keep_keys() {
    use rustix::termios::{self, InputModes, LocalModes, OptionalActions};
    let Ok(mut modes) = termios::tcgetattr(io::stdin()) else {
        return; // no terminal, so nobody types
    };
    modes.input_modes.remove(
        InputModes::ICRNL
            | InputModes::INLCR
            | InputModes::IGNCR
            | InputModes::IXON
            | InputModes::ISTRIP,
    );
    modes
        .local_modes
        .remove(LocalModes::ICANON | LocalModes::ECHO | LocalModes::IEXTEN);
    let _ = termios::tcsetattr(io::stdin(), OptionalActions::Now, &modes);
}

/// A call over a connection that stands needs no login. One that is not back by then goes alone.
const OVER_TIMEOUT: Duration = Duration::from_secs(2);

/// Commands as `tmux source-file -` takes them. What somebody types stands in no list of processes. It goes out once.
pub(super) fn tell(mux: &Mux, request: &str) -> io::Result<Vec<u8>> {
    const WORDS: [&str; 3] = ["-N", "source-file", "-"];
    let (text, limit) = (request.as_bytes(), Duration::from_secs(3));
    match super::wire::ask(&mux.socket, &WORDS, Some(text), limit)? {
        Some(reply) if reply.code == 0 => Ok(reply.out),
        Some(_) => Err(io::Error::other("tmux refused the request")),
        None => exchange_with_timeout(mux.client(&WORDS), Some(text.to_vec()), limit),
    }
}

fn exchange(command: Command, input: Option<Vec<u8>>) -> io::Result<Vec<u8>> {
    exchange_with_timeout(command, input, EXCHANGE_TIMEOUT)
}

// A descendant can keep a pipe open after the endpoint exits. Bound the
// actual I/O as well as the wait for the child, including detached workers.
fn pump<T: std::os::fd::AsFd>(
    mut pipe: T,
    deadline: Instant,
    mut step: impl FnMut(&mut T) -> io::Result<bool>,
) -> io::Result<()> {
    use rustix::fs::{fcntl_getfl, fcntl_setfl, OFlags};
    fcntl_setfl(&pipe, fcntl_getfl(&pipe)? | OFlags::NONBLOCK)?;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match step(&mut pipe) {
            Ok(true) => return Ok(()),
            Ok(false) => (),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => (),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(left.min(Duration::from_millis(2)));
            }
            Err(e) => return Err(e),
        }
    }
}

fn drain_pipe(
    pipe: impl Read + std::os::fd::AsFd,
    deadline: Instant,
    limit: usize,
    answered: Option<&AtomicBool>,
) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut buf = [0; 8192];
    pump(pipe, deadline, |pipe| {
        // Observe exit before reading. A WouldBlock from before the exit
        // could otherwise hide the child's last write. A descendant may
        // still hold the descriptor after the full answer was written.
        let done = answered.is_some_and(|flag| flag.load(Ordering::Acquire));
        let n = match pipe.read(&mut buf) {
            Err(e) if done && !bytes.is_empty() && e.kind() == io::ErrorKind::WouldBlock => {
                return Ok(true);
            }
            result => result?,
        };
        bytes.extend_from_slice(&buf[..n.min(limit - bytes.len())]);
        Ok(n == 0)
    })?;
    Ok(bytes)
}

fn exchange_with_timeout(
    mut command: Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
) -> io::Result<Vec<u8>> {
    let ssh = Path::new(command.get_program()).ends_with("ssh");
    let retryable = ssh && input.is_none();
    let started = std::time::Instant::now();
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(if retryable {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()?;
    let deadline = started + timeout;
    let diagnostics = child
        .stderr
        .take()
        .map(|pipe| thread::spawn(move || drain_pipe(pipe, deadline, 4097, None)));
    let stdout = child.stdout.take().unwrap();
    let answered = Arc::new(AtomicBool::new(false));
    let finished = Arc::clone(&answered);
    let drain =
        thread::spawn(move || drain_pipe(stdout, deadline, LIMIT as usize + 1, Some(&finished)));
    let writer = input.map(|bytes| {
        let pipe = child.stdin.take().unwrap();
        thread::spawn(move || {
            let mut rest = bytes.as_slice();
            pump(pipe, deadline, |pipe| {
                if !rest.is_empty() {
                    let n = pipe.write(rest)?;
                    if n == 0 {
                        return Err(io::ErrorKind::WriteZero.into());
                    }
                    rest = &rest[n..];
                }
                Ok(rest.is_empty())
            })
        })
    });
    let status = match child.wait_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(Some(s)) => s,
        other => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(other
                .err()
                .unwrap_or_else(|| io::ErrorKind::TimedOut.into()));
        }
    };
    answered.store(status.success(), Ordering::Release);
    let bytes = drain
        .join()
        .map_err(|_| io::Error::other("response reader stopped"))??;
    if !status.success() {
        if status.code() == Some(255) && bytes.is_empty() {
            if let Some(pipe) = diagnostics {
                let stderr = pipe
                    .join()
                    .map_err(|_| io::Error::other("SSH reader stopped"))??;
                if let Some(reason) = connection_failure(&stderr) {
                    let kind = if reason == "connection timed out" {
                        io::ErrorKind::TimedOut
                    } else {
                        io::ErrorKind::ConnectionRefused
                    };
                    return Err(io::Error::new(kind, DialFailure(reason)));
                }
            }
        }
        return Err(io::Error::new(
            fault(ssh, status.code(), started.elapsed()),
            format!("endpoint unavailable or request refused ({status})"),
        ));
    }
    if let Some(handle) = writer {
        handle
            .join()
            .map_err(|_| io::Error::other("request writer stopped"))??;
    }
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::FileTooLarge,
            "oversized machine response",
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grant_that_is_good_stays_so_while_tmux_says_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let own = env::temp_dir().join(format!("kovan-grant-{}", std::process::id()));
        fs::create_dir(&own).unwrap();
        fs::set_permissions(&own, fs::Permissions::from_mode(0o700)).unwrap();
        let (file, here, there) = (own.join("grant.toml"), own.join("here"), own.join("there"));
        let (here, there) = (here.to_str().unwrap(), there.to_str().unwrap());
        let lay = |socket: &str, keyboard: bool, sessions: &str| {
            let text =
                format!("socket = \"{socket}\"\nkeyboard = {keyboard}\nsessions = [{sessions}]\n");
            fs::write(&file, text).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        };
        let asks =
            |session: Option<&str>| Operator::right(&file, here, || session.map(str::to_owned));
        lay(here, true, "\"one\", \"two\"");
        assert_eq!(asks(Some("two")), Right::Good);
        assert_eq!(asks(Some("three")), Right::Gone);
        // It has said nothing against it, and it takes the looks back that found no file.
        assert_eq!(asks(None), Right::Good);
        let (long, open) = (format!("{there}{}", "x".repeat(300)), "/tmp/another");
        for (socket, keyboard, sessions) in [
            (there, true, "\"one\""),
            // The system has an error for the first one, and the folder of the second one is everybody's.
            (&long, true, "\"one\""),
            (open, true, "\"one\""),
            (here, false, "\"one\""),
            (here, true, ""),
        ] {
            lay(socket, keyboard, sessions);
            assert_eq!(
                asks(Some("one")),
                Right::Gone,
                "{socket} {keyboard} {sessions}"
            );
            assert_eq!(asks(None), Right::Gone, "{socket} {keyboard} {sessions}");
        }
        fs::write(&file, "socket = ").unwrap();
        assert_eq!(asks(Some("one")), Right::Unclear);
        fs::rename(&file, file.with_extension("aside")).unwrap();
        assert_eq!(asks(Some("one")), Right::Unclear);
    }
    #[test]
    fn the_pause_before_an_enter_begins_when_the_letters_have_left_tmux() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let left = |letters: &Letters, ms| letters.pause(false, at(ms)).as_millis();
        let sent = |letters: &mut Letters, late, ms: u64| {
            letters.sent(late, [Some(ms); 2], format!("at {ms}"), at(ms));
        };
        // Nothing had to wait, and the next look says so at once: the Enter goes as it comes.
        let mut calm = Letters::default();
        let hold = |letters: &Letters, ms| letters.hold(false, at(ms));
        assert!(!hold(&calm, 0));
        sent(&mut calm, false, 0);
        assert!(hold(&calm, 1), "nothing has shown yet that they have left");
        assert!(!calm.hold(true, at(1)), "an Enter that has lain long");
        calm.answered(at(40), at(41));
        assert!(!hold(&calm, 41));
        // They had to wait here: the pause counts from the yes, as nothing held them up behind it.
        let mut late = Letters::default();
        sent(&mut late, true, 0);
        late.answered(at(0), at(1));
        assert_eq!((left(&late, 1), left(&late, 200)), (199, 0));
        assert!(hold(&late, 199) && !hold(&late, 200));
        // tmux was halted behind its yes: for letters that had to wait and for those that had not, the pause counts from its next answer.
        for waited in [true, false] {
            let mut halted = Letters::default();
            sent(&mut halted, waited, 0);
            halted.answered(at(1), at(251));
            assert_eq!(left(&halted, 251), 200, "{waited}");
            // One that has lain here for long goes by our own clocks, as if nobody had asked.
            assert!(!halted.hold(true, at(251)));
            assert_eq!(halted.hold(true, at(150)), waited);
        }
        // Nobody asked for a long time, so nobody knows when they left.
        let mut unknown = Letters::default();
        sent(&mut unknown, false, 0);
        unknown.answered(at(150), at(151));
        assert_eq!(left(&unknown, 151), 200);
        // A letter in time behind those that had to wait takes nothing away of their pause, and one answer is enough.
        let mut more = Letters::default();
        sent(&mut more, true, 0);
        sent(&mut more, false, 10);
        more.answered(at(11), at(12));
        more.answered(at(100), at(180));
        assert_eq!(left(&more, 180), 20);
        // No hand types an Enter 12 ms behind a letter, and 60 ms are its own.
        for (ms, pause) in [(12, 188), (60, 0)] {
            let mut soon = Letters::default();
            sent(&mut soon, false, 0);
            soon.answered(at(1), at(2));
            assert_eq!(soon.soon(Some(ms), at(ms)), pause > 0);
            assert_eq!(left(&soon, ms), pause, "{ms}");
        }
        // It came 4 ms behind the letter, and a slow look of ours lies in between. Or it came by a hand, and the letter went out just now.
        for (came, yes, now) in [(4, 4, 45), (90, 100, 101)] {
            let mut soon = Letters::default();
            soon.sent(false, [Some(0); 2], String::new(), at(yes));
            assert!(soon.soon(Some(came), at(now)), "{came}");
        }
        assert!(
            !Letters::default().soon(Some(0), at(0)),
            "no letters, no pause"
        );
        // What a person saw is what stood in front of the first of the letters that came together.
        let mut line = Letters::default();
        sent(&mut line, false, 0);
        sent(&mut line, false, 5);
        sent(&mut line, false, 10);
        assert_eq!(line.front, "at 0");
        sent(&mut line, false, 80);
        assert_eq!(line.front, "at 80");
    }
    #[test]
    fn frame_receipt_is_specific_bounded_and_optional() {
        let mut out = vec![];
        let mut pace = FramePace::new(false);
        pace.mark(&mut out, 1).unwrap();
        assert!(out.is_empty() && pace.hold(Instant::now()).is_none());
        pace = FramePace::new(true);
        pace.mark(&mut out, 7).unwrap();
        let sent = pace.sent.unwrap().1;
        assert_eq!(out, b"\x1b]5682;frame;7\x1b\\");
        for wrong in [0, 6, 8] {
            assert!(!pace.receipt(wrong, sent));
            assert_eq!(pace.hold(sent + SMOOTH), Some(LONGEST - SMOOTH));
        }
        assert!(pace.receipt(7, sent));
        assert!(!pace.receipt(7, sent));
        assert_eq!(pace.hold(sent), Some(SMOOTH));
        assert_eq!(pace.hold(sent + SMOOTH), None);
        pace.mark(&mut out, 8).unwrap();
        let sent = pace.sent.unwrap().1;
        assert!(!pace.receipt(7, sent));
        assert_eq!(pace.hold(sent), Some(LONGEST));
        assert!(!pace.receipt(8, sent + LONGEST));
        assert_eq!(pace.hold(sent + LONGEST), None);
        assert!(!pace.enabled);
        out.clear();
        assert!(!pace.receipt(8, sent + LONGEST + SMOOTH));
        pace.mark(&mut out, 9).unwrap();
        assert_eq!(pace.hold(Instant::now()), None);
        pace.mark(&mut out, 10).unwrap();
        let sent = pace.sent.unwrap().1;
        assert!(!pace.receipt(9, sent));
        assert!(!pace.enabled);
        assert!(pace.receipt(10, sent));
        assert!(pace.enabled);
        assert_eq!(pace.hold(sent), Some(SMOOTH));
    }

    #[test]
    fn a_key_can_bring_one_picture_forward_but_never_pass_a_frame_receipt() {
        let mut out = vec![];
        for key_first in [false, true] {
            let mut pace = FramePace::new(true);
            pace.mark(&mut out, 1).unwrap();
            let now = pace.sent.unwrap().1 + SOON;
            if key_first {
                pace.echo = true;
                assert!(!pace.receipt(2, now));
                assert_eq!(pace.hold(now), Some(LONGEST - SOON));
            }
            assert!(pace.receipt(1, now));
            if !key_first {
                assert_eq!(pace.hold(now), Some(SMOOTH - SOON));
                pace.echo = true;
            }
            assert_eq!(pace.hold(now), None);
            // Only a changed picture spends the early turn.
            assert_eq!(pace.hold(now + SOON), None);
            pace.mark(&mut out, 2).unwrap();
            let sent = pace.sent.unwrap().1;
            assert!(!pace.receipt(1, sent));
            assert_eq!(pace.hold(sent), Some(LONGEST));
            assert!(pace.receipt(2, sent));
            assert_eq!(pace.hold(sent), Some(SMOOTH));
        }
    }

    #[test]
    fn a_pane_that_stays_smaller_is_said_once_and_its_end_as_well() {
        let begun = Instant::now();
        let ms = |n| begun + Duration::from_millis(n);
        let mut small = Small::default();
        // It fits: nothing is said, not even at the beginning.
        assert_eq!(small.word((80, 24), (80, 24), false, begun), None);
        assert_eq!(small.word((50, 30), (80, 24), false, ms(10)), None);
        assert_eq!(small.word((50, 30), (80, 24), false, ms(509)), None);
        assert_eq!(
            small.word((50, 30), (80, 24), false, ms(510)),
            Some((50, 30))
        );
        assert_eq!(small.word((50, 30), (80, 24), false, ms(900)), None);
        // Another size has its own half second.
        assert_eq!(small.word((40, 20), (80, 24), false, ms(1000)), None);
        assert_eq!(
            small.word((40, 20), (80, 24), false, ms(1500)),
            Some((40, 20))
        );
        assert_eq!(
            small.word((80, 24), (80, 24), false, ms(1501)),
            Some((0, 0))
        );
        assert_eq!(small.word((80, 24), (80, 24), false, ms(1502)), None);
        // Beside other panes a small one is what somebody has made.
        assert_eq!(small.word((40, 24), (80, 24), true, ms(1600)), None);
        assert_eq!(small.word((40, 24), (80, 24), true, ms(9000)), None);
    }

    #[test]
    fn a_half_picture_waits_and_not_for_ever() {
        let begun = Instant::now();
        let ms = |n| begun + Duration::from_millis(n);
        let mut middle = Middle::default();
        assert!(!middle.waits(false, false, begun));
        assert!(middle.waits(true, false, begun) && middle.waits(true, false, ms(399)));
        // Somebody who asks for the picture of now gets it, and that does not begin the time anew.
        assert!(!middle.waits(true, true, ms(399)) && !middle.waits(true, false, ms(400)));
        // The next one has its own time.
        assert!(!middle.waits(false, false, ms(410)) && middle.waits(true, false, ms(800)));
    }

    #[test]
    fn fit_waits_for_the_first_picture_after_the_key() {
        let first = Instant::now();
        let mut fit = Fit::new(first);
        assert!(!fit.due((80, 24), (80, 24), false, first, first));
        let key = first + Duration::from_secs(3);
        let mut typed = Some(key);
        let old = Fit::after_key(&mut typed, first);
        assert!(!fit.due((80, 24), (80, 24), old, key, first));
        let fresh = Fit::after_key(&mut typed, key);
        assert!(fit.due((80, 24), (200, 50), fresh, key, key));
        assert!(!Fit::after_key(&mut typed, key));
    }

    #[test]
    fn empty_operator_scope_is_not_a_disabled_keyboard() {
        for keyboard in [false, true] {
            let grant: Operator =
                toml::from_str("socket='/example'\nkeyboard=true\nsessions=[]").unwrap();
            assert_eq!(
                grant.checked(keyboard).err().unwrap().to_string(),
                "No operator sessions configured"
            );
        }
    }

    #[test]
    fn missing_metadata_is_an_incomplete_picture() {
        for cut in ["", "off", "off\n", "\n3 1 1~whole~\n row"] {
            assert!(!picture_complete(cut), "{cut:?}");
        }
    }

    #[test]
    fn answered_exchange_survives_inherited_stdout() {
        let mut child = Command::new("/bin/sh");
        child.args(["-c", "printf answer; sleep 1 & exit 0"]);
        let started = Instant::now();
        let reply = exchange_with_timeout(child, None, Duration::from_millis(250)).unwrap();
        assert_eq!(reply, b"answer");
        assert!(started.elapsed() < Duration::from_millis(900));
    }

    #[test]
    fn exchange_deadline_survives_inherited_stdout() {
        let mut child = Command::new("/bin/sh");
        child.args(["-c", "sleep 1 & exit 0"]);
        let start = Instant::now();
        let result = exchange_with_timeout(child, None, Duration::from_millis(150));
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_millis(900));
    }

    #[test]
    fn plain_join_binds_the_final_attach_to_the_process() {
        let mut p = Pin::parse("7.1.0.2.3.8").unwrap();
        let start = p.attach_args(None);
        p.pid += 1;
        assert_ne!(p.attach_args(None), start, "replacement in the same pane");
        assert_ne!(p.attach_args(Some("desk")), p.attach_args(Some("other")));
        let prior = p.attach_args(None);
        p.started += 1;
        assert_ne!(p.attach_args(None), prior, "different server incarnation");
    }

    #[test]
    fn a_pane_is_asked_to_fit_once_for_a_size_and_again_for_whoever_types() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let (small, large) = ((80, 24), (200, 50));
        let pane = (80usize, 24usize);
        let mut fit = Fit::new(start);
        // A window that is pulled: only the size at which it stops.
        for (ms, width) in [(0, 90), (50, 120), (100, 160), (150, 200)] {
            assert!(!fit.due((width, 50), pane, false, at(ms), at(ms)) && fit.waits());
        }
        assert!(!fit.due(large, pane, false, at(200), at(200)) && fit.waits());
        assert!(fit.due(large, pane, false, at(271), at(271)) && !fit.waits());
        // Somebody else has the pane: once, and then at most once in a second, for keys alone.
        assert!(!fit.due(large, pane, false, at(5000), at(5000)));
        assert!(fit.due(large, pane, true, at(5001), at(5001)));
        assert!(!fit.due(large, pane, true, at(5900), at(5900)));
        assert!(fit.due(large, pane, true, at(6002), at(6002)));
        // It fits, or our terminal is no place to work in. Then there is nothing to wait for, and the view may rest.
        assert!(!fit.due(large, (200, 50), true, at(9000), at(9000)));
        for size in [(0, 0), (39, 50), (200, 9)] {
            assert!(!fit.due(size, pane, true, at(9001), at(9001)) && !fit.waits());
            assert!(!fit.due(size, pane, true, at(19_000), at(19_000)));
        }
        assert!(!fit.due(small, pane, true, at(20_000), at(20_000)) && !fit.waits());
        // A neighbour comes and goes. Who had the size, or never got it, asks anew; who has lost it to another view leaves it there.
        let theirs = (90, 28);
        for (had, lost) in [(true, false), (false, false), (true, true)] {
            let mut fit = Fit::new(start);
            let (now, own) = (at(1000), (large.0.into(), large.1.into()));
            assert!(!fit.due(large, if had { own } else { theirs }, false, now, now));
            assert_eq!(had, !fit.waits());
            if lost || !had {
                assert_eq!(!had, fit.due(large, theirs, false, at(2000), at(2000)));
            }
            fit.beside(at(3000));
            assert_eq!(!lost, fit.waits());
            fit.beside(at(4000));
            assert!(!fit.due(large, theirs, false, at(4001), at(4001)));
            assert_eq!(!lost, fit.due(large, theirs, false, at(4200), at(4200)));
        }
        // A pane that has the size from the beginning, for example because an agent is opened again. When another view gives
        // it another size later, that one keeps it until somebody types here.
        let mut fit = Fit::new(start);
        assert!(!fit.due(small, pane, false, at(0), at(0)) && !fit.waits());
        assert!(!fit.due(small, (100, 30), false, at(5000), at(5000)) && !fit.waits());
        assert!(fit.due(small, (100, 30), true, at(5001), at(5001)));
        // Back to the first size as soon as the pane has got the other one. The picture is from before that.
        let mut fit = Fit::new(start);
        assert!(
            !fit.due(large, pane, false, at(0), at(0))
                && fit.due(large, pane, false, at(120), at(100))
        );
        assert!(!fit.due(small, pane, false, at(130), at(100)) && fit.waits());
        assert!(!fit.due(small, (200, 50), false, at(170), at(170)) && fit.waits());
        assert!(fit.due(small, (200, 50), false, at(250), at(210)));
        // Another size, and back to the one that the pane has.
        assert!(!fit.due(large, pane, false, at(9000), at(9000)) && fit.waits());
        assert!(!fit.due(small, pane, false, at(9050), at(9050)) && !fit.waits());
    }

    #[test]
    fn only_a_number_known_to_be_older_is_refused() {
        for old in ["3.5a", "3.5", "3.4", "3.2a", "2.9", "1.8"] {
            assert!(before_3_6(old), "{old}");
        }
        for tried in [
            "3.6",
            "3.6b",
            "3.10",
            "3.8a",
            "4.0",
            "next-3.7",
            "openbsd-7.8",
            "master",
            "",
        ] {
            assert!(!before_3_6(tried), "{tried}");
        }
    }
    #[test]
    fn ssh_routes_share_preference_and_rate_limit_failback() {
        let host: Machine = toml::from_str("name='desk'\nssh=['wired','wifi','tail']").unwrap();
        let worker = host.clone();
        let now = Instant::now();
        let routes = worker.ssh.as_ref().unwrap();
        let mut state = routes.state.lock().unwrap();
        assert_eq!(state.start(now), 0);
        state.connected(2, now);
        state.connected(2, now + Duration::from_secs(45));
        assert_eq!(state.start(now + Duration::from_secs(59)), 2);
        assert_eq!(state.start(now + Duration::from_secs(60)), 0);
        assert_eq!(state.start(now + Duration::from_secs(61)), 2);
        state.connected(1, now + Duration::from_secs(62));
        drop(state);
        assert_eq!(host.current_route(), Some("wifi"));
        let mut state = routes.state.lock().unwrap();
        assert_eq!(state.start(now + Duration::from_secs(119)), 1);
        assert_eq!(state.start(now + Duration::from_secs(120)), 0);
        state.connected(0, now + Duration::from_secs(120));
        drop(state);
        assert_eq!(host.current_route(), Some("wired"));
    }

    #[test]
    fn a_view_far_away_begins_with_the_client_that_keeps_the_keys() {
        let mut host: Machine =
            toml::from_str("name='desk'\nssh='studio'\ninput=true\nprogram='/opt/bin/kovan'")
                .unwrap();
        let pin = Pin::parse("2.3.4.5.6.7").unwrap();
        let words = |c: Command| -> Vec<String> {
            c.get_args()
                .map(|a| a.to_str().unwrap().to_owned())
                .collect()
        };
        // Also with one way to it and no connection that stands: ssh alone leaves the terminal as it is until it has the other computer.
        let view = words(host.command("machine-join", Some(&pin), true).unwrap());
        assert_eq!(&view[..2], ["internal-machines", "join-routes"]);
        assert_eq!(&view[3..], ["2.3.4.5.6.7", "0"]);
        // A reading has no terminal, and goes to ssh at once.
        assert_eq!(
            words(host.command("snapshot", None, false).unwrap())[0],
            "-T"
        );
        host.input = false;
        assert!(host.command("machine-join", Some(&pin), true).is_err());
    }

    #[test]
    fn ssh_routes_join_carries_the_pinned_target_and_selected_alias() {
        let mut host: Machine = toml::from_str(
            "name='desk'\nssh=['wired','wifi','tail']\noperator=true\nprogram='/opt/bin/kovan'",
        )
        .unwrap();
        let pin = Pin::parse("2.3.4.5.6.7").unwrap();
        assert!(host.command("machine-join", Some(&pin), true).is_err());
        host.input = true;
        host.ssh
            .as_ref()
            .unwrap()
            .state
            .lock()
            .unwrap()
            .connected(1, Instant::now());
        let join = host.command("machine-join", Some(&pin), true).unwrap();
        let args: Vec<_> = join.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(&args[..2], ["internal-machines", "join-routes"]);
        assert_eq!(&args[3..], ["2.3.4.5.6.7", "1"]);
        let copy: Machine = serde_json::from_str(args[2]).unwrap();
        validate(std::slice::from_ref(&copy)).unwrap();
        let selected = copy
            .command_at("machine-join", Some(&pin), true, 1)
            .unwrap();
        let words: Vec<_> = selected.get_args().map(|a| a.to_str().unwrap()).collect();
        assert!(words.contains(&"-tt"));
        assert!(words.ends_with(&[
            "--",
            "wifi",
            "/opt/bin/kovan",
            "-L",
            "kovan",
            "machine-join",
            "2.3.4.5.6.7",
            "--operator"
        ]));
    }

    #[test]
    fn ssh_routes_require_banner_evidence_for_a_proxy_timeout() {
        let banner = "Connection timed out during banner exchange";
        let end = "Connection to UNKNOWN port 65535 timed out";
        let jump = "Authenticated to jump ([127.0.0.1]:22) using publickey.";
        for text in [
            banner.to_owned(),
            format!("{banner}\n{end}\n"),
            format!("{jump}\r\n{banner}\r\n{end}\r\n"),
            format!("{jump}\n{banner}"),
            format!("{banner}\nConnection to example port 22 timed out"),
        ] {
            assert_eq!(
                connection_failure(text.as_bytes()),
                Some("connection timed out")
            );
        }
        for text in [
            end.to_owned(),
            "Connection closed by example".into(),
            format!("{jump}\nAuthenticated to target\n{banner}\n{end}"),
            format!("{banner}\nAuthenticated to target"),
            format!("{banner}\n{end}\nextra"),
            format!("{banner}\n\n"),
            format!("{banner}\nConnection to example port invalid timed out"),
            format!("{banner}\nConnection to example port  timed out"),
            format!("{banner}\nConnection to  port 22 timed out"),
        ] {
            assert_eq!(connection_failure(text.as_bytes()), None, "{text:?}");
        }
    }

    #[test]
    fn ssh_routes_distinguish_jump_login_from_target_login() {
        let jump = "Authenticated to jump ([127.0.0.1]:22) using publickey.\r\n";
        let failure = "channel 0: open failed: connect failed: Connection refused\r\nstdio forwarding failed\r\n";
        let closed = "kex_exchange_identification: Connection closed by remote host\r\nConnection closed by UNKNOWN port 65535\r\n";
        for text in [
            failure.to_owned(),
            format!("{jump}{failure}"),
            format!("{jump}{failure}{closed}"),
            "channel 0: open failed: administratively prohibited: open failed\nstdio forwarding failed".into(),
        ] {
            assert_eq!(connection_failure(text.as_bytes()), Some("jump forwarding failed"));
        }
        for text in [
            format!("{jump}Authenticated to target\n{failure}"),
            format!("{jump}target: Permission denied (publickey).\n{failure}"),
            format!("{jump}{failure}remote program exited"),
            format!("{jump}stdio forwarding failed"),
            "channel 0: open failed: connect failed: Connection refused".into(),
        ] {
            assert_eq!(connection_failure(text.as_bytes()), None);
        }
    }

    #[test]
    fn ssh_routes_only_retry_unambiguous_dial_errors() {
        assert_eq!(
            connection_failure(b"ssh: connect to host example port 22: Connection refused\r\n"),
            Some("connection refused")
        );
        for diagnostic in [
            "",
            "Permission denied",
            "Connection reset by peer",
            "Authenticated to example\nssh: connect to host example port 22: Connection refused",
            "ssh: connect to host example port 22: unexpected error",
        ] {
            assert_eq!(connection_failure(diagnostic.as_bytes()), None);
        }
    }

    #[test]
    fn ssh_routes_accept_legacy_and_ordered_endpoints() {
        for value in ["'wired'", "['wired', 'wifi', 'tail']"] {
            let machine: Machine = toml::from_str(&format!("name='desk'\nssh={value}")).unwrap();
            validate(&[machine]).unwrap();
        }
    }

    #[test]
    fn a_machine_behind_ssh_can_name_the_socket_of_its_server() {
        let machine = |socket: &str| -> Machine {
            toml::from_str(&format!("name='desk'\nssh='wired'\nsocket='{socket}'")).unwrap()
        };
        let there = machine("/private/tmp/tmux-501/default");
        let command = there.command_at("machine-list", None, false, 0).unwrap();
        let words: Vec<_> = command.get_args().map(|w| w.to_str().unwrap()).collect();
        assert!(
            words
                .windows(2)
                .any(|w| w == ["-S", "/private/tmp/tmux-501/default"]),
            "{words:?}"
        );
        assert!(!words.contains(&"-L"), "{words:?}");
        validate(&[there]).unwrap();
        // A shell over there reads the words, so nothing goes that it would read in another way.
        for wrong in [
            "", "s", "/a b", "/a;b", "/$HOME/s", "/a/../b", "/a/./b", "/~/s", "/a*",
        ] {
            assert!(validate(&[machine(wrong)]).is_err(), "{wrong:?}");
        }
        // The one of this computer goes to no shell and may have a blank in it, as before.
        let here: Machine = toml::from_str("name='desk'\nsocket='/a b/s'").unwrap();
        validate(&[here]).unwrap();
        let both = "name='desk'\nssh='wired'\nserver='x'\nsocket='/a/s'";
        assert!(validate(&[toml::from_str(both).unwrap()]).is_err());
    }

    #[test]
    fn ssh_routes_reject_empty_and_duplicate_endpoints() {
        for value in ["''", "[]", "['a', '']", "['a', 'a']"] {
            let machine: Machine = toml::from_str(&format!("name='desk'\nssh={value}")).unwrap();
            let error = validate(&[machine]).unwrap_err();
            assert!(error.to_string().contains("SSH route"), "{value}: {error}");
        }
    }

    #[test]
    fn ssh_routes_reject_overlapping_machine_aliases() {
        let config: Config = toml::from_str(
            "[[machine]]\nname='one'\nssh=['wired','wifi']\n[[machine]]\nname='two'\nssh='wifi'",
        )
        .unwrap();
        assert!(validate(&config.machine).is_err());
    }

    fn proposal(version: u8) -> Proposal {
        Proposal {
            version,
            request: "req-1".into(),
            origin: "east".into(),
            from: "2.3.4.5.6.7".into(),
            destination: "west".into(),
            to: "2.3.4.5.6.8".into(),
            title: "build the parser".into(),
            note: "handed over".into(),
            stage: "build".into(),
        }
    }
    #[test]
    fn a_stored_transfer_is_checked_against_its_own_version() {
        // #62: after a PROTOCOL bump a record written under an older version must still read,
        // or every journal command fails; the wire still takes the current version only.
        let next = PROTOCOL.checked_add(1).expect("room for a bump");
        let old = proposal(PROTOCOL);
        assert!(old.check(next, Gate::Stored).is_ok());
        assert!(old.check(next, Gate::Wire).is_err());
        assert!(old.check(PROTOCOL, Gate::Wire).is_ok());
        assert!(
            proposal(next).check(PROTOCOL, Gate::Wire).is_err(),
            "no newer version on the wire"
        );
        assert!(proposal(0).check(next, Gate::Stored).is_err());
        let newer = proposal(next)
            .check(PROTOCOL, Gate::Stored)
            .unwrap_err()
            .to_string();
        assert!(newer.contains("newer KOVAN"), "{newer}");
        let mut bad = proposal(PROTOCOL);
        bad.stage = "ship".into();
        assert!(
            bad.check(next, Gate::Stored).is_err(),
            "fields are still checked"
        );
        assert!(proposal(PROTOCOL).validate_stored_at(PROTOCOL).is_ok());
        assert!(proposal(PROTOCOL).validate().is_ok());
    }
    #[test]
    fn only_recognised_terminals_are_published_as_shell() {
        use super::super::Kind;
        assert_eq!(remote_state(Kind::Terminal, "unknown".into()), "shell");
        assert_eq!(remote_state(Kind::Unknown, "unknown".into()), "unknown");
        assert_eq!(remote_state(Kind::Agent, "unknown".into()), "unknown");
        assert_eq!(remote_state(Kind::Terminal, "down".into()), "down");
    }
    #[test]
    fn endpoints_and_pins_are_explicit() {
        let mut host = Machine {
            colony: None,
            name: "east".into(),
            ssh: Some("build-box".into()),
            program: None,
            socket: None,
            server: None,
            input: false,
            operator: false,
            start: false,
            keep: None,
        };
        assert!(validate(std::slice::from_ref(&host)).is_ok());
        assert!(validate(&[host.clone(), host.clone()]).is_err());
        for (input, operator, good) in [
            (true, false, true),
            (false, false, false),
            (true, true, false),
        ] {
            let mut starts = host.clone();
            (starts.start, starts.input, starts.operator) = (true, input, operator);
            let said = validate(&[starts]);
            assert_eq!(said.is_ok(), good, "{said:?}");
        }
        for raw in [
            "0.1.2.3.4.5",
            "12.2.1.1.1.3;",
            "1.1.1.1.1.-4",
            "01.1.1.2.3.4",
            "1.2.3",
        ] {
            assert!(Pin::parse(raw).is_err());
        }
        assert!(host
            .command(
                "machine-join",
                Some(&Pin::parse("2.3.4.5.6.7").unwrap()),
                true
            )
            .is_err());
        host.input = true;
        // What the client that keeps the keys starts in its turn.
        let cmd = host
            .command_at(
                "machine-join",
                Some(&Pin::parse("2.3.4.5.6.7").unwrap()),
                true,
                0,
            )
            .unwrap();
        let args = cmd
            .get_args()
            .map(|s| s.to_str().unwrap())
            .collect::<Vec<_>>();
        assert!(args.ends_with(&[
            "--",
            "build-box",
            "kovan",
            "-L",
            "kovan",
            "machine-join",
            "2.3.4.5.6.7",
            "--interactive"
        ]));
    }

    #[test]
    fn a_failed_exchange_keeps_its_reason_class() {
        // #148: every non-zero exit was the same opaque error.
        let quick = Duration::from_secs(1);
        let slow = Duration::from_secs(4);
        assert_eq!(
            fault(true, Some(255), quick),
            io::ErrorKind::ConnectionRefused
        );
        assert_eq!(fault(true, Some(255), slow), io::ErrorKind::TimedOut);
        assert_eq!(fault(true, Some(127), quick), io::ErrorKind::NotFound);
        assert_eq!(fault(true, Some(1), quick), io::ErrorKind::Other);
        assert_eq!(fault(true, None, slow), io::ErrorKind::Other);
        assert_eq!(fault(false, Some(255), slow), io::ErrorKind::Other);
    }
    #[test]
    fn a_label_only_grant_names_rows_and_never_grants_input() {
        // #147: `keyboard = false` may label inventory; joining stays refused.
        let socket = "/tmp/kovan-desk/default";
        let text = format!(
            "socket = \"{socket}\"\nkeyboard = false\nsessions = [\"kovan\"]\n\
             [[group]]\nsession = \"kovan\"\nname = \"Design\"\n"
        );
        let grant = || toml::from_str::<Operator>(&text).unwrap();
        // `operator-inventory` path.
        let labels = grant().checked(false).unwrap();
        assert!(labels.lists(socket, "kovan"));
        assert!(!labels.lists(socket, "other"));
        assert_eq!(labels.team("kovan", "any"), Some(clean("Design")));
        // `machine-join --operator` path: `load()` then `permits()`.
        assert!(grant().checked(true).is_err());
        assert!(!labels.permits(socket, "kovan"));
        // A monitor-only route may ask for the labelled inventory, never for a join.
        let host = Machine {
            name: "east".into(),
            ssh: Some("build-box".into()),
            program: None,
            socket: None,
            server: None,
            input: false,
            operator: true,
            start: false,
            colony: None,
            keep: None,
        };
        assert!(validate(std::slice::from_ref(&host)).is_ok());
        let pin = Pin::parse("2.3.4.5.6.7").unwrap();
        assert!(host.command("machine-join", Some(&pin), true).is_err());
    }
    #[test]
    fn a_refusal_keeps_its_reason_code() {
        // #59: every transfer refusal was the bare line "refused".
        let plain = io::Error::new(io::ErrorKind::InvalidInput, "destination already assigned");
        assert_eq!(reason(&plain), None);
        let busy = refuse("busy", plain);
        assert_eq!(reason(&busy), Some("busy"));
        assert_eq!(busy.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(busy.to_string(), "destination already assigned");
        // An operating system error of a similar kind carries no code.
        let os = io::Error::from(io::ErrorKind::AlreadyExists);
        assert_eq!(reason(&os), None);
        assert_eq!(refusal(b"refused conflict\n"), Some("conflict"));
        assert_eq!(refusal(b"refused busy\n"), Some("busy"));
        assert_eq!(refusal(b"refused unavailable\n"), Some("unavailable"));
        // An older destination sends no code, a newer one may send another: unknown.
        assert_eq!(refusal(b"refused\n"), Some("refused"));
        assert_eq!(refusal(b"refused later\n"), Some("refused"));
        assert_eq!(refusal(b"refusedX\n"), None);
        assert_eq!(refusal(b"{\"request\":\"r\"}\n"), None);
    }
    #[test]
    fn operator_rows_follow_the_grant_group_order() {
        // #145: tmux reports sessions by name; the grant lists beta before alpha.
        let grant: Operator = toml::from_str(concat!(
            "socket = \"/tmp/kovan-test.sock\"\n",
            "keyboard = true\n",
            "sessions = [\"alpha\", \"beta\", \"gamma\"]\n",
            "[[group]]\nsession = \"beta\"\nname = \"Beta\"\n",
            "[[group]]\nsession = \"alpha\"\nname = \"Alpha\"\n",
        ))
        .unwrap();
        let row = |session: &str, pane: u32| Row {
            work_mode: None,
            team: None,
            jobs: None,
            session: session.into(),
            name: String::new(),
            state: "idle".into(),
            permission: false,
            turn_failed: false,
            draft: false,
            task: String::new(),
            pin: Pin {
                server: 2,
                started: 3,
                session: 4,
                window: 5,
                pane,
                pid: 7,
            },
            active: false,
            target: String::new(),
            available: true,
            source: String::new(),
            safe_idle: false,
            window: "main".into(),
            viewport: None,
        };
        let mut rows = vec![
            row("alpha", 1),
            row("beta", 2),
            row("beta", 3),
            row("gamma", 4),
        ];
        grant.arrange(&mut rows);
        let seen: Vec<_> = rows
            .iter()
            .map(|r| (r.session.as_str(), r.pin.pane))
            .collect();
        assert_eq!(seen, [("beta", 2), ("beta", 3), ("alpha", 1), ("gamma", 4)]);
    }
}
