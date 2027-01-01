//! A private tmux layout keeps the rail stationary. Only the whole-window
//! view attaches a source client. A single pane uses machine-join's pin.
use super::{pretty, read, valid_id, Groups, Mux};
use crate::i18n::{Lang, Msg};
use crate::mux::{
    attached::{self, Right},
    find::clock_exact,
    hook,
    machines::{check_attachment, check_target, OwnWindow, Pin},
    tmux_quote, whole, DirLock,
};
use crate::rail::{self, Item};
use std::{
    env,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

/// A launcher recognises an open desk by this window-title prefix. Keep it
/// stable: the pane shown on the right is only ever appended after it.
const TITLE: &str = "KOVAN • Desk";

/// Why the desk does not open, in the language of the person: Home shows it.
fn closed(why: Msg) -> io::Error {
    io::Error::other(why.text(Lang::from_env()))
}
const TITLE_PART: usize = 40;

/// A launcher that names its windows differently passes its own stable prefix.
fn title_prefix() -> String {
    let named = env::var("KOVAN_DESK_TITLE").unwrap_or_default();
    Some(title_part(&named))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| TITLE.into())
}

/// Printable text only, single spaced and bounded. A title is never allowed
/// to carry a pane's escape codes, direction overrides or a tmux separator.
fn title_part(text: &str) -> String {
    let printable: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !super::super::invisible_format(*c))
        .collect();
    let words = printable.split(' ').filter(|word| !word.is_empty());
    let mut part = words.collect::<Vec<_>>().join(" ");
    if part.chars().count() > TITLE_PART {
        part = part.chars().take(TITLE_PART - 1).collect();
        part = format!("{}…", part.trim_end());
    }
    // tmux reads a trailing semicolon in an argument as a command separator.
    part.trim_end_matches([';', ' ']).to_owned()
}

/// How long a title the server refused waits before it is tried again.
const TITLE_RETRY: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether the desk should write `current` now: it differs from what is
/// shown, and it is not a title refused less than `TITLE_RETRY` ago (#139 review D4).
fn title_due(
    current: &str,
    shown: &str,
    refused: Option<&(String, std::time::Instant)>,
    now: std::time::Instant,
) -> bool {
    current != shown
        && !refused.is_some_and(|(title, at)| {
            title == current && now.saturating_duration_since(*at) < TITLE_RETRY
        })
}

/// The window title for the pane this desk shows: the row that carries the
/// active marker, which the rail derives from the validated source client.
fn title(prefix: &str, items: &[Item]) -> String {
    let Some(shown) = items
        .iter()
        .find(|item| item.active && !item.key.is_empty())
    else {
        return prefix.into();
    };
    let parts = [title_part(&shown.group), title_part(&shown.label)];
    let pane = parts
        .iter()
        .filter(|part| !part.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" / ");
    if pane.is_empty() {
        prefix.into()
    } else {
        format!("{prefix} — {pane}")
    }
}

fn path(mux: &Mux, sid: &str, id: &str) -> io::Result<String> {
    let raw = mux.session_rows()?;
    let p = super::super::parse_inventory(&raw)?
        .into_iter()
        .find(|p| p.session == sid && p.id == id)
        .ok_or_else(|| closed(Msg::DeskMoved))?;
    if p.dead {
        return Err(closed(Msg::DeskExited));
    }
    if p.in_mode {
        return Err(closed(Msg::DeskCopyMode));
    }
    Ok(format!("{}:{}.{}", p.session, p.window, p.id))
}

pub(in crate::mux) fn managed(source: &str) -> bool {
    super::activity::Feed::load().managed(source)
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::mux) enum Mode {
    Monitor,
    Personal,
    Operator,
}

const NOT_ENABLED: &str = "Operator keyboard access is not enabled for this socket";

// Keyboard access is a local installation choice. A group list or an
// activity report can never authorize a terminal attachment.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    socket: String,
    keyboard: bool,
}

/// None: a file that is not a private one of this user, so it allows nothing.
fn grant(file: &std::path::Path) -> io::Result<Option<Grant>> {
    use std::os::unix::fs::MetadataExt;
    let meta =
        std::fs::symlink_metadata(file).map_err(|e| crate::mux::machines::name_grant(e, file))?;
    if !meta.is_file()
        || meta.uid() != rustix::process::geteuid().as_raw()
        || meta.mode() & 0o077 != 0
        || meta.len() > 4096
    {
        return Ok(None);
    }
    toml::from_str(&std::fs::read_to_string(file)?)
        .map(Some)
        .map_err(|_| io::Error::other("Invalid operator configuration"))
}

/// For whoever has to say what this file allows: its server, and whether somebody may type.
pub(in crate::mux) fn told(file: &std::path::Path) -> io::Result<Option<(String, bool)>> {
    Ok(grant(file)?.map(|grant| (grant.socket, grant.keyboard)))
}

fn operator_allowed(source: &str, mux: &Mux) -> io::Result<bool> {
    if !matches!(mux.socket.as_slice(), [flag,path] if flag=="-S" && path==source)
        || !managed(source)
    {
        return Ok(false);
    }
    let Some(file) = grant_file()? else {
        return Ok(false);
    };
    let grant = grant(&file)?;
    Ok(grant.is_some_and(|grant| grant.keyboard && grant.socket == source))
}

fn grant_file() -> io::Result<Option<PathBuf>> {
    let exe = crate::companion::program()?;
    let prefix = exe
        .parent()
        .filter(|d| d.ends_with("bin"))
        .and_then(Path::parent);
    Ok(prefix.map(|prefix| prefix.join("lib/kovan/operator.toml")))
}

/// Whether the owner still lets somebody type at this server. That nothing limits it any more is no reason to end, so it is not asked here.
fn right(file: &Path, source: &str) -> Right {
    match grant(file) {
        Ok(Some(grant)) if grant.keyboard && grant.socket == source => Right::Good,
        Ok(Some(_)) => Right::Gone,
        Ok(None) => Right::Unclear,
        Err(why) => attached::unread(&why, file),
    }
}

/// The terminal of an operator's desk: tmux's own client, for as long as the grant stands.
pub(in crate::mux) fn terminal(mux: &Mux, dest: &str) -> io::Result<()> {
    let [flag, source] = mux.socket.as_slice() else {
        return Err(io::Error::other("Missing desk socket"));
    };
    let file = grant_file()?.filter(|_| flag == "-S");
    let Some(file) = file.filter(|_| operator_allowed(source, mux).is_ok_and(|yes| yes)) else {
        return Err(io::Error::other(NOT_ENABLED));
    };
    if attached::is_watched() {
        let mut client = Command::new(crate::core_path());
        client.args(["-N", "-S", source, "attach-session", "-E", "-f"]);
        client.args(["ignore-size", "-t", dest]);
        return Err(attached::become_client(client));
    }
    let source = source.clone();
    attached::watch(move |_| right(&file, &source))
}

/// The one question of `desk --clients`: a row for each terminal, which says nothing of anybody, and an end behind them. Without that end nobody
/// could tell "none" from an answer that was cut.
pub(in crate::mux) const ATTACHED: [&str; 8] = [
    "-N",
    "list-clients",
    "-F",
    "x",
    ";",
    "display-message",
    "-p",
    "end",
];

/// How many terminals `ATTACHED` has told of. None: the answer is not whole.
fn attached_in(answer: &str) -> Option<usize> {
    let rows: Vec<_> = answer.lines().collect();
    let (end, rows) = rows.split_last()?;
    (*end == "end" && rows.iter().all(|row| *row == "x")).then_some(rows.len())
}

/// How many terminals are attached to this server now, for whoever has taken a right away or wants to. It asks once, and changes nothing.
pub(in crate::mux) fn clients(mux: &Mux) -> io::Result<()> {
    // Of a server that nobody has named a "none" would be the worst answer of all.
    let ([_, server], None) = (mux.socket.as_slice(), &mux.anchor) else {
        return Err(closed(Msg::ClientsWhich));
    };
    let lang = Lang::from_env();
    let answer = mux.query(&ATTACHED);
    let answer = answer.and_then(|all| attached_in(&all).ok_or_else(whole::unanswered));
    println!("{} · {}", crate::mux::clean(server), clock_exact());
    let nobody = |why: &io::Error| why.kind() == io::ErrorKind::NotConnected;
    let said = match &answer {
        Ok(0) => Msg::ClientsNone,
        Ok(1) => Msg::ClientsOne,
        Ok(_) => Msg::ClientsMany,
        Err(why) if nobody(why) => Msg::ClientsNobody,
        Err(_) => Msg::ClientsUnsure,
    };
    let count = answer.as_ref().map_or(String::new(), usize::to_string);
    println!("{}", said.text(lang).replace("{}", &count));
    match answer {
        Ok(_) => Ok(()),
        // There is no more to say of it.
        Err(why) if nobody(&why) => std::process::exit(1),
        // Whoever reads that it is not known has to see whether it helps to ask again: the reason goes to stderr.
        Err(why) => Err(why),
    }
}

fn desk_lock(mux: &Mux, target: &str) -> io::Result<DirLock> {
    let server = mux.query(&["-N", "display-message", "-p", "-t", target, "#{pid}"])?;
    lock_server(&server)
}

/// The same lock for a view that has no client or target (desk --monitor): the server pid is
/// read from list-sessions, which works without a client.
fn server_lock(mux: &Mux) -> io::Result<DirLock> {
    let rows = mux.query(&["-N", "list-sessions", "-F", "#{pid}"])?;
    lock_server(rows.lines().next().unwrap_or_default())
}

fn lock_server(server: &str) -> io::Result<DirLock> {
    let pid = server
        .trim()
        .parse::<u32>()
        .map_err(|_| io::Error::other("Missing server identity"))?;
    let root = env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .ok_or_else(|| io::Error::other("Missing runtime directory"))?;
    lock_desk_dir(&root, pid)
}

/// One desk or monitor per tmux server: a flock on <root>/kovan/desk-<pid>.
fn lock_desk_dir(root: &std::path::Path, pid: u32) -> io::Result<DirLock> {
    let dir = root.join("kovan").join(format!("desk-{pid}"));
    std::fs::create_dir_all(&dir)?;
    if !std::fs::symlink_metadata(&dir)?.is_dir() {
        return Err(io::Error::other("Invalid desk directory"));
    }
    let lock = std::fs::File::open(dir)?;
    lock.try_lock().map_err(|_| closed(Msg::DeskOpen))?;
    Ok(DirLock(lock))
}

pub(in crate::mux) fn open(mux: Mux, groups: Option<&str>, mode: Mode) -> io::Result<()> {
    if !io::stdout().is_terminal() || !io::stdin().is_terminal() || env::var_os("TMUX").is_some() {
        return Err(io::Error::other(
            "Run desk from a regular terminal outside tmux",
        ));
    }
    let target = if mux.socket.is_empty() {
        Mux {
            socket: vec!["-L".into(), "default".into()],
            anchor: mux.anchor,
        }
    } else {
        mux
    };
    let raw = target.session_rows()?;
    let entries = super::super::parse_inventory(&raw)?;
    let selected = entries
        .iter()
        .find(|p| p.active && !p.dead)
        .or_else(|| entries.iter().find(|p| !p.dead))
        .ok_or_else(|| closed(Msg::DeskNoPane))?;
    // Without a name tmux means the session that was used last. That can be another one by the next question.
    let chosen = Mux {
        anchor: Some(format!("{}:", selected.session)),
        ..target.clone()
    };
    launch(&chosen, selected.session, selected.id, groups, mode)
}

fn join_command<'a>(bin: &'a str, source: &'a str, pin: &'a str, single: bool) -> Vec<&'a str> {
    let mut args = vec![bin, "-S", source, "machine-join", pin, "--interactive"];
    if single {
        // The private PTY has no shell behind this program. Never fit the
        // source to our terminal, even when the selected pane stands alone.
        args.extend(["--own-window", "--follow-pane", "--beside", "--last"]);
    }
    args
}

pub(super) fn launch(
    mux: &Mux,
    sid: &str,
    id: &str,
    groups: Option<&str>,
    mode: Mode,
) -> io::Result<()> {
    let dest = path(mux, sid, id)?;
    let file = groups.unwrap_or("-");
    if file != "-" {
        Groups::load(file)?;
    }
    let source = mux.query(&["display-message", "-p", "-t", &dest, "#{socket_path}"])?;
    if !source.starts_with('/') || source.contains(';') || source.chars().any(char::is_control) {
        return Err(io::Error::other("Invalid source socket"));
    }
    // Refuse before claiming a desk or taking over the caller's terminal.
    // The viewer checks again, since the source may change during startup.
    let view = if mode == Mode::Personal {
        if managed(&source) {
            return Err(io::Error::other(
                "Managed desks are read-only. Use the authorized input client.",
            ));
        }
        let pin = Pin::for_desk(mux, &dest)?;
        OwnWindow::with(mux, &pin, (true, false), Arc::default(), |view| {
            view.check()
        })?;
        pin.encode()
    } else {
        "-".into()
    };
    let _lock = desk_lock(mux, &dest)?;
    if mode == Mode::Operator && !operator_allowed(&source, mux)? {
        return Err(io::Error::other(NOT_ENABLED));
    }
    // Even an ignore-size read-only client can become the implicit client
    // for another process's tmux commands. Observers never attach.
    if mode == Mode::Monitor {
        let config = if file == "-" {
            Groups::default()
        } else {
            Groups::load(file)?
        };
        let standalone = Mux {
            socket: vec!["-S".into(), source],
            anchor: None,
        };
        let (sid, id) = (sid.to_owned(), id.to_owned());
        let asked = standalone.clone();
        return rail::monitor(
            move || snapshot(&standalone, &config, &sid, &id),
            Box::new(move |key| question(&asked, key)),
        );
    }
    let exe = crate::companion::program()?;
    let bin = exe
        .to_str()
        .ok_or_else(|| io::Error::other("Invalid path"))?;
    let outer = format!(
        "kovan-desk-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let (w, _) = crossterm::terminal::size()?;
    if w < 60 {
        return Err(closed(Msg::DeskNarrow));
    }
    crate::mux::dead_desks::sweep();
    let width = usize::from(w / 3).clamp(21, 38).to_string();
    let prefix = title_prefix();
    // All options below belong to the disposable server.
    let mut display = Command::new(crate::core_path());
    display.env_remove("KOVAN_OBSERVER");
    display.env_remove("TMUX").env_remove("TMUX_PANE").args([
        "-L",
        &outer,
        "-f",
        "/dev/null",
        "new-session",
        "-s",
        "desk",
        "-n",
        "KOVAN",
        "/usr/bin/env",
        "-u",
        "TMUX",
        "-u",
        "TMUX_PANE",
        &beside(),
    ]);
    if mode == Mode::Personal {
        display.args(join_command(bin, &source, &view, true));
    } else {
        // Operator grants cover a local socket, not a machine-join session.
        display.args([bin, "-S", &source, "internal-terminal", &dest]);
    }
    // A timed-out view must not take the rail with it, and a terminal whose right was taken away says why. Enter opens a
    // fresh view after recovery, but not at an operator's desk. There is no shell to take stray keys.
    display.args([";", "set-option", "-p", "remain-on-exit", "failed"]);
    display.args([
        ";",
        "set-option",
        "-s",
        "exit-unattached",
        "on",
        ";",
        "set-option",
        "status",
        "off",
        ";",
        "set-option",
        "prefix",
        "None",
        ";",
        "set-option",
        "prefix2",
        "None",
        ";",
        "set-option",
        "@kovan-title",
        &prefix,
        ";",
        // Never the pane's own title: only the sanitised text the rail writes.
        "set-option",
        "set-titles-string",
        "#{@kovan-title}",
        ";",
        "set-option",
        "set-titles",
        "on",
        ";",
        "set-option",
        "mouse",
        "on",
        ";",
        "set-option",
        "-w",
        "pane-border-style",
        "fg=colour238,bg=colour234",
        ";",
        "set-option",
        "-w",
        "pane-active-border-style",
        "fg=colour239,bg=colour234",
        ";",
        "split-window",
        "-bhd",
        "-l",
        &width,
        bin,
        "internal-rail",
        &source,
        file,
        &view,
        ";",
        // By number: the rail is 0 and the terminal 1. -L and -R wrap around at the edge, so a second F9 led to the
        // agent, and in a zoomed window {left} is the zoomed pane itself.
        "bind-key",
        "-n",
        "F9",
        "select-pane",
        "-t",
        ":.0",
        ";",
        "bind-key",
        "-n",
        "F10",
        "select-pane",
        "-t",
        ":.1",
    ]);
    if mode == Mode::Operator {
        // Never put initial keystrokes into another person's existing draft.
        display.args([";", "select-pane", "-L"]);
    }
    // Save the terminal's own title and put it back when the desk closes, so a
    // finished desk is not mistaken for an open one. Unsupported terminals ignore both.
    let restore = |code: &[u8]| {
        let mut tty = io::stdout();
        let _ = tty.write_all(code).and_then(|()| tty.flush());
    };
    restore(b"\x1b[22;2t");
    let result = display.status();
    restore(b"\x1b[23;2t");
    let result = result?;
    if !result.success() {
        return Err(closed(Msg::DeskClosed));
    }
    Ok(())
}

/// For the program on the right side: this desk knows that a KOVAN may stand between its pane and tmux's client, and that no shell is behind it.
fn beside() -> String {
    format!("{}=1", attached::DESK)
}

/// Whether this client of the source is the program of our pane, or the child of it: a KOVAN that watches over the right has the client for a
/// child. One whose parent nobody can name is not ours.
fn ours(client: &str, pane: &str) -> bool {
    client == pane
        || client
            .parse()
            .ok()
            .and_then(hook::parent)
            .is_some_and(|parent| parent.to_string() == pane)
}

// tmux clears the PID on exit. Use the same explicit marker at startup
// and during refresh so an early refusal still leaves F9 and q usable.
const TERMINAL: &str = "#{pane_id} #{pane_tty} #{?pane_dead,dead,#{pane_pid}}";

#[derive(Clone)]
struct Connection {
    inside: Mux,
    outside: Mux,
    right: String,
    personal: bool,
    view: Arc<Mutex<View>>,
}
#[derive(Clone)]
struct View {
    tty: String,
    pid: String,
    pin: Option<Pin>,
}
impl Connection {
    /// Whether the terminal beside the rail is the one that this desk opened, and whether it still runs. It asks the desk's own server alone.
    fn terminal(&self) -> io::Result<(View, bool)> {
        let view = self.view.lock().unwrap();
        let state = self.outside.query(&["list-panes", "-F", TERMINAL])?;
        let is = |state: &str| format!("{} {} {state}", self.right, view.tty);
        let (runs, over) = (is(&view.pid), is("dead"));
        let row = state.lines().find(|row| *row == runs || *row == over);
        let row = row.ok_or(io::ErrorKind::Interrupted)?;
        Ok((view.clone(), row == runs))
    }
    fn check(&self) -> io::Result<(String, String)> {
        let (view, runs) = self.terminal()?;
        if let Some(pin) = view.pin {
            return match check_target(&self.inside, &pin) {
                Ok(()) => Ok(pin.desk_row()),
                Err(e) if e.kind() == io::ErrorKind::TimedOut => Err(e),
                _ => Err(io::ErrorKind::Interrupted.into()),
            };
        }
        // The rail stays, or nobody could close the desk: the side that is over takes no key.
        if !runs {
            return Err(closed(Msg::DeskEnded));
        }
        let clients = self.inside.query(&[
            "-N",
            "list-clients",
            "-F",
            "#{client_tty} #{client_pid} #{session_id} #{pane_id}",
        ])?;
        let mut matches = clients.lines().filter_map(|l| {
            let fields: Vec<_> = l.split_whitespace().collect();
            match fields.as_slice() {
                [tty, pid, sid, pane]
                    if *tty == view.tty
                        && ours(pid, &view.pid)
                        && valid_id(sid, '$')
                        && valid_id(pane, '%') =>
                {
                    Some((sid.to_string(), pane.to_string()))
                }
                _ => None,
            }
        });
        let active = matches
            .next()
            .ok_or_else(|| io::Error::other("Waiting for terminal"))?;
        if matches.next().is_some() {
            return Err(io::Error::other("Ambiguous client"));
        }
        Ok(active)
    }
    fn activate(&self, key: &str, toggle: bool) -> io::Result<()> {
        let (sid, pane) = key
            .split_once('/')
            .ok_or_else(|| io::Error::other("Pane unavailable"))?;
        if !valid_id(sid, '$') || !valid_id(pane, '%') {
            return Err(io::Error::other("Invalid pane"));
        }
        let mut session = self.inside.clone();
        session.anchor = Some(format!("{sid}:"));
        let dest = path(&session, sid, pane)?;
        self.check()?;
        let (view, _) = self.terminal()?;
        let single = view.pin.is_some() != toggle;
        if self.personal && !single {
            check_attachment(&session, &dest)?;
        }
        if view.pin.is_none() && !toggle {
            self.inside
                .query(&["-N", "switch-client", "-E", "-c", &view.tty, "-t", &dest])?;
        } else {
            let pin = Pin::for_desk(&session, &dest)?;
            self.replace(pin, single)?;
        }
        self.outside.query(&["select-pane", "-t", &self.right])?;
        Ok(())
    }

    // Replace only the private view we started. The check and the respawn
    // share a tmux command queue. Keep refresh from observing half a switch.
    fn replace(&self, pin: Pin, single: bool) -> io::Result<()> {
        let mut view = self.view.lock().unwrap();
        let exe = crate::companion::program()?;
        let bin = exe
            .to_str()
            .ok_or_else(|| io::Error::other("Invalid path"))?;
        let encoded = pin.encode();
        let [flag, source] = self.inside.socket.as_slice() else {
            return Err(io::Error::other("Missing desk socket"));
        };
        if flag != "-S" {
            return Err(io::Error::other("Invalid desk socket"));
        }
        let cmd = join_command(bin, source, &encoded, single)
            .into_iter()
            .map(tmux_quote)
            .collect::<Vec<_>>()
            .join(" ");
        // tmux clears pane_pid on a timeout. The same dead PTY has no
        // recipient. Only an explicit choice may open it again.
        let owned = format!("#{{==:#{{pane_pid}},{}}}", view.pid);
        let owned = if view.pin.is_some() {
            format!("#{{||:#{{pane_dead}},{owned}}}")
        } else {
            owned
        };
        let condition = format!(
            "#{{&&:#{{==:#{{pane_id}}:#{{pane_tty}},{}:{}}},{owned}}}",
            self.right, view.tty
        );
        let change = format!(
            "respawn-pane -k -t {0} /usr/bin/env -u TMUX -u TMUX_PANE {1} {cmd} ; \
             set-option -pt {0} remain-on-exit failed ; \
             display-message -p -t {0} '#{{pane_pid}} #{{pane_tty}}'",
            self.right,
            beside()
        );
        let identity =
            self.outside
                .query(&["if-shell", "-F", "-t", &self.right, &condition, &change])?;
        let (pid, tty) = identity
            .split_once(' ')
            .filter(|(pid, tty)| pid.parse::<u32>().is_ok() && tty.starts_with("/dev/"))
            .ok_or_else(|| io::Error::other("Desk terminal changed"))?;
        *view = View {
            pid: pid.into(),
            tty: tty.into(),
            pin: single.then_some(pin),
        };
        Ok(())
    }
    /// #37: start `agent` in a new pane beside the selected one, in that pane's folder, then show
    /// it on the terminal side. Only `launch::pane` creates anything.
    fn start(&self, key: &str, agent: &str) -> io::Result<()> {
        let (sid, pane) = key
            .split_once('/')
            .ok_or_else(|| io::Error::other("Pane unavailable"))?;
        if !valid_id(sid, '$') || !valid_id(pane, '%') {
            return Err(io::Error::other("Invalid pane"));
        }
        let mut session = self.inside.clone();
        session.anchor = Some(format!("{sid}:"));
        let dest = path(&session, sid, pane)?;
        self.check()?;
        let folder = self.inside.query(&[
            "-N",
            "display-message",
            "-p",
            "-t",
            &dest,
            // As it is, also with a blank at its end. A line end would get lost on the way, so such a name is refused by its sign.
            "#{s/[\x01-\x1f]+/\x7f/:pane_current_path}",
        ])?;
        let created = super::super::launch::pane(&self.inside, &dest, agent, &folder)?;
        self.activate(&created, false)
    }
    /// Only mark the pane confirmed for this frame.
    fn snapshot(&self, groups: &Groups, shown: &mut (String, String)) -> io::Result<Vec<Item>> {
        update_shown(shown, self.check())?;
        snapshot(&self.inside, groups, &shown.0, &shown.1)
    }
}

fn update_shown(
    shown: &mut (String, String),
    check: io::Result<(String, String)>,
) -> io::Result<()> {
    match check {
        Ok(active) => *shown = active,
        // The inventory may recover before the next client check. Its
        // rows do not prove which pane receives the keyboard.
        Err(e) if e.kind() == io::ErrorKind::TimedOut => *shown = Default::default(),
        Err(e) => return Err(e),
    }
    Ok(())
}

pub(crate) fn monitor(mux: Mux, file: &str) -> io::Result<()> {
    // The same one-view-per-server lock as the ordinary desk (#34), held for the whole loop.
    let _lock = server_lock(&mux)?;
    let config = Groups::load(file)?;
    // This one hangs on a wall, for whoever comes by. It says that an agent asks, and none of its words.
    rail::monitor(move || snapshot(&mux, &config, "", ""), Box::new(|_| None))
}

/// What the agent in the pane of this key asks.
fn question(mux: &Mux, key: &str) -> Option<String> {
    let (sid, pane) = key.split_once('/')?;
    super::super::question::of_pane(mux, sid, pane)
}

fn snapshot(source: &Mux, groups: &Groups, sid: &str, pane: &str) -> io::Result<Vec<Item>> {
    Ok(items(groups.arrange(read(&source.socket)?.0), sid, pane))
}

pub(super) fn items(spaces: super::Snapshot, sid: &str, pane: &str) -> Vec<Item> {
    let mut out = Vec::new();
    for s in spaces {
        if s.unavailable {
            out.push(Item {
                jobs: None,
                label: Msg::Unavailable.text(Lang::from_env()).trim_start().into(),
                active: false,
                state: "error".into(),
                finer: Default::default(),
                key: String::new(),
                group: s.name.clone(),
            });
            continue;
        }
        for p in s.panes {
            let label = pretty(&p);
            let active = s.sid == sid && p.id == pane;
            let state = if s.stale {
                // #11: the last good read of a session that missed this scan's budget.
                "stale".into()
            } else if p.agent.is_none() && p.state == "unknown" {
                "shell".into()
            } else {
                p.word().to_owned()
            };
            let mut item = Item {
                jobs: None,
                label,
                active,
                state,
                finer: crate::i18n::Finer::of(&p.state, &p.detail),
                key: format!("{}/{}", s.sid, p.id),
                group: s.name.clone(),
            };
            item.jobs = p.activity.job_count;
            if p.agent.is_some() {
                if p.activity.activity_status == "unmapped" {
                    item.label = format!("◇ {}", item.label);
                } else if p.activity.activity_status == "unavailable" {
                    item.label = format!("? {}", item.label);
                } else if item.state == "unknown" && p.detail == "osc_title_idle" {
                    item.label = format!("{} ?", item.label);
                }
            }
            out.push(item);
        }
    }
    out
}
pub(crate) fn rail(mux: Mux, source: &str, file: &str, initial: &str) -> io::Result<()> {
    let anchor = mux
        .anchor
        .as_deref()
        .ok_or_else(|| io::Error::other("Run kovan desk"))?;
    let me = mux.query(&[
        "display-message",
        "-p",
        "-t",
        anchor,
        "#{socket_path} #{pane_pid}",
    ])?;
    if !me.contains("/kovan-desk-") || !me.ends_with(&format!(" {}", std::process::id())) {
        return Err(io::Error::other("Run kovan desk"));
    }
    let config = if file == "-" {
        Groups::default()
    } else {
        Groups::load(file)?
    };
    let inventory = mux.query(&["list-panes", "-F", TERMINAL])?;
    let right = inventory
        .lines()
        .filter(|s| s.split_whitespace().next() != Some(anchor))
        .collect::<Vec<_>>();
    if right.is_empty() {
        return Ok(());
    }
    if right.len() != 1 {
        return Err(io::Error::other("Unexpected desk layout"));
    }
    let fields = right[0].split_whitespace().collect::<Vec<_>>();
    if fields.len() != 3
        || !valid_id(fields[0], '%')
        || !fields[1].starts_with("/dev/")
        || (fields[2].parse::<u32>().is_err() && !(initial != "-" && fields[2] == "dead"))
    {
        return Err(io::Error::other("Invalid terminal"));
    }
    let conn = Connection {
        inside: Mux {
            socket: vec!["-S".into(), source.to_owned()],
            anchor: None,
        },
        outside: mux,
        right: fields[0].into(),
        personal: initial != "-",
        view: Arc::new(Mutex::new(View {
            tty: fields[1].into(),
            pid: fields[2].into(),
            pin: (initial != "-").then(|| Pin::parse(initial)).transpose()?,
        })),
    };
    // #37: the agent picker follows the existing launch rule (launch::check_server): new panes
    // only on an unmanaged server. A monitor never reaches this function; an operator desk on a
    // managed socket gets an empty list, so the key does nothing there.
    let agents = if managed(source) || env::var_os("KOVAN_OBSERVER").is_some() {
        Vec::new()
    } else {
        super::super::launch::agents()
    };
    let worker = conn.clone();
    // A newly maximized terminal can report the pre-maximize width at launch.
    // Resize only our own display pane, once per change of the outer window.
    let mut previous_width = 0;
    let prefix = title_prefix();
    let mut shown = prefix.clone();
    // A title the server refused is tried again only after a pause, not on
    // every tick; a different title is tried at once (#139 review D4).
    let mut refused: Option<(String, std::time::Instant)> = None;
    let mut active = Default::default();
    let asked = conn.inside.clone();
    let result = rail::run_with_agents(
        move || {
            let pane = worker
                .outside
                .anchor
                .as_deref()
                .ok_or_else(|| io::Error::other("Missing rail"))?;
            let dimensions = worker.outside.query(&[
                "display-message",
                "-p",
                "-t",
                pane,
                "#{window_width} #{pane_width}",
            ])?;
            if let Some((full, current)) = dimensions.split_once(' ') {
                if let (Ok(full), Ok(current)) = (full.parse::<usize>(), current.parse::<usize>()) {
                    if full >= 60 && full != previous_width {
                        let target = (full / 3).clamp(21, 38);
                        if current != target {
                            worker.outside.query(&[
                                "resize-pane",
                                "-t",
                                pane,
                                "-x",
                                &target.to_string(),
                            ])?;
                        }
                        previous_width = full;
                    } else if full < 60 {
                        // tmux has squeezed the rail by now. Back at the old width it wants its place again.
                        previous_width = 0;
                    }
                }
            }
            let items = worker.snapshot(&config, &mut active)?;
            // The title names the pane on the right, whoever switched it (#32).
            let current = title(&prefix, &items);
            if title_due(
                &current,
                &shown,
                refused.as_ref(),
                std::time::Instant::now(),
            ) {
                // `=desk:` is the exact session, never a prefix match (#139 review D5).
                let name = ["set-option", "-t", "=desk:", "@kovan-title", &current];
                if worker.outside.query(&name).is_ok() {
                    shown = current;
                    refused = None;
                } else {
                    refused = Some((current, std::time::Instant::now()));
                }
            }
            Ok(items)
        },
        |key, toggle| conn.activate(key, toggle),
        conn.personal,
        false,
        vec![],
        None,
        agents,
        |key, agent| conn.start(key, agent),
        Box::new(move |key| question(&asked, key)),
    );
    // Not a word to the other server: one that stands still would keep this desk open. The desk's own server may be
    // late. Only when another terminal has come beside the rail does the window belong to somebody else.
    let replaced = |e: io::Error| e.kind() == io::ErrorKind::Interrupted;
    if !conn.terminal().is_err_and(replaced) {
        let _ = conn.outside.query(&["detach-client", "-s", "=desk"]);
    }
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn nobody_is_attached_only_where_the_answer_has_its_end() {
        for (answer, count) in [
            ("end", Some(0)),
            ("x\nend", Some(1)),
            ("x\nx\nx\nend\n", Some(3)),
            ("", None),
            ("x\nx", None),
            ("x\n\nend", None),
            ("x\nsomething else\nend", None),
            ("end\nx", None),
        ] {
            assert_eq!(super::attached_in(answer), count, "{answer:?}");
        }
    }
    #[test]
    fn a_refused_title_waits_before_it_is_tried_again() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        assert!(!super::title_due("a", "a", None, t0));
        assert!(super::title_due("b", "a", None, t0));
        let refused = ("b".to_owned(), t0);
        assert!(!super::title_due(
            "b",
            "a",
            Some(&refused),
            t0 + Duration::from_secs(1)
        ));
        assert!(super::title_due(
            "c",
            "a",
            Some(&refused),
            t0 + Duration::from_secs(1)
        ));
        assert!(super::title_due(
            "b",
            "a",
            Some(&refused),
            t0 + super::TITLE_RETRY
        ));
    }

    use super::*;

    fn item(group: &str, label: &str, active: bool) -> Item {
        Item {
            jobs: None,
            key: "$1/%1".into(),
            group: group.into(),
            label: label.into(),
            state: "idle".into(),
            finer: Default::default(),
            active,
        }
    }

    #[test]
    fn timeout_clears_the_active_mark_until_a_fresh_client_read() {
        let mut shown = ("$1".to_string(), "%1".to_string());
        update_shown(&mut shown, Err(io::ErrorKind::TimedOut.into())).unwrap();
        assert_eq!(shown, (String::new(), String::new()));
        update_shown(&mut shown, Ok(("$1".into(), "%2".into()))).unwrap();
        assert_eq!(shown.1, "%2");
        assert!(update_shown(&mut shown, Err(io::ErrorKind::Interrupted.into())).is_err());
    }

    #[test]
    fn title_names_the_shown_pane_after_a_stable_prefix() {
        let mut items = vec![
            item("studio", "first", true),
            item("other", "second", false),
        ];
        assert_eq!(title(TITLE, &items), "KOVAN • Desk — studio / first");
        items[0].active = false;
        items[1].active = true;
        assert_eq!(title(TITLE, &items), "KOVAN • Desk — other / second");
        // Nothing validated to show: the stable identity alone.
        items[1].active = false;
        assert_eq!(title(TITLE, &items), TITLE);
        assert_eq!(title(TITLE, &[]), TITLE);
        // An unavailable workspace has no key and is never a shown pane.
        items[1].active = true;
        items[1].key.clear();
        assert_eq!(title(TITLE, &items), TITLE);
        assert_eq!(
            title(TITLE, &[item("", "solo", true)]),
            "KOVAN • Desk — solo"
        );
        assert_eq!(title(TITLE, &[item("\x1b\u{7}", "\u{202e}", true)]), TITLE);
        // A launcher's own prefix is kept in front in the same way.
        items[1].key = "$2/%2".into();
        assert_eq!(
            title("KOVAN • Operator", &items),
            "KOVAN • Operator — other / second"
        );
    }

    #[test]
    fn title_text_is_printable_single_spaced_and_bounded() {
        let hostile = "a\x1b]2;owned\u{7}\u{9b}31m\r\n\tb\u{202e}c\u{200b}d";
        assert_eq!(title_part(hostile), "a]2;owned31m bcd");
        assert_eq!(title_part("  wide \u{a0} gap  "), "wide gap");
        assert_eq!(title_part("kill-server;"), "kill-server");
        assert_eq!(
            title_part("#{pane_title} %H #[fg=red]"),
            "#{pane_title} %H #[fg=red]"
        );
        let long = title_part(&"é".repeat(200));
        assert_eq!(long.chars().count(), TITLE_PART);
        assert!(long.ends_with('…'));
        for label in [hostile, "x;", &"long ".repeat(60)] {
            let text = title(TITLE, &[item("team", label, true)]);
            assert!(text.starts_with("KOVAN • Desk — team / "), "{text}");
            assert!(text.chars().count() <= TITLE.chars().count() + 6 + 2 * TITLE_PART);
            assert!(!text.ends_with(';') && !text.chars().any(char::is_control));
        }
    }

    #[test]
    fn a_second_view_of_the_same_server_is_refused() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let root = env::temp_dir().join(format!("kovan-desk-lock-{}-{nanos}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        // #78: the root is removed when the test ends, also after a failed assert.
        struct Root(std::path::PathBuf);
        impl Drop for Root {
            fn drop(&mut self) {
                let removed = std::fs::remove_dir_all(&self.0);
                if !std::thread::panicking() {
                    assert!(
                        removed.is_ok() || !self.0.exists(),
                        "test root left: {removed:?}"
                    );
                }
            }
        }
        let _teardown = Root(root.clone());
        let first = lock_desk_dir(&root, 4242).unwrap();
        let err = lock_desk_dir(&root, 4242).unwrap_err();
        assert_eq!(err.to_string(), closed(Msg::DeskOpen).to_string());
        // Another server has its own lock; releasing the first frees it again.
        let _other = lock_desk_dir(&root, 4243).unwrap();
        // A child between fork and exec still has a descriptor for the same open file.
        let _inherited = first.try_clone().unwrap();
        drop(first);
        let _again = lock_desk_dir(&root, 4242).unwrap();
        assert!(lock_server("not-a-pid").is_err());
    }
}
