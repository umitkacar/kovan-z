//! Keep tmux in charge of sessions and panes. Never send input to a target.
mod attached;
mod begin;
mod cache;
mod copies;
mod dead_desks;
mod find;
mod fleet;
mod home;
mod hook;
mod inbox;
mod join;
mod journal;
mod launch;
mod lifecycle;
mod machines;
mod name;
mod paint;
mod past;
mod preview;
mod question;
mod say;
mod screens;
pub(crate) mod settings;
mod snapshot;
mod tasks;
mod timeline;
mod typed;
mod update;
mod wait;
mod whole;
mod wire;
mod workspace;
mod worktrees;
use crate::{
    detect,
    sidebar::{self, Row},
};
use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc, Arc, Mutex,
};
use std::{
    env,
    io::{self, IsTerminal, Read},
    process::{Command, Stdio},
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

pub(crate) use inbox::clean;
pub(crate) use machines::can_keep_connections;

const HELP: &str = "Kovan • a local agent sidebar for tmux
  kovan                                Home outside tmux, sidebar inside tmux
  kovan desk [--groups FILE]           Monitor without attaching a client
  kovan desk --interactive [--groups FILE]  One pane on a personal server. F9 then w toggles the window
  kovan -S PATH desk --operator --groups FILE  Use an authorized keyboard on a managed server
  kovan -S PATH desk --groups FILE --monitor   Read-only worker visibility
  kovan -S PATH desk --clients          How many terminals are attached to it now
  kovan machines FILE [--json]         Live inventory from explicitly configured hosts
  kovan machines FILE --config --json  The checked configuration, nobody is contacted
  kovan roster [--local] [--json]                Optional read-only mesh-list roster
  kovan desk --machines FILE [--mesh]  Monitor hosts, input requires input=true per host
  kovan flow PROJECT status          Agent freshness, capacity and task progress
  kovan flow --help                  Dispatch, acknowledge, track, answer and review
  kovan transfer FILE FROM TO --id REQUEST --note TEXT [--stage STAGE]
  kovan home [--groups FILE]           Local workspaces, previews and SSH
  kovan demo [--detach]                Three offline interactive examples
  kovan launch AGENT DIR [TASK] [--session NAME]  Preview and press Enter to start Claude, Codex or a shell
  kovan launch AGENT DIR [TASK] [--session NAME] [--yes [--shared]] --wait [--timeout-ms N] [--json [--started]]  The same, and say whether the agent has begun
  kovan launch AGENT DIR [TASK] --worktree [NAME] [--link FOLDER]...   The same in a git worktree of its own, when you have allowed it
  kovan worktrees [--all] [--json]     The worktrees of this repository, or all that KOVAN has made
  kovan worktrees remove NAME [--drop PATH]... [--drop-commits] [--yes]  Take one away; its branch stays
  kovan report AGENT STATE             Publish a pane-local status for 30 seconds
  kovan report clear                   Clear the current pane's report
  kovan hook claude|codex              Record what the agent's own hook says (stdin, called by the agent)
  kovan hook --print claude|codex      Print the settings a person would add for it
  kovan start [--detach] [NAME]        Launch an isolated session (default: main)
  kovan [-L NAME | -S SOCKET] [-t SESSION] next     Focus the next blocked or done pane
  kovan [-L NAME | -S SOCKET] [-t SESSION] open       Open once, on the left of this window
  kovan [-L NAME | -S SOCKET] [-t SESSION] open --all  Refresh sidebars in all KOVAN windows
  kovan [-L NAME | -S SOCKET] [-t SESSION] list       Print this session's non-sidebar panes as JSON
  kovan [-L NAME | -S SOCKET] snapshot [--names] [--clients] [--views] [--operator] [--follow]  Pane state and optional client bindings as JSON
  kovan [-L NAME | -S SOCKET] timeline PIN    What one agent did since it began, from its own hooks
  kovan [-L NAME | -S SOCKET] question PIN    What one agent asks right now, as it stands on its screen
  kovan [-L NAME | -S SOCKET] find PIN [--follow-pane] [--operator]    Search in what a pane has written, also above its screen
  kovan [-L NAME | -S SOCKET] name PIN TEXT|--clear|--input BYTES [--operator]    Give one pane a name of your own, or take it away
  kovan [-L NAME | -S SOCKET] [-t SESSION] preview %ID --json [--lines N]  Read the last lines (default 40, maximum 500)
  kovan classify --agent NAME [--title TITLE]   Read a visible screen from stdin
  kovan classify --agent NAME --question        The question on a screen from stdin, or null
  kovan observe claude|codex            Project provider JSON from stdin without attaching
  kovan observe --catalog               List state names and evidence sources
  kovan observe --timeline SOURCE       Summarize ordered status samples for one subject
  kovan observe --v2|--replay claude|codex  Normalize a snapshot or replay one task
  kovan board [--print]                Task board for panes in this session
  kovan task %ID TITLE                 Assign a local task title to a pane
  kovan task --clear %ID               Remove a task title
  kovan lane %ID LANE                  todo, doing, review, done or auto
  kovan review [--staged|--pr N|--prs] Read local or GitHub changes
  kovan review --open [BRANCH]         Read a branch on GitHub, then open a pull request
  kovan browse [URL]                   Optional Linux WebKit window
  kovan remote [--print] HOST [NAME]   Start or resume KOVAN over SSH
  kovan inbox [--all] [--stale] [--json]         Attention items and pending handoffs
  kovan wait %ID --until STATE[,STATE] [--timeout-ms N] [--json]
  kovan handoff %FROM %TO --note TEXT [--stage STAGE] [--json]
  kovan accept ID | cancel ID          Accept or cancel a pending handoff
  kovan fleet HOST=FILE... [--html]    Combine saved inbox snapshots offline
  kovan history [ID] [--notes] [--json]  Local handoff history, notes hidden by default
  kovan restore ID %TO                 Copy recorded task into an empty pane
  kovan -L SERVER -t SESSION save-workspace NAME   Save a private layout checkpoint
  kovan checkpoints [--clean [--apply]]   Inspect automatic saves, preview cleanup or apply it
  kovan -L SERVER checkpoints             Which sessions are saved, and why one is not
  kovan -L SERVER recover-workspace NAME SESSION [--json]   Rebuild in a fresh detached session
  kovan -L SERVER kept --json          What the last server has kept, for a program. Starts none
  kovan modules --json                 Which modules you have added, and whether each answers
  kovan modules add PATH               Register a local archive, switched off
  kovan modules on|off|forget NAME     Enable, disable or forget a listed program
  kovan modules count NAME [--as LABEL] --json  How many messages wait, if known
  kovan modules questions NAME --json  How many questions wait, have ended or have newer replies
  kovan modules turns NAME --json      Which next step open tasks wait for
  kovan modules recent NAME --json     How many decisions there are, and what the last day brought
  kovan settings [--json|--screen]     What KOVAN may do, and who decides it
  kovan language [en|tr|system]        Show or save your language
  kovan settings worktrees|links use|forbidden  Allow it or forbid it for yourself
  kovan doctor [--json] [--smoke]       Check the install. Alias: check-up
  kovan update [--back]                 Change to the newest signed release; --back goes back at once
  kovan update --check [--json]         Look whether a newer signed release is offered; changes nothing
  kovan --version
Inside tmux, select the sidebar and use / search, a attention, Enter focus, ? help, q quit.
Set pane options @kovan-agent and @kovan-name for wrappers and custom labels.";

/// The same commands as HELP, described in Turkish (#175).
const HELP_TR: &str = "Kovan • tmux için yerel ajan kenar çubuğu
  kovan                                tmux dışında ana ekran, içinde kenar çubuğu
  kovan desk [--groups FILE]           İstemci eklemeden izle
  kovan desk --interactive [--groups FILE]  Kişisel sunucuda tek panel. F9 ardından w ile pencereye geç
  kovan -S PATH desk --operator --groups FILE  Yönetilen sunucuda yetkili klavye
  kovan -S PATH desk --groups FILE --monitor   Salt okunur işçi görünümü
  kovan -S PATH desk --clients          Şu an kaç terminalin bağlı olduğu
  kovan machines FILE [--json]         Açıkça yapılandırılmış makinelerin canlı envanteri
  kovan machines FILE --config --json  Denetlenmiş yapılandırma, hiçbir makineye bağlanılmaz
  kovan roster [--local] [--json]                İsteğe bağlı, salt okunur mesh-list listesi
  kovan desk --machines FILE [--mesh]  Makineleri izle; yazmak için makine başına input=true
  kovan flow PROJECT status          Ajan tazeliği, kapasite ve görev ilerlemesi
  kovan flow --help                  Dağıt, onayla, izle, yanıtla ve incele
  kovan transfer FILE FROM TO --id REQUEST --note TEXT [--stage STAGE]
  kovan home [--groups FILE]           Yerel çalışma alanları, önizlemeler ve SSH
  kovan demo [--detach]                Üç çevrimdışı etkileşimli örnek
  kovan launch AGENT DIR [TASK] [--session NAME]  Önizle; Claude, Codex veya kabuğu Enter ile başlat
  kovan launch AGENT DIR [TASK] [--session NAME] [--yes [--shared]] --wait [--timeout-ms N] [--json [--started]]  Aynısı; ajanın başlayıp başlamadığını da söyler
  kovan launch AGENT DIR [TASK] --worktree [NAME] [--link FOLDER]...   Aynısı, izin verdiyseniz kendi git çalışma ağacında
  kovan worktrees [--all] [--json]     Bu deponun çalışma ağaçları ya da KOVAN'ın açtıklarının hepsi
  kovan worktrees remove NAME [--drop PATH]... [--drop-commits] [--yes]  Birini kaldır; dalı kalır
  kovan report AGENT STATE             Panele özel bir durumu 30 saniye yayınla
  kovan report clear                   Bu panelin bildirimini temizle
  kovan hook claude|codex              Ajanın kendi kancasının söylediğini kaydet (stdin, ajan çağırır)
  kovan hook --print claude|codex      Bunun için eklenecek ayarları yazdır
  kovan start [--detach] [NAME]        Yalıtılmış bir oturum aç (varsayılan: main)
  kovan [-L NAME | -S SOCKET] [-t SESSION] next     Sıradaki bekleyen veya bitmiş panele odaklan
  kovan [-L NAME | -S SOCKET] [-t SESSION] open       Bu pencerenin soluna bir kez aç
  kovan [-L NAME | -S SOCKET] [-t SESSION] open --all  Tüm KOVAN pencerelerinde kenar çubuklarını yenile
  kovan [-L NAME | -S SOCKET] [-t SESSION] list       Bu oturumun kenar çubuğu dışındaki panellerini JSON yaz
  kovan [-L NAME | -S SOCKET] snapshot [--names] [--clients] [--views] [--operator] [--follow]  Panel durumlarını ve isteğe bağlı istemci eşleşmelerini JSON yaz
  kovan [-L NAME | -S SOCKET] timeline PIN    Bir ajanın başladığından beri ne yaptığı, kendi kancalarından
  kovan [-L NAME | -S SOCKET] question PIN    Bir ajanın şu anda ne sorduğu, ekranında yazdığı gibi
  kovan [-L NAME | -S SOCKET] find PIN [--follow-pane] [--operator]    Bir panelin yazdıklarında, ekranın üstünde kalanlarda da ara
  kovan [-L NAME | -S SOCKET] name PIN TEXT|--clear|--input BYTES [--operator]    Bir panele kendi adınızı verin ya da adı kaldırın
  kovan [-L NAME | -S SOCKET] [-t SESSION] preview %ID --json [--lines N]  Son satırları oku (varsayılan 40, en çok 500)
  kovan classify --agent NAME [--title TITLE]   Görünen ekranı standart girdiden oku
  kovan classify --agent NAME --question        Standart girdideki ekranın sorusu, yoksa null
  kovan observe claude|codex            Standart girdiden sağlayıcı durumlarını oku
  kovan observe --catalog               Durum adlarını ve kanıt kaynaklarını listele
  kovan observe --timeline SOURCE       Tek bir hedefin sıralı durum kayıtlarını özetle
  kovan observe --v2|--replay claude|codex  Anlık durumu veya tek görev geçmişini yorumla
  kovan board [--print]                Bu oturumdaki paneller için görev panosu
  kovan task %ID TITLE                 Bir panele yerel görev başlığı ver
  kovan task --clear %ID               Görev başlığını kaldır
  kovan lane %ID LANE                  todo, doing, review, done veya auto
  kovan review [--staged|--pr N|--prs] Yerel veya GitHub değişikliklerini oku
  kovan review --open [BRANCH]         GitHub'daki bir dalı oku, sonra pull request aç
  kovan browse [URL]                   İsteğe bağlı Linux WebKit penceresi
  kovan remote [--print] HOST [NAME]   KOVAN'ı SSH üzerinden başlat veya sürdür
  kovan inbox [--all] [--stale] [--json]         Dikkat gerektirenler ve bekleyen devirler
  kovan wait %ID --until STATE[,STATE] [--timeout-ms N] [--json]
  kovan handoff %FROM %TO --note TEXT [--stage STAGE] [--json]
  kovan accept ID | cancel ID          Bekleyen bir devri kabul et veya iptal et
  kovan fleet HOST=FILE... [--html]    Kayıtlı gelen kutusu görüntülerini çevrimdışı birleştir
  kovan history [ID] [--notes] [--json]  Yerel devir geçmişi, notlar varsayılan olarak gizli
  kovan restore ID %TO                 Kayıtlı görevi boş bir panele kopyala
  kovan -L SERVER -t SESSION save-workspace NAME   Özel bir düzen noktası kaydet
  kovan checkpoints [--clean [--apply]]   Otomatik kayıtları incele, temizliği göster veya uygula
  kovan -L SERVER checkpoints             Hangi oturumlar kaydediliyor, kaydedilmeyen neden kaydedilmiyor
  kovan -L SERVER recover-workspace NAME SESSION [--json]   Yeni, ayrık bir oturumda yeniden kur
  kovan -L SERVER kept --json          Son sunucunun sakladıkları, bir program için. Sunucu başlatmaz
  kovan modules --json                 Hangi modülleri eklediğiniz ve her birinin cevap verip vermediği
  kovan modules add PATH               Yerel arşivi kapalı olarak listeye ekle
  kovan modules on|off|forget NAME     Listedeki programı aç, kapat veya listeden çıkar
  kovan modules count NAME [--as LABEL] --json  Bekleyen mesaj sayısı, biliniyorsa
  kovan modules questions NAME --json  Kaç soru yanıt bekliyor, kaçı sona erdi, kaç yeni yanıt var
  kovan modules turns NAME --json      Açık görevler hangi sıradaki adımı bekliyor
  kovan modules recent NAME --json     Kaç karar var, son 24 saatte ne eklendi
  kovan settings [--json|--screen]     KOVAN'ın neler yapabileceği ve buna kimin karar verdiği
  kovan language [en|tr|system]        Dili göster veya seçiminizi kaydet
  kovan settings worktrees|links use|forbidden  Kendiniz için izin verin ya da yasaklayın
  kovan doctor [--json] [--smoke]       Kurulumu denetle. Diğer adı: check-up
  kovan update [--back]                 En yeni imzalı sürüme geç; --back hemen önceki sürüme döner
  kovan update --check [--json]         Daha yeni imzalı bir sürüm sunuluyor mu diye bak; bir şey değişmez
  kovan --version
tmux içinde kenar çubuğunu seçin: / ara, a dikkat, Enter odaklan, ? yardım, q çık.
Sarmalayıcılar ve özel etiketler için @kovan-agent ve @kovan-name panel seçeneklerini ayarlayın.";

/// The help text in the chosen language (#175).
fn help(lang: crate::i18n::Lang) -> &'static str {
    match lang {
        crate::i18n::Lang::En => HELP,
        crate::i18n::Lang::Tr => HELP_TR,
    }
}

/// How long one answer of tmux may take, in seconds. A view that draws again and again keeps its last reading after three; see
/// `may_wait` for those that wait longer on a busy computer.
static PATIENCE: AtomicU64 = AtomicU64::new(3);
const LONGER: u64 = 10;
/// For the screen of each agent, one after the other. Without it the list still says who is there.
const SCREEN: Duration = Duration::from_secs(3);

/// What a program wrote stands in the pipe when it has ended, and the reader needs a moment for it. The end of that output is not
/// the program's alone: tmux hands it over to its server, and one that stands still keeps it open for as long as it likes. So long
/// at least, on a busy computer: a command that has made something is not to be called late for that.
const BEHIND: Duration = Duration::from_secs(1);

/// Read beside a program, and wait for it with a limit.
fn aside<T: Send + 'static>(read: impl FnOnce() -> T + Send + 'static) -> mpsc::Receiver<T> {
    let (to, from) = mpsc::channel();
    thread::spawn(move || to.send(read()));
    from
}

fn patience() -> Duration {
    Duration::from_secs(PATIENCE.load(Ordering::Relaxed))
}

/// Whether this command may wait longer. One that makes something always: to give up in the middle of that is worst of all. One
/// that only reads does so for a person at a terminal; a program that asks has a limit of its own, and hears better after
/// three seconds that KOVAN did not answer than nothing at all.
fn may_wait(args: &[&str], person: bool) -> bool {
    match args {
        ["list" | "inbox" | "checkpoints", ..] => person,
        ["board", flags @ ..] => person && flags.contains(&"--print"),
        _ => makes(args),
    }
}

fn makes(args: &[&str]) -> bool {
    matches!(
        args,
        [
            "start"
                | "launch"
                | "open"
                | "next"
                | "task"
                | "lane"
                | "name"
                | "machine-begin"
                | "machine-begun",
            ..
        ] | ["handoff" | "accept" | "cancel" | "restore", ..]
            | ["save-workspace" | "recover-workspace", ..]
            | ["worktrees", "remove", ..]
    )
}

/// Whether this process was called to make something, and whether it has asked tmux for something that stays.
static MAKES: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicBool = AtomicBool::new(false);

/// A question leaves nothing behind. Each command of a sequence counts, and options such as `-N` stand ahead of one.
fn leaves_something(args: &[&str]) -> bool {
    args.split(|word| *word == ";")
        .filter_map(|one| one.iter().find(|word| !word.starts_with('-')))
        .any(|command| {
            !["display-", "list-", "show-"]
                .iter()
                .any(|front| command.starts_with(front))
                && !matches!(*command, "capture-pane" | "has-session")
        })
}

/// What stands behind an error. tmux does what it has heard as soon as it goes on, also when nobody waits for its answer any more.
pub(crate) fn afterthought(error: &io::Error) -> &'static str {
    if error.kind() == io::ErrorKind::TimedOut
        && MAKES.load(Ordering::Relaxed)
        && ASKED.load(Ordering::Relaxed)
    {
        "; it may have happened all the same, so look at `kovan list` before you try again"
    } else {
        ""
    }
}

/// Commands that print their own `--help`.
const OWN_HELP: [&str; 6] = ["demo", "inbox", "flow", "machines", "review", "check-up"];

/// The command words that one line of HELP documents.
fn commands_of(line: &str) -> Vec<&str> {
    let mut words = line.split_whitespace();
    if words.next() != Some("kovan") {
        return vec![];
    }
    let mut in_option = false;
    while let Some(word) = words.next() {
        if in_option || word.starts_with('[') {
            in_option = !word.ends_with(']');
        } else if matches!(word, "-L" | "-S" | "-t") {
            words.next();
        } else if word.starts_with('-') || word.starts_with(|c: char| !c.is_ascii()) {
            return vec![];
        } else {
            // `kovan accept ID | cancel ID` documents two commands on one line.
            let rest: Vec<&str> = words.collect();
            let second = rest.windows(2).filter(|pair| pair[0] == "|");
            return std::iter::once(word)
                .chain(second.map(|pair| pair[1]))
                .collect();
        }
    }
    vec![]
}

/// The HELP lines whose command word is `command`, for `COMMAND --help`.
fn command_help(command: &str) -> Option<String> {
    if command == "machine-join" {
        return Some(format!(
            "kovan machine-join PIN (--interactive|--operator) [VIEW FLAGS]\n{}\n--fresh-input requires --own-window --sight --smooth --frame-ack --last",
            machines::OWN_VIEW.iter().copied().filter(|s| s.starts_with("--")).collect::<Vec<_>>().join(" ")
        ));
    }
    let lines: Vec<&str> = help(crate::i18n::Lang::from_env())
        .lines()
        .filter(|line| commands_of(line).contains(&command))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The command that was probably meant: one with at most two letters added, left out, changed or swapped.
fn nearest(typed: &str) -> Option<&'static str> {
    HELP.lines()
        .filter(|line| line.starts_with("  kovan "))
        .flat_map(commands_of)
        .filter(|name| name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'))
        .map(|name| (steps(typed, name), name))
        .filter(|(steps, name)| *steps <= 2 && *steps * 2 < name.len())
        .min_by_key(|(steps, _)| *steps)
        .map(|(_, name)| name)
}

fn steps(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().take(40).collect(), b.chars().collect());
    let mut rows = vec![(0..=b.len()).collect::<Vec<_>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let change = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut least = change.min(rows[i - 1][j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(rows[i - 2][j - 2] + 1);
            }
            row.push(least);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

/// What was typed and is none of KOVAN's: which word it was, and where to go from there. The whole help would push that out of
/// the window.
fn not_a_command(args: &[&str]) -> io::Error {
    let lang = crate::i18n::Lang::from_env();
    let said = |msg: crate::i18n::Msg, values: &[&str]| crate::i18n::fill(msg.text(lang), values);
    use crate::i18n::Msg;
    let typed = clean(args.first().copied().unwrap_or_default());
    let mut lines = vec![];
    if let Some(usage) = args.first().and_then(|command| command_help(command)) {
        lines.push(said(Msg::WrongWords, &[&typed]));
        lines.push(usage);
    } else {
        lines.push(said(Msg::NoCommand, &[&typed]));
        if let Some(near) = nearest(&typed) {
            lines.push(said(Msg::DidYouMean, &[near]));
        }
    }
    lines.push(Msg::AllCommands.text(lang).to_owned());
    io::Error::other(lines.join("\n"))
}

/// What runs in a pane (#69). It is recognised from the process, never derived from `state`, and
/// `state` keeps its six values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    /// A recognised agent; `agent` carries its name.
    Agent,
    /// A recognised shell, terminal tool or dashboard (`detect::terminal_command`).
    Terminal,
    /// Neither: the process is not classified. An agent behind a wrapper lands here, not in `terminal`.
    Unknown,
}

// Names, window titles, agents, details and tasks come from tmux and pane programs. JSON output
// carries them through the display sanitiser (controls, C1 and bidi overrides), like inbox (#49).
#[derive(Clone, Serialize)]
struct Pane {
    #[serde(flatten)]
    activity: home::activity::Reading,
    attention: bool,
    id: String,
    #[serde(serialize_with = "display")]
    name: String,
    /// A user label can look exactly like a generated name, including the pane ID.
    #[serde(skip_serializing)]
    named: bool,
    /// Of the process with which the pane began.
    #[serde(skip_serializing)]
    pid: u32,
    #[serde(serialize_with = "display")]
    window: String,
    #[serde(serialize_with = "display_opt")]
    agent: Option<String>,
    kind: Kind,
    state: String,
    #[serde(serialize_with = "display")]
    detail: String,
    /// The agent rests, and a line stands in its box that nobody has sent. `state` stays unknown: nothing may be sent into that box.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    draft: bool,
    active: bool,
    #[serde(serialize_with = "display")]
    task: String,
    #[serde(serialize_with = "display")]
    lane: String,
    #[serde(serialize_with = "display_opt")]
    report: Option<String>,
    /// Outcome of this scan's screen read. `detail` is display text only (#65).
    #[serde(skip_serializing)]
    read_status: ReadStatus,
}

impl Pane {
    /// The state under which a person sees it. Whatever a program does to an agent asks for `state`.
    fn word(&self) -> &str {
        if self.draft {
            "draft"
        } else {
            home::activity::label(&self.state, self.activity.work_mode)
        }
    }
}

/// Whether a pane's screen could be read. Internal: never serialised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReadStatus {
    /// Read, reused from a fresh classification, or not needed for this pane.
    Ok,
    /// The screen capture failed.
    Unavailable,
}

pub(in crate::mux) fn display<S: serde::Serializer>(text: &str, out: S) -> Result<S::Ok, S::Error> {
    out.serialize_str(&inbox::clean(text))
}

pub(in crate::mux) fn display_opt<S: serde::Serializer>(
    text: &Option<String>,
    out: S,
) -> Result<S::Ok, S::Error> {
    match text {
        Some(text) => display(text, out),
        None => out.serialize_none(),
    }
}

// The managed status line names `kovan open` while the current window has no
// live sidebar, however that sidebar went away (#41). Nothing is reopened.
// While it has one, the line names the keys that lead into it, where the window is wide enough for both.
// A dead pane kept by remain-on-exit still carries the marker and is no sidebar.
const STATUS_RIGHT: &str = concat!(
    "#{?#{P:#{?@kovan-sidebar,#{?pane_dead,,1},}},",
    "#{?#{e|<:#{window_width},80},,#[fg=colour244]Ctrl-b ←  Sidebar   },",
    "#[fg=colour220]kovan open#[fg=colour244]  Sidebar   }",
    "#[fg=colour244]Ctrl-b d  Detach  #[fg=colour220]%H:%M "
);
/// The same line in Turkish, for whoever starts the session with Turkish words.
const STATUS_RIGHT_TR: &str = concat!(
    "#{?#{P:#{?@kovan-sidebar,#{?pane_dead,,1},}},",
    "#{?#{e|<:#{window_width},80},,#[fg=colour244]Ctrl-b ←  Liste   },",
    "#[fg=colour220]kovan open#[fg=colour244]  Liste   }",
    "#[fg=colour244]Ctrl-b d  Ayrıl  #[fg=colour220]%H:%M "
);
fn status_right() -> &'static str {
    match crate::i18n::Lang::from_env() {
        crate::i18n::Lang::En => STATUS_RIGHT,
        crate::i18n::Lang::Tr => STATUS_RIGHT_TR,
    }
}
// The lines that KOVAN itself wrote before. A resumed session is upgraded only from one of these exact values.
const STATUS_RIGHT_BEFORE: [&str; 3] = [
    "#[fg=colour244]Ctrl-b d  Detach  #[fg=colour220]%H:%M ",
    concat!(
        "#{?#{P:#{?@kovan-sidebar,#{?pane_dead,,1},}},,",
        "#[fg=colour220]kovan open#[fg=colour244]  Sidebar   }",
        "#[fg=colour244]Ctrl-b d  Detach  #[fg=colour220]%H:%M "
    ),
    concat!(
        "#{?#{P:#{?@kovan-sidebar,#{?pane_dead,,1},}},,",
        "#[fg=colour220]kovan open#[fg=colour244]  Liste   }",
        "#[fg=colour244]Ctrl-b d  Ayrıl  #[fg=colour220]%H:%M "
    ),
];
const STATUS_RIGHT_LENGTH: &str = "48";
const STATUS_RIGHT_LENGTH_BEFORE_HINT: &str = "38";
fn closed_hint() -> &'static str {
    crate::i18n::Msg::SidebarClosed.text(crate::i18n::Lang::from_env())
}

/// A word of the disk or of a person, for a place where tmux reads a format: every '#' twice, and those in front of a '[' as they are,
/// since tmux leaves them as they are, too.
fn literal(word: &str) -> String {
    let mut out = String::with_capacity(word.len() + 8);
    let mut rest = word;
    while let Some(at) = rest.find('#') {
        let behind = rest[at..].trim_start_matches('#');
        let marks = rest.len() - at - behind.len();
        out.push_str(&rest[..at]);
        out.push_str(&"#".repeat(if behind.starts_with('[') {
            marks
        } else {
            2 * marks
        }));
        rest = behind;
    }
    out + rest
}

/// The folder in which the person stands, by the name that tmux itself would take: the way of the shell, so that a link stays a link.
/// None where that name cannot be handed on.
fn here() -> Option<String> {
    let real = env::current_dir().ok()?;
    let same = env::var_os("PWD")
        .map(std::path::PathBuf::from)
        .filter(|way| way.is_absolute())
        .filter(
            |way| matches!((way.canonicalize(), real.canonicalize()), (Ok(a), Ok(b)) if a == b),
        );
    let way = same.unwrap_or(real).into_os_string().into_string().ok()?;
    workspace::usable(&way).then_some(way)
}

/// Whether a program can begin there: a folder, and one that this user can go into.
fn enterable(dir: &std::path::Path) -> bool {
    dir.join(".").is_dir()
}

/// What tmux does when somebody opens a window in a session of KOVAN: that window gets a sidebar as the first one has. Not one that
/// is opened behind the one in front, since a program does that, and not where the person has switched it off.
fn window_sidebar() -> io::Result<String> {
    let path = crate::companion::program()?;
    let exe = path
        .to_str()
        .filter(|exe| journal::printable(exe, 4096))
        .ok_or_else(|| io::Error::other("invalid path"))?;
    // For the shell first, then for the format of run-shell, which would read '#' as its own.
    let exe = literal(&format!("'{}'", exe.replace('\'', "'\\''")));
    let language = crate::i18n::Lang::from_env().code();
    // The pane that was made, and not the window in front: with three windows in a row that is another one by now.
    let open = format!(
        "TMUX=#{{q:socket_path}},#{{pid}},0 TMUX_PANE=#{{pane_id}} KOVAN_LANGUAGE={language} {exe} open >/dev/null 2>&1 || :"
    );
    Ok(format!(
        "if-shell -F '#{{&&:#{{window_active}},#{{!=:#{{@kovan-window-sidebar}},off}}}}' {}",
        tmux_quote(&format!("run-shell -b {}", tmux_quote(&open)))
    ))
}

/// Match the command as tmux prints it, not just words a personal hook could
/// contain. Only the language and the quoted absolute path can vary.
fn is_window_sidebar(command: &str) -> bool {
    let Some(rest) = command.strip_prefix(concat!(
        r##"if-shell -F "#{&&:#{window_active},#{!=:#{@kovan-window-sidebar},off}}" "run-shell -b '"##,
        "TMUX=#{q:socket_path},#{pid},0 TMUX_PANE=#{pane_id} KOVAN_LANGUAGE=",
    )) else {
        return false;
    };
    let Some(path) = rest
        .strip_prefix("en ")
        .or_else(|| rest.strip_prefix("tr "))
        .and_then(|s| s.strip_prefix(r#"'\"'\"'/"#))
        .and_then(|s| s.strip_suffix(r#"'\"'\"' open >/dev/null 2>&1 || :'""#))
    else {
        return false;
    };
    // Each shell apostrophe is quoted again for tmux. No other quote
    // may close the path and introduce another command.
    !path.is_empty()
        && !path
            .replace(r#"'\"'\"'\\'\"'\"''\"'\"'"#, "")
            .contains('\'')
}

const WINDOW_HOOK: &str = "after-new-window[5682]";
// Even an empty command occupies an index. Expect no local indices and
// the global array with no index. An unreadable format must not match.
const NO_WINDOW_HOOK: &str = concat!(
    "#{==:",
    "#{O:#{?#{==:#{option_name},after-new-window},#{option_array_index},}}",
    "#{O/g:#{?#{==:#{option_name},after-new-window},global#{option_array_index},}}",
    ",global}"
);

/// Keep the exact command to compare at write time. Inherited slots have
/// a trailing star and must never become local hooks.
fn window_hook(hooks: &str) -> Option<(&str, &str)> {
    if matches!(hooks, "" | "after-new-window") {
        return Some((WINDOW_HOOK, ""));
    }
    hooks.lines().find_map(|line| {
        let (slot, command) = line.split_once(' ')?;
        let index = slot.strip_prefix("after-new-window[")?.strip_suffix(']')?;
        (index.parse::<u32>().is_ok() && is_window_sidebar(command)).then_some((slot, command))
    })
}

/// The server evaluates this condition and runs the indexed set-hook in
/// one if-shell -F. An empty session may have acquired a global hook. For
/// renewal, O: visits only local options, even if a global copy is identical.
fn hook_unchanged(slot: &str, previous: &str) -> String {
    if previous.is_empty() {
        return NO_WINDOW_HOOK.to_owned();
    }
    let current = [
        "#{O:#{?#{==:#{option_name}[#{option_array_index}],",
        slot,
        "},#{option_value},}}",
    ]
    .concat();
    let expected = literal(previous).replace(',', "#,").replace('}', "#}");
    format!("#{{==:{current},{expected}}}")
}

fn set_window_hook(sid: &str, slot: &str, sidebar: &str) -> String {
    format!(
        "set-hook -t {} {slot} {}",
        tmux_quote(sid),
        tmux_quote(sidebar)
    )
}

fn sidebar_preference(value: &str) -> Option<u16> {
    value.parse().ok().filter(|&cols| cols >= 12)
}

fn sidebar_width(total: u16, preference: Option<u16>) -> u16 {
    ((total as u32 * 2 / 5) as u16)
        .clamp(12, preference.unwrap_or(26))
        .min(total.saturating_sub(3).max(1))
}

type SidebarFit = (u16, Option<u16>);

fn sidebar_resize(
    cols: u16,
    current: u16,
    preferred: Option<u16>,
    last_fit: Option<SidebarFit>,
) -> Option<u16> {
    // A divider drag resizes the pane but leaves the window unchanged.
    if cols < 40 || last_fit == Some((cols, preferred)) {
        return None;
    }
    let wanted = sidebar_width(cols, preferred);
    let tolerance = if preferred.is_some() { 0 } else { 3 };
    (current.abs_diff(wanted) > tolerance).then_some(wanted)
}

fn valid_id(value: &str, prefix: char) -> bool {
    value.starts_with(prefix) && value.len() > 1 && value[1..].bytes().all(|b| b.is_ascii_digit())
}

/// Release a directory lock even if a child between fork and exec still
/// holds a duplicate of the open file. Wrap only a successful acquisition.
#[derive(Debug)]
struct DirLock(std::fs::File);

impl Drop for DirLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

impl std::ops::Deref for DirLock {
    type Target = std::fs::File;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Clone)]
struct Mux {
    socket: Vec<String>,
    anchor: Option<String>,
}

/// A linked window belongs to several sessions. Keep the one we last read
/// until tmux confirms that it no longer contains this sidebar.
#[derive(Clone)]
struct SidebarTarget(Arc<Mutex<String>>);

impl SidebarTarget {
    fn id(&self) -> String {
        self.0.lock().unwrap().clone()
    }

    fn mux(&self) -> Mux {
        Mux {
            socket: Vec::new(),
            anchor: Some(self.id()),
        }
    }

    fn list(&self) -> io::Result<Vec<Pane>> {
        let current = self.mux();
        let error = match current.list() {
            Ok(rows) => return Ok(rows),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => return Err(e),
            Err(e) => e,
        };
        // Only a failed scan pays for a server-wide lookup. A bare pane ID
        // alone would pick the most recently used session on every link.
        let id = self.id();
        let (_, pane) = id.split_once(':').unwrap();
        let suffix = format!(":{pane} {}", std::process::id());
        let places = current.query(&[
            "list-panes",
            "-a",
            "-F",
            "#{session_id}:#{window_id}.#{pane_id} #{pane_pid}",
        ])?;
        let mut next = None;
        for session in places.lines().filter_map(|line| line.strip_suffix(&suffix)) {
            let target = format!("{session}:{pane}");
            if target == id || !valid_id(session, '$') {
                return Err(error);
            }
            next.get_or_insert(target);
        }
        let target = next.ok_or(error)?;
        let rows = Mux {
            anchor: Some(target.clone()),
            ..current
        }
        .list()?;
        *self.0.lock().unwrap() = target;
        Ok(rows)
    }
}

/// Name the tmux command, not a leading global flag such as `-N` (#76), and
/// add the first line of tmux's own diagnostic, bounded and printable.
/// Before the first session of a server that KOVAN begins without the settings of a person. A pane there keeps as many rows as other terminals do:
/// tmux's own number is 2,000, and whoever scrolls back through a long build is at its end too early. A server that has a session already
/// keeps its number, whoever has set it.
///
/// It also counts the bells of each window. tmux's own mark says that there was one, and nobody takes it away as long as no tmux client goes to
/// that window. The hook has a place of its own: one that a person appends goes on beside it, and one that a person sets takes its place.
const OWN_SERVER: [&str; 7] = [
    "-f",
    "/dev/null",
    "if-shell",
    "-F",
    "#{==:#{server_sessions},0}",
    "set-option -g history-limit 10000 ; \
     set-hook -g alert-bell[5682] \"set-option -wF @kovan-rang '#{e|+:0#{@kovan-rang},1}'\"",
    ";",
];

/// Behind OWN_SERVER, when a person has said `kovan settings clipboard use`. What a program copies goes into a buffer then, and its pane
/// counts it: `@kovan-copied`, and `@kovan-copied-as` is the name of that buffer. `@kovan-copies` counts for all panes together, so that a
/// view can tell whether another one has copied in the same moment. See `copies.rs`.
///
/// That needs `set-clipboard on`, and with it tmux answers a program that asks what the clipboard holds: it gives it the newest buffer,
/// which is what a program in another pane has copied, over ssh one on another computer. So `get-clipboard off` goes first, and nothing is
/// switched on where that does not stand: tmux 3.4 answers as well and has no such option.
const OWN_COPIES: [&str; 5] = [
    "if-shell",
    "-F",
    "#{==:#{server_sessions},0}",
    "set-option -sq get-clipboard off ; \
     if-shell -F '#{==:#{get-clipboard},off}' { \
     set-option -s set-clipboard on ; \
     set-option -s @kovan-copies 0 ; \
     set-hook -g pane-set-clipboard[5682] \"set-option -pF @kovan-copied '#{e|+:0#{@kovan-copied},1}' ; \
     set-option -pF @kovan-copied-as '#{buffer_name}' ; \
     set-option -sF @kovan-copies '#{e|+:0#{@kovan-copies},1}'\" }",
    ";",
];

/// The same for a server that KOVAN has not begun, which it does not change: a person types this into a shell there. The first line fails
/// where tmux does not know `get-clipboard`, and the second one is not run then.
fn copies_by_hand() -> String {
    let step = |from: &str, to: &str| {
        let (_, rest) = OWN_COPIES[3].split_once(from).unwrap_or_default();
        rest.split_once(to).unwrap_or_default().0.trim()
    };
    let options = step("{ ", "set-hook").trim_end_matches([' ', ';']);
    let hook = step("pane-set-clipboard[5682]", " }");
    format!(
        "  tmux set-option -s get-clipboard off \\; {} && \\\n  tmux set-hook -g 'pane-set-clipboard[5682]' {hook}",
        options.replace(" ; ", " \\; ")
    )
}

/// The variables with which a program can give a KOVAN of its own its places. `check-up --json` names them, so that it can look before it
/// relies on them: an older KOVAN would go to the user's places without a word.
pub(crate) const PLACES: [&str; 2] = ["KOVAN_STATE_HOME", "KOVAN_SERVER_SOCKET"];

/// Where the server stands that KOVAN begins and calls its own: `-L kovan`, or the socket that a program names for a KOVAN of its own.
/// A wrong value goes no further, for the next place is the user's own server.
fn own_socket() -> io::Result<Vec<String>> {
    let Some(given) = env::var_os("KOVAN_SERVER_SOCKET") else {
        return Ok(vec!["-L".into(), "kovan".into()]);
    };
    let path = given
        .to_str()
        .filter(|path| std::path::Path::new(path).is_absolute())
        .ok_or_else(|| {
            io::Error::other("KOVAN_SERVER_SOCKET has to be an absolute path (or unset it)")
        })?;
    validate_socket(path).map_err(|e| io::Error::other(format!("KOVAN_SERVER_SOCKET: {e}")))?;
    Ok(vec!["-S".into(), path.into()])
}

/// Whether a server at this place is one of KOVAN's own: by its name, or because it stands where KOVAN_SERVER_SOCKET says. On a Mac one
/// place can be written in two ways, /tmp is a link there.
fn is_own(socket: &std::path::Path) -> bool {
    let real = |path: &std::path::Path| {
        let folder = path.parent()?.canonicalize().ok()?;
        Some(folder.join(path.file_name()?))
    };
    socket.file_name() == Some("kovan".as_ref())
        || own_socket().is_ok_and(|own| {
            own[0] == "-S" && real(own[1].as_ref()).is_some_and(|own| Some(own) == real(socket))
        })
}

/// What goes before the first session of a server that KOVAN begins. One that runs already is not changed.
fn own_server() -> Vec<&'static str> {
    let mut words = OWN_SERVER.to_vec();
    if settings::read().in_effect(settings::Switch::Clipboard) {
        words.extend(OWN_COPIES);
    }
    words
}

fn failure_message(args: &[&str], stderr: &str) -> String {
    // What goes before a new session is no news when that one was refused.
    let from = args.iter().position(|word| *word == "new-session");
    let mut words = args[from.unwrap_or(0)..].iter().copied();
    let operation = loop {
        match words.next() {
            Some("-f") => {
                words.next(); // configuration file
            }
            Some(flag) if flag.starts_with('-') => continue,
            Some(command) => break command,
            None => break "command",
        }
    };
    let mut text = format!("tmux {operation} failed; check session, target and socket");
    let detail: String = stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control() && !invisible_format(*c))
        .take(120)
        .collect();
    if !detail.is_empty() {
        text.push_str(&format!(" (tmux: {detail})"));
    }
    text
}

/// What tmux has printed, or why there is nothing.
fn answered(args: &[&str], good: bool, data: &[u8], message: &str) -> io::Result<String> {
    if good {
        return Ok(String::from_utf8_lossy(data).into_owned());
    }
    let discover = args.starts_with(&["-N", "list-sessions"])
        || launch::asks_sharing(args)
        || args == home::desk::ATTACHED;
    if discover
        && (message.starts_with("no server running on ")
            || (message.starts_with("error connecting to ")
                && message.trim_end().ends_with("(No such file or directory)")))
    {
        return Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "no active server",
        ));
    }
    Err(io::Error::other(failure_message(args, message)))
}

/// Bidirectional overrides and zero-width characters can hide or reorder text.
fn invisible_format(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

// Pane options survive respawn. Older sidebars have no process stamp, so
// check their launch words, including the original window after a move.
macro_rules! sidebar_mark {
    () => {
        "#{&&:#{@kovan-sidebar},#{?@kovan-sidebar-pid,#{==:#{@kovan-sidebar-pid},#{pane_pid}},#{m:* sidebar *:*,#{pane_start_command}}}}"
    };
}
pub(super) use sidebar_mark;

fn sidebar_stamp(id: &str) -> [&str; 11] {
    [
        "set-option",
        "-pFt",
        id,
        "@kovan-sidebar-pid",
        "#{pane_pid}",
        ";",
        "set-option",
        "-pt",
        id,
        "@kovan-sidebar",
        "1",
    ]
}

// A respawn keeps the old pane options. Stamp the new process before
// reporting success, without waiting for the child to run its first query.
fn refresh_sidebar_command(target: &str, program: &str, win: &str) -> String {
    let target = tmux_quote(target);
    format!(
        "respawn-pane -k -t {target} {program} sidebar {} --keep-width ; \
         set-option -pFt {target} @kovan-sidebar-pid '#{{pane_pid}}' ; display-message -p replaced",
        tmux_quote(win)
    )
}

impl Mux {
    /// The short-lived tmux client behind every query.
    fn client(&self, args: &[&str]) -> Command {
        let mut command = Command::new(crate::core_path());
        command
            .arg("-u")
            .args(&self.socket)
            .args(crate::of_a_session::without(args));
        // A detached client with a named socket must not inherit another pane.
        // Without a socket option the client stays pane-local: tmux finds its
        // server through TMUX and its current client through TMUX_PANE. The
        // sidebar's closing hint is sent without -c and relies on that (#41).
        if !self.socket.is_empty() {
            command.env_remove("TMUX").env_remove("TMUX_PANE");
        }
        // A server stands in the folder in which it was begun for as long as it runs. When that one has been deleted, tmux finds the
        // folder of no new pane. So it begins in one that stays, where the folder of its first pane is named.
        if args.contains(&"new-session") && args.contains(&"-c") && self.known_everywhere() {
            command.current_dir("/");
        }
        // tmux gives a new pane the PATH of a caller that is not attached, also where `-E` keeps the rest of its surroundings away.
        if args.contains(&"new-session") && args.contains(&"-E") {
            command.env_remove("PATH");
        }
        command
    }
    /// Whether the socket is the same one from every folder.
    fn known_everywhere(&self) -> bool {
        let root = env::var_os("TMUX_TMPDIR").unwrap_or_default();
        match &self.socket[..] {
            [flag, path] if flag == "-S" => path.starts_with('/'),
            _ => root.is_empty() || std::path::Path::new(&root).is_absolute(),
        }
    }
    fn query(&self, args: &[&str]) -> io::Result<String> {
        self.query_with_timeout(args, patience())
    }
    /// One question. A reading that tmux did not fill in to its end is taken again, see `whole`.
    fn query_with_timeout(&self, args: &[&str], timeout: Duration) -> io::Result<String> {
        let trimmed = |reply: &str| reply.trim_end_matches('\n').to_owned();
        let Some(question) = whole::marked(args) else {
            return self.query_once(args, timeout).map(|reply| trimmed(&reply));
        };
        let end = std::time::Instant::now() + timeout;
        let rest = || end.saturating_duration_since(std::time::Instant::now());
        let mut args = args.to_vec();
        args[question.at] = &question.format;
        for _ in 0..whole::TRIES {
            let reply = self.query_once(&args, rest())?;
            if let Some(answer) = question.answer(&reply) {
                return Ok(answer);
            }
            thread::sleep(whole::PAUSE.min(rest()));
        }
        Err(whole::unanswered())
    }
    /// The answer as tmux wrote it, with its line ends. Without a program for it where that can be done, see `wire`.
    fn query_once(&self, args: &[&str], timeout: Duration) -> io::Result<String> {
        let start = std::time::Instant::now();
        if timeout.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }

        if leaves_something(args) {
            ASKED.store(true, Ordering::Relaxed);
        }
        if let Some(reply) = wire::ask(&self.socket, args, None, timeout.min(patience()))? {
            let message = String::from_utf8_lossy(&reply.err);
            return answered(args, reply.code == 0, &reply.out, &message);
        }
        // Not before the server was asked: this looks at the disk, and a view asks some questions for each key.
        if !crate::core_path().is_file() {
            return Err(crate::companion::missing());
        }
        let limit = timeout.min(patience());
        let late = || {
            io::Error::new(
                io::ErrorKind::TimedOut,
                "the tmux server did not answer in time",
            )
        };
        let mut command = self.client(args);
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let diagnostics = child.stderr.take().map(|mut pipe| {
            aside(move || {
                let mut data = String::new();
                let _ = (&mut pipe).take(8192).read_to_string(&mut data);
                // Drain the rest so a long diagnostic cannot end the client on a closed pipe.
                let _ = io::copy(&mut pipe, &mut io::sink());
                data
            })
        });
        let mut pipe = child.stdout.take().unwrap();
        let reader = aside(move || {
            let mut bytes = Vec::new();
            pipe.read_to_end(&mut bytes).map(|_| bytes)
        });
        let Some(status) = child.wait_timeout(limit.saturating_sub(start.elapsed()))? else {
            // Only reap the short-lived client we launched.
            let _ = child.kill();
            let _ = child.wait();
            return Err(late());
        };
        let left = || limit.saturating_sub(start.elapsed()).max(BEHIND);
        let data = reader.recv_timeout(left()).map_err(|_| late())??;
        let message = diagnostics
            .and_then(|reader| reader.recv_timeout(left()).ok())
            .unwrap_or_default();
        answered(args, status.success(), &data, &message)
    }

    fn window(&self) -> io::Result<String> {
        let mut args = vec!["display-message", "-p"];
        if let Some(anchor) = self.anchor.as_deref() {
            args.extend(["-t", anchor]);
        }
        args.push("#{session_id}:#{window_id}");
        let id = self.query(&args)?;
        let (session, window) = id
            .split_once(':')
            .ok_or_else(|| io::Error::other("no tmux window found"))?;
        if !valid_id(session, '$') || !valid_id(window, '@') {
            return Err(io::Error::other("invalid session or window ID"));
        }
        if let Some((origin, _)) = self.anchor.as_deref().and_then(|s| s.split_once(':')) {
            if session != origin {
                return Err(io::Error::other("session changed"));
            }
        }
        Ok(id)
    }

    fn inventory(&self, window: &str) -> io::Result<String> {
        self.query(&[
            "list-panes",
            "-t",
            window,
            "-F",
            concat!(
                "#{pane_id} #{pane_active} #{pane_dead} #{?",
                sidebar_mark!(),
                ",1,0} #{pane_in_mode}"
            ),
        ])
    }

    /// The look of a session that KOVAN has made: its own last row, the mouse, and the colours of the focus. The same for
    /// `kovan start` and `kovan launch`.
    fn dress(&self, sid: &str, marker: &str) -> io::Result<()> {
        // One command for all of them: thirteen would be thirteen programs, and a busy computer takes its time for each.
        let windows = format!("{sid}:");
        let mut command = vec![];
        for (key, value) in [
            ("@kovan-session", marker),
            ("mouse", "on"),
            ("status-position", "bottom"),
            ("status-style", "bg=colour234,fg=colour250"),
            (
                "status-left",
                "#[bg=colour220,fg=colour233,bold] KOVAN #[default]  #S  ",
            ),
            ("status-left-length", "36"),
            ("status-right", status_right()),
            ("status-right-length", STATUS_RIGHT_LENGTH),
            ("window-status-current-style", "fg=colour220,bold"),
            ("window-status-current-format", " #I #W "),
            ("window-status-format", " #I #W "),
            ("pane-border-style", "fg=colour238"),
            ("pane-active-border-style", "fg=colour220"),
        ] {
            let inner = key.starts_with("pane-") || key.starts_with("window-");
            if !command.is_empty() {
                command.push(";");
            }
            command.extend([
                "set-option",
                "-t",
                if inner { &windows } else { sid },
                key,
                value,
            ]);
        }
        let install = set_window_hook(sid, WINDOW_HOOK, &window_sidebar()?);
        let lost = workspace::lost(sid);
        if marker == "1" {
            command.extend([
                ";",
                "if-shell",
                "-F",
                "-t",
                &windows,
                NO_WINDOW_HOOK,
                &install,
            ]);
            command.extend([";", "set-option", "-t", sid, workspace::ENDS, "seen"]);
            command.extend([";", "set-hook", "-t", sid, workspace::AT_AN_END, &lost]);
        }
        self.query(&command).map(|_| ())
    }

    /// A session that an older KOVAN made has no sidebar for its new windows, and one whose KOVAN has moved asks a program that is
    /// gone. `kovan start NAME` puts that right. A hook of the person stays as it is, and so does one beside it.
    fn renew_window_sidebar(&self, sid: &str) -> io::Result<()> {
        let sidebar = window_sidebar()?;
        let hooks = self.query(&["show-options", "-A", "-t", sid, "after-new-window"])?;
        if let Some((slot, previous)) = window_hook(&hooks) {
            let check = hook_unchanged(slot, previous);
            let install = set_window_hook(sid, slot, &sidebar);
            self.query(&["if-shell", "-F", "-t", &format!("{sid}:"), &check, &install])?;
        }
        Ok(())
    }

    /// The folder of the locks. Share one kernel lock across copies of the binary. It is released
    /// automatically on exit. Never lock a (possibly replaced) executable.
    fn locks() -> io::Result<std::path::PathBuf> {
        let root = env::var_os("XDG_RUNTIME_DIR")
            .filter(|p| std::path::Path::new(p).is_absolute())
            .map(std::path::PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| std::path::PathBuf::from(p).join(".cache")))
            .ok_or_else(|| io::Error::other("No user runtime directory"))?;
        Ok(root.join("kovan"))
    }

    /// `waits` is called again and again while somebody else has it, with the time since the first try. False: no longer.
    fn lock(
        path: &std::path::Path,
        mut waits: impl FnMut(Duration) -> bool,
    ) -> io::Result<Option<DirLock>> {
        std::fs::create_dir_all(path)?;
        let guard = std::fs::File::open(path)?;
        let start = std::time::Instant::now();
        loop {
            match guard.try_lock() {
                Ok(()) => return Ok(Some(DirLock(guard))),
                Err(std::fs::TryLockError::WouldBlock) if waits(start.elapsed()) => {
                    thread::sleep(Duration::from_millis(20))
                }
                Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
                Err(e) => return Err(io::Error::other(format!("sidebar launch lock: {e}"))),
            }
        }
    }

    fn launch_lock() -> io::Result<DirLock> {
        let limit = patience() + Duration::from_secs(1);
        Self::lock(&Self::locks()?, |time| time < limit)?.ok_or_else(|| {
            io::Error::other(crate::i18n::Msg::LockHeld.text(crate::i18n::Lang::from_env()))
        })
    }

    /// For whoever makes a worktree or takes one away. All files of a repository can take minutes, and nobody else has to
    /// wait for them. Always before the launch lock, never behind it.
    fn worktrees_lock(lang: crate::i18n::Lang) -> io::Result<DirLock> {
        const SOON: Duration = Duration::from_secs(1);
        const LIMIT: Duration = Duration::from_secs(900);
        let mut told = false;
        Self::lock(&Self::locks()?.join("worktrees"), |time| {
            if time > SOON && !std::mem::replace(&mut told, true) {
                eprintln!("{}", crate::i18n::Msg::TreeWaits.text(lang));
            }
            time < LIMIT
        })?
        .ok_or_else(|| io::Error::other(crate::i18n::Msg::TreeWaited.text(lang)))
    }

    fn sole_session(&self, listing: &str) -> io::Result<Self> {
        if !valid_id(listing, '$') {
            return Err(io::Error::other(
                "use -t SESSION or run kovan open inside tmux",
            ));
        }
        Ok(Self {
            socket: self.socket.clone(),
            anchor: Some(format!("{listing}:")),
        })
    }

    fn open(&self) -> io::Result<()> {
        // Keep the session we admitted even if another one takes its place while we wait.
        let pinned;
        let target = if self.anchor.is_none() {
            let listing = if self.socket.is_empty() {
                String::new()
            } else {
                self.query(&["-N", "list-sessions", "-F", "#{session_id}"])?
            };
            pinned = self.sole_session(&listing)?;
            &pinned
        } else {
            self
        };
        let _guard = Self::launch_lock()?;
        target.open_locked()
    }

    fn fit_panel(&self, last_fit: &mut Option<SidebarFit>) -> io::Result<()> {
        let Some(anchor) = self.anchor.as_deref() else {
            return Ok(());
        };
        let data = self.query(&[
            "display-message", "-p", "-t", anchor,
            "#{@kovan-session} #{@kovan-sidebar} #{window_width} #{pane_width} #{window_zoomed_flag} #{window_panes}|#{@kovan-sidebar-width}",
        ])?;
        let (layout, preference) = data.split_once('|').unwrap_or((&data, ""));
        // Never rebalance a user-provided layout or a zoomed window.
        let fields: Vec<_> = layout.split_whitespace().collect();
        if let ["1" | "demo", "1", total, actual, "0", "2"] = fields.as_slice() {
            if let (Ok(cols), Ok(current)) = (total.parse::<u16>(), actual.parse::<u16>()) {
                let preferred = sidebar_preference(preference);
                if let Some(wanted) = sidebar_resize(cols, current, preferred, *last_fit) {
                    self.query(&["resize-pane", "-t", anchor, "-x", &wanted.to_string()])?;
                }
                *last_fit = Some((cols, preferred));
            }
        }
        Ok(())
    }

    /// The width of the window and the one that its session wants, as `fit_panel` remembers them.
    fn fitted(&self) -> Option<SidebarFit> {
        let anchor = self.anchor.as_deref()?;
        let words = "#{window_width} #{@kovan-sidebar-width}";
        let data = self
            .query(&["display-message", "-p", "-t", anchor, words])
            .ok()?;
        let (cols, preference) = data.split_once(' ')?;
        Some((cols.parse().ok()?, sidebar_preference(preference)))
    }

    fn has_sidebar(&self, win: &str) -> io::Result<bool> {
        Ok(self.inventory(win)?.lines().any(|s| {
            matches!(
                s.split_whitespace().collect::<Vec<_>>().as_slice(),
                [_, _, "0", "1", _]
            )
        }))
    }

    /// #72: the launch lock is per client (XDG_RUNTIME_DIR, HOME), so two clients of one
    /// server could both add a sidebar. `add_sidebar` lets the server decide: the check and the
    /// split are one `if-shell -F` command, and tmux runs a client's queued commands in order.
    fn open_locked(&self) -> io::Result<()> {
        let win = self.window()?;
        if self.has_sidebar(&win)? {
            return Ok(());
        }
        self.add_sidebar(&win)
    }

    fn add_sidebar(&self, win: &str) -> io::Result<()> {
        self.split_sidebar(win, &no_sidebar(win)).map(|_| ())
    }

    fn sidebar_program() -> io::Result<String> {
        let path = crate::companion::program()?;
        let exe = path
            .to_str()
            .filter(|exe| journal::printable(exe, 4096))
            .ok_or_else(|| io::Error::other("invalid executable path"))?;
        // An existing server may have inherited a different environment.
        let checkpoints = if workspace::disabled() { "off" } else { "on" };
        let language = crate::i18n::Lang::from_env().code();
        // https://no-color.org: any value but an empty one. The sidebar runs in the server, which may have begun with
        // another setting, so the word always goes along; empty stands for colours.
        let colour = if env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
            " -e NO_COLOR=1"
        } else {
            " -e NO_COLOR="
        };
        Ok(format!(
            "-e KOVAN_CHECKPOINTS={checkpoints} -e KOVAN_LANGUAGE={language}{colour} -- {}",
            tmux_quote(exe)
        ))
    }

    fn split_sidebar(&self, win: &str, condition: &str) -> io::Result<bool> {
        let size = self.query(&[
            "display-message",
            "-p",
            "-t",
            win,
            "#{window_width} #{window_zoomed_flag} #{@kovan-sidebar-width}",
        ])?;
        let mut fields = size.splitn(3, ' ');
        let (Some(width), Some(zoom)) = (fields.next(), fields.next()) else {
            return Err(io::Error::other("missing window size"));
        };
        let preferred = sidebar_preference(fields.next().unwrap_or(""));
        let width = width
            .parse::<u16>()
            .map_err(|_| io::Error::other("invalid window width"))?;
        // -Z zooms even a previously unzoomed window on the bundled tmux.
        let zoom = if zoom == "1" { "Z" } else { "" };
        let panel_width = sidebar_width(width, preferred);
        // Ask tmux to exec directly. Neither the program nor the window goes through a shell.
        let split = format!(
            "split-window -bfhdP{zoom} -l {panel_width} -F '#{{pane_id}}' -t {} {} sidebar {}",
            tmux_quote(win),
            Self::sidebar_program()?,
            tmux_quote(win)
        );
        let side = self.query(&["if-shell", "-F", "-t", win, condition, &split])?;
        if side.is_empty() {
            // Another opener's sidebar is in this window: confirm it, briefly, as it marks itself.
            for _ in 0..50 {
                if self.has_sidebar(win)? {
                    return Ok(false);
                }
                thread::sleep(Duration::from_millis(20));
            }
            return Err(io::Error::other(
                "no sidebar appeared in this window; retry kovan open",
            ));
        }
        if !valid_id(&side, '%') {
            return Err(io::Error::other("expected sidebar pane ID"));
        }
        let side = format!("{win}.{side}");
        self.query(&sidebar_stamp(&side))?;
        // Retain the user's global policy for every other pane.
        self.query(&["set-option", "-p", "-t", &side, "remain-on-exit", "off"])?;
        Ok(true)
    }
}

/// A linked window has one set of panes. Never change it through a session
/// that happens to own another link to somebody else's window.
struct SidebarWindow<'a> {
    session: &'a str,
    allowed: bool,
    enabled: bool,
}

enum Refresh {
    Replaced,
    HasKeys,
    Left,
}

impl Mux {
    fn open_all(&self) -> io::Result<()> {
        let _guard = Self::launch_lock()?;
        let selected = self.anchor.as_deref().and_then(|s| s.strip_suffix(':'));
        let inventory = self.query(&[
            "-N", "list-windows", "-a", "-F",
            "#{session_id} #{window_id} #{?#{==:#{@kovan-session},1},yes,no} #{?#{==:#{@kovan-window-sidebar},off},off,on}",
        ])?;
        let mut windows = std::collections::BTreeMap::new();
        for line in inventory.lines() {
            let fields: Vec<_> = line.split(' ').collect();
            let [sid, wid, managed, enabled] = fields[..] else {
                return Err(io::Error::other("invalid window list"));
            };
            if !valid_id(sid, '$') || !valid_id(wid, '@') {
                return Err(io::Error::other("invalid tmux window"));
            }
            let window = windows.entry(wid).or_insert(SidebarWindow {
                session: sid,
                allowed: true,
                enabled: true,
            });
            window.allowed &= managed == "yes" && selected.is_none_or(|s| s == sid);
            window.enabled &= enabled == "on";
        }
        let (mut replaced, mut opened, mut left, mut keys) = (0, 0, 0, 0);
        for (wid, window) in windows {
            if !window.allowed {
                continue;
            }
            let win = format!("{}:{wid}", window.session);
            // Filter out working panes on the server. Never read their command lines.
            let panes = self.query(&[
                "list-panes", "-t", &win, "-F",
                "#{?#{&&:#{==:#{@kovan-sidebar},1},#{&&:#{==:#{pane_dead},0},#{m:* sidebar *:*,#{pane_start_command}}}},#{pane_id} #{pane_pid} #{pane_start_command},}",
            ])?;
            let mut sides = panes.lines().filter(|s| !s.is_empty());
            if let Some(side) = sides.next() {
                // More than one marker is ambiguous. Never guess which process to replace.
                let result = if sides.next().is_none() {
                    self.refresh_sidebar(&win, side)?
                } else {
                    Refresh::Left
                };
                match result {
                    Refresh::Replaced => replaced += 1,
                    Refresh::HasKeys => {
                        keys += 1;
                        left += 1;
                    }
                    Refresh::Left => left += 1,
                }
            } else if window.enabled && self.split_sidebar(&win, &format!(
                "#{{&&:#{{==:#{{@kovan-session}},1}},#{{&&:#{{!=:#{{@kovan-window-sidebar}},off}},{}}}}}",
                no_sidebar(&win)
            ))? {
                opened += 1;
            } else {
                left += 1;
            }
        }
        match crate::i18n::Lang::from_env() {
            crate::i18n::Lang::En => {
                println!("Replaced {replaced}, opened {opened}, left {left}.");
                match keys {
                    0 => (),
                    1 => println!("1 has the keys. Leave it and run this again."),
                    _ => println!("{keys} have the keys. Leave them and run this again."),
                }
            }
            crate::i18n::Lang::Tr => {
                println!("Yenilenen: {replaced}, açılan: {opened}, değişmeyen: {left}.");
                if keys > 0 {
                    println!("{keys} kenar çubuğunda klavye odağı var. Odağı başka bir panele taşıyıp yeniden deneyin.");
                }
            }
        }
        Ok(())
    }

    fn refresh_sidebar(&self, win: &str, side: &str) -> io::Result<Refresh> {
        let mut fields = side.splitn(3, ' ');
        let (Some(pane), Some(pid), Some(command)) = (fields.next(), fields.next(), fields.next())
        else {
            return Ok(Refresh::Left);
        };
        let Ok(pid) = pid.parse::<u32>() else {
            return Ok(Refresh::Left);
        };
        let Some(origin) = sidebar_origin(command, win) else {
            return Ok(Refresh::Left);
        };
        if !valid_id(pane, '%') || !other_program(pid, origin) {
            return Ok(Refresh::Left);
        }
        // Respawn in place: the pane, its width and the active selection survive.
        // Recheck the pane and its original process in the same tmux command.
        let target = format!("{win}.{pane}");
        let same = format!(
            "#{{==:#{{session_id}}:#{{window_id}}.#{{pane_id}}:#{{pane_pid}}:#{{pane_dead}}:#{{@kovan-session}}:#{{@kovan-sidebar}},{target}:{pid}:0:1:1}}"
        );
        // A client can have this window open through any of its links.
        // Check at respawn time, without reading the contents of a search.
        let free = "#{||:#{==:#{pane_active},0},#{==:#{window_active_clients},0}}";
        let condition = format!("#{{&&:{same},{free}}}");
        // Keep the numeric %pane out of display-message's time format.
        let skipped = format!("if-shell -F -t '{target}' '{same}' 'display-message -p keys'");
        let replace = refresh_sidebar_command(&target, &Self::sidebar_program()?, win);
        let answer = self.query(&[
            "if-shell", "-F", "-t", &target, &condition, &replace, &skipped,
        ])?;
        Ok(match answer.as_str() {
            "replaced" => Refresh::Replaced,
            "keys" => Refresh::HasKeys,
            _ => Refresh::Left,
        })
    }
}

/// A pane option survives respawn, so the marker alone is not proof.
/// tmux quotes the dollar sign of the original numeric session ID.
fn sidebar_origin<'a>(command: &'a str, win: &str) -> Option<&'a str> {
    let command = command.strip_suffix(" --keep-width").unwrap_or(command);
    let (exe, origin) = command.rsplit_once(" sidebar ")?;
    // pane_current_command truncates a path at the first blank. Only use
    // the complete launch command, never a substring from a shell command.
    let path = match exe.as_bytes().first() {
        Some(b'"' | b'\'') if exe.len() > 1 && exe.ends_with(&exe[..1]) => {
            let inner = &exe[1..exe.len() - 1];
            if inner.contains(&exe[..1]) {
                return None;
            }
            inner
        }
        Some(b'/') if !exe.contains(' ') => exe,
        _ => return None,
    };
    let origin = origin.trim_matches(['"', '\'']);
    let (session, window) = origin.split_once(':')?;
    (path.starts_with('/')
        && path.ends_with("/kovan")
        && valid_id(session, '$')
        && win.split_once(':')?.1 == window)
        .then_some(origin)
}

// tmux remembers the launch even after exec. Check the running image too.
// A different program named kovan called with these very words is outside
// what we guard against.
#[cfg(target_os = "linux")]
fn other_program(pid: u32, origin: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    let exe = format!("/proc/{pid}/exe");
    let Ok(running) = std::fs::metadata(&exe) else {
        return false;
    };
    // An update may put a new file at the very same path.
    let identity = |m: &std::fs::Metadata| (m.dev(), m.ino());
    if !std::fs::metadata("/proc/self/exe").is_ok_and(|m| identity(&m) != identity(&running)) {
        return false;
    }
    if !std::fs::read_link(&exe)
        .is_ok_and(|p| p.ends_with("kovan") || p.ends_with("kovan (deleted)"))
    {
        return false;
    }
    // Only inspect a marked candidate. A missing or truncated argument list
    // cannot authorize a respawn. Never put its contents in diagnostics.
    let Ok(file) = std::fs::File::open(format!("/proc/{pid}/cmdline")) else {
        return false;
    };
    let mut bytes = Vec::new();
    if file.take(8192).read_to_end(&mut bytes).is_err() || bytes.len() == 8192 {
        return false;
    }
    sidebar_arguments(&bytes, origin)
        && std::fs::metadata(exe).is_ok_and(|m| identity(&m) == identity(&running))
}

#[cfg(target_os = "linux")]
fn sidebar_arguments(bytes: &[u8], origin: &str) -> bool {
    let mut words = bytes.split(|&byte| byte == 0);
    words.next().is_some_and(|exe| exe.ends_with(b"/kovan"))
        && words.next() == Some(b"sidebar")
        && words.next() == Some(origin.as_bytes())
        && matches!(
            words.collect::<Vec<_>>().as_slice(),
            [b""] | [b"--keep-width", b""]
        )
}

#[cfg(target_os = "macos")]
fn other_program(pid: u32, _origin: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    let Ok(ours) = env::current_exe().and_then(std::fs::metadata) else {
        return false;
    };
    let Some(running) = running_image(pid) else {
        return false;
    };
    running != (ours.dev() as u32, ours.ino()) && running_image(pid) == Some(running)
}

/// proc_pidpath identifies the program, but stat on that path would see
/// a replacement. Ask for the vnode of the mapped executable instead.
#[cfg(target_os = "macos")]
fn running_image(pid: i32) -> Option<(u32, u64)> {
    // Darwin sys/proc_info.h: proc_regionwithpathinfo. libc provides the
    // vnode half. Keep the unused fixed-width proc_regioninfo fields opaque.
    #[repr(C)]
    struct Region {
        protection: u32,
        attributes: [u32; 3],
        offset: u64,
        statistics: [u32; 14],
        address: u64,
        size: u64,
        vnode: libc::vnode_info_path,
    }
    const _: () = assert!(std::mem::offset_of!(Region, vnode) == 96);
    const PROC_PIDREGIONPATHINFO: i32 = 8;
    let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: pass the writable buffer's exact size and check the returned byte count.
    let size = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
    let path = path.get(..usize::try_from(size).ok()?)?;
    if !path.ends_with(b"/kovan") {
        return None;
    }
    // Skip the unmapped guard at the bottom of the address space. Do
    // not search arbitrary libraries for an executable-looking name.
    let mut cursor = 0;
    for _ in 0..32 {
        // SAFETY: Region and its vnode consist solely of integer fields.
        let mut region: Region = unsafe { std::mem::zeroed() };
        let bytes = std::mem::size_of::<Region>() as i32;
        // SAFETY: proc_pidinfo writes at most bytes into the live Region.
        let read = unsafe {
            libc::proc_pidinfo(
                pid,
                PROC_PIDREGIONPATHINFO,
                cursor,
                (&raw mut region).cast(),
                bytes,
            )
        };
        if read != bytes || region.address < cursor || region.size == 0 {
            return None;
        }
        if region.protection & libc::VM_PROT_EXECUTE as u32 != 0 {
            let stat = region.vnode.vip_vi.vi_stat;
            let mapped = region.vnode.vip_path.as_flattened();
            let end = mapped.iter().position(|&c| c == 0)?;
            let same_path = mapped[..end]
                .iter()
                .map(|&c| c as u8)
                .eq(path.iter().copied());
            return (same_path && stat.vst_dev != 0 && stat.vst_ino != 0)
                .then_some((stat.vst_dev, stat.vst_ino));
        }
        cursor = region.address.checked_add(region.size)?;
    }
    None
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn other_program(_: u32, _: &str) -> bool {
    false
}

/// The `if-shell -F` condition: true for a window with no live sidebar pane. A live pane
/// marked @kovan-sidebar counts, and so does one started as `kovan sidebar WIN` for this window
/// (#72: an opener's pane counts before it is marked). A dead pane kept on screen does not.
fn no_sidebar(win: &str) -> String {
    let started = format!(
        "#{{||:#{{m:* sidebar {win},#{{pane_start_command}}}},#{{m:* sidebar ?{win}?,#{{pane_start_command}}}}}}"
    );
    let mark = sidebar_mark!();
    format!("#{{==:#{{P:#{{?pane_dead,,#{{?{mark},x,}}#{{?{started},x,}}}}}},}}")
}

/// One word for tmux's command parser: single quotes, an apostrophe as '"'"'.
fn tmux_quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\"'\"'"))
}

// Session membership is resolved on each scan. All free-text values are
// stripped of record separators by tmux before crossing the process boundary.
// The separator is a tab: tmux 3.4 and 3.5 write any other control character as
// a backslash and three digits, and a title can hold those four letters itself.
const PANE_FORMAT:&str = concat!(
    "#{session_id}\t#{window_id}\t#{pane_id}\t#{pane_pid}\t#{pane_output_generation}:#{pane_width}:#{pane_height}\t#{pane_active}\t#{window_active}\t",
    // A sidebar has its mark a moment after it was made. Until then it is known by its command, as in `no_sidebar`.
    "#{pane_dead}\t#{?#{||:", sidebar_mark!(), ",#{||:#{m:* sidebar #{session_id}:#{window_id},#{pane_start_command}},#{m:* sidebar ?#{session_id}:#{window_id}?,#{pane_start_command}}}},1,0}\t",
    "#{pane_in_mode}\t#{window_index}\t",
    "#{s/[\x01-\x1f\x7f]/ /:window_name}\t#{s/[\x01-\x1f\x7f]/ /:pane_current_command}\t",
    "#{s/[\x01-\x1f\x7f]/ /:@kovan-report}\t#{?@kovan-ending,1,0}\t#{?@kovan-sample,1,0}\t",
    "#{s/[\x01-\x1f\x7f]/ /:@kovan-task}\t#{s/[\x01-\x1f\x7f]/ /:@kovan-lane}\t",
    "#{s/[\x01-\x1f\x7f]/ /:@kovan-agent}\t#{s/[\x01-\x1f\x7f]/ /:@kovan-name}\t#{s/[\x01-\x1f\x7f]/ /:pane_title}\t#{s/[\x01-\x1f\x7f]/ /:session_name}\t#{s/[\x01-\x1f\x7f]/ /:socket_path}\t",
    // OSC 9;4 progress bar as tmux holds it. Optional: last, and absent in older rows.
    "#{pane_pb_state}:#{pane_pb_progress}\t",
    "#{s/[\x01-\x1f\x7f]/ /:@kovan-report-owner}"
);
struct Entry<'a> {
    session_name: &'a str,
    socket_path: &'a str,
    session: &'a str,
    window: &'a str,
    id: &'a str,
    pid: u32,
    generation: &'a str,
    active: bool,
    dead: bool,
    in_mode: bool,
    index: &'a str,
    window_name: &'a str,
    unique_window_name: bool,
    command: &'a str,
    label: &'a str,
    title: &'a str,
    report: &'a str,
    sample: bool,
    task: &'a str,
    lane: &'a str,
    /// `pane_pb_state:pane_pb_progress`, or empty when the row carries none.
    progress: &'a str,
}

/// What a row of tmux and the process say about the program, before anybody looks at its screen.
struct Known<'a> {
    /// A fresh report from the pane: the agent and its state.
    event: Option<(&'a str, &'a str)>,
    agent: Option<&'a str>,
}

impl<'a> Known<'a> {
    fn of(entry: &Entry<'a>, sampled_at: u64) -> Self {
        let event = lifecycle::fresh(entry.report, sampled_at);
        let agent = event
            .map(|(kind, _)| kind)
            .or_else(|| detect::canonical_agent(entry.command))
            .or_else(|| detect::launcher::identify(entry.pid, entry.command));
        Self { event, agent }
    }

    /// The state in a report that says the agent rests or has ended its work. It speaks for the agent and knows nothing of its box, in which a
    /// line can stand that nobody has sent. So the screen is asked for that, also behind the mode in which somebody looks back.
    fn rests(&self, entry: &Entry<'_>) -> Option<&'a str> {
        self.event
            .map(|(_, state)| state)
            .filter(|state| matches!(*state, "idle" | "done") && !entry.sample)
    }

    /// The screen on which the state depends. None: something else decides.
    fn screen(&self, entry: &Entry<'_>) -> Option<screens::Wanted> {
        let decided = entry.in_mode || self.event.is_some();
        if entry.dead || decided && self.rests(entry).is_none() {
            return None;
        }
        self.agent.map(|agent| screens::Wanted {
            target: format!("{}:{}.{}", entry.session, entry.window, entry.id),
            styled: agent == "claude",
        })
    }
}

fn parse_inventory(raw: &str) -> io::Result<Vec<Entry<'_>>> {
    Ok(parse_rows(raw, false)?
        .into_iter()
        .map(|(_, entry)| entry)
        .collect())
}

// A multi-session scan carries a machine metadata prefix on each row.
// Check name uniqueness across the full scan, before any filtering.
fn parse_rows(raw: &str, machine: bool) -> io::Result<Vec<(&str, Entry<'_>)>> {
    let mut entries = Vec::new();
    let mut found = None;
    let mut windows = std::collections::HashMap::new();
    for line in raw.lines() {
        let (prefix, line) = if machine {
            line.split_once('\t')
                .ok_or_else(|| io::Error::other("missing machine prefix"))?
        } else {
            ("", line)
        };
        let mut fields: Vec<_> = line.split('\t').collect();
        let owner = if fields.len() == 25 {
            fields.pop().unwrap_or_default()
        } else {
            ""
        };
        let progress = if fields.len() == 24 {
            fields.pop().unwrap_or_default()
        } else {
            ""
        };
        let &[session, window, id, pid, generation, active, current, dead, sidebar, mode, index, window_name, cmd, report, ending, sample, task, lane, agent, label, title, session_name, socket_path] =
            fields.as_slice()
        else {
            return Err(io::Error::other("invalid tmux inventory fields"));
        };
        if !valid_id(id, '%')
            || !valid_id(window, '@')
            || !valid_id(session, '$')
            || (!machine && found.is_some_and(|s| s != session))
            || index.parse::<u32>().is_err()
            || ![active, current, dead, sidebar]
                .iter()
                .all(|v| matches!(*v, "0" | "1"))
        {
            return Err(io::Error::other("invalid tmux inventory header"));
        }
        found = Some(session);
        if ending == "1" {
            // Server-wide readers can still inventory the other sessions.
            if machine {
                continue;
            }
            return Err(io::ErrorKind::Interrupted.into());
        }
        // Count distinct windows, not panes, before excluding sidebars.
        let unique = windows
            .entry((socket_path, session, window_name))
            .or_insert(Some(window));
        if *unique != Some(window) {
            *unique = None;
        }
        if sidebar == "1" {
            continue;
        }
        entries.push((
            prefix,
            Entry {
                session_name,
                socket_path,
                session,
                window,
                id,
                pid: pid.parse().unwrap_or(0),
                generation,
                active: active == "1" && current == "1",
                dead: dead == "1",
                in_mode: mode != "0",
                index,
                window_name,
                unique_window_name: false,
                command: if agent.is_empty() { cmd } else { agent },
                label,
                title,
                report: lifecycle::current_report(report, owner, pid.parse().unwrap_or(0)),
                sample: sample == "1",
                task,
                lane,
                progress,
            },
        ));
    }
    for (_, e) in &mut entries {
        e.unique_window_name = windows[&(e.socket_path, e.session, e.window_name)].is_some();
    }
    Ok(entries)
}

/// -t SESSION names an EXISTING session, which may have been made outside KOVAN ("studio room").
/// Lookup accepts any name tmux can hold (no control or bidi characters, no ':' or '.', which
/// tmux reserves for targets); the stricter session_name rule stays for names KOVAN creates (#51).
fn lookup_name(name: &str) -> io::Result<()> {
    if name.is_empty()
        || name.chars().count() > 1024
        || name.contains([':', '.'])
        || inbox::clean(name) != name
    {
        return Err(io::Error::other("invalid target session name"));
    }
    Ok(())
}

/// The session id for an exact name in a "#{session_id} <name>" listing. tmux shows control
/// characters as spaces there, so two sessions may read alike: then the name is ambiguous.
fn resolve_sid<'a>(listing: &'a str, name: &str) -> io::Result<&'a str> {
    let mut found = listing
        .lines()
        .filter_map(|l| l.split_once(' '))
        .filter(|(id, n)| valid_id(id, '$') && *n == name)
        .map(|(id, _)| id);
    match (found.next(), found.next()) {
        (Some(id), None) => Ok(id),
        (Some(_), Some(_)) => Err(io::Error::other("target session name is ambiguous")),
        (None, _) => Err(io::Error::other("target session not found")),
    }
}

pub(crate) fn session_name(name: &str) -> io::Result<()> {
    if !(1..=48).contains(&name.len())
        || name.starts_with('-')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    {
        return Err(io::Error::other(
            "choose a 1–48 character session name with letters, digits, - or _",
        ));
    }
    Ok(())
}

impl Mux {
    fn session_rows(&self) -> io::Result<String> {
        self.session_rows_with_timeout(patience())
    }
    fn session_rows_with_timeout(&self, timeout: Duration) -> io::Result<String> {
        let mut args = vec!["list-panes", "-s", "-F", PANE_FORMAT];
        if let Some(id) = self.anchor.as_deref() {
            args.extend(["-t", id]);
        }
        self.query_with_timeout(&args, timeout)
    }

    fn list(&self) -> io::Result<Vec<Pane>> {
        let raw = self.session_rows()?;
        let mut rows = Vec::new();
        let sampled_at = lifecycle::now();
        let feed = home::activity::Feed::load();
        for entry in parse_inventory(&raw)? {
            rows.push(self.classify_entry(&entry, sampled_at, SCREEN, &feed));
        }
        Ok(rows)
    }
    fn classify_entry(
        &self,
        entry: &Entry<'_>,
        sampled_at: u64,
        timeout: Duration,
        feed: &home::activity::Feed,
    ) -> Pane {
        let known = Known::of(entry, sampled_at);
        self.classify(entry, &known, feed, || {
            let one = known.screen(entry)?;
            let styled: &[&str] = if one.styled { &["-e"] } else { &[] };
            let ask = [&["capture-pane", "-p"], styled, &["-t", &one.target]].concat();
            self.query_with_timeout(&ask, timeout).ok()
        })
    }

    /// `screen` is asked only when the state depends on it and this process does not know it from a moment ago.
    fn classify(
        &self,
        entry: &Entry<'_>,
        known: &Known<'_>,
        feed: &home::activity::Feed,
        screen: impl FnOnce() -> Option<String>,
    ) -> Pane {
        let &Known { event, agent } = known;
        let kind = if agent.is_some() {
            Kind::Agent
        } else if detect::terminal_command(entry.command) {
            Kind::Terminal
        } else {
            Kind::Unknown
        };
        let name = if !entry.label.is_empty() {
            entry.label.to_owned()
        } else if let Some(agent) = agent {
            format!("{agent} {}", entry.id)
        } else {
            format!(
                "{} {}",
                if entry.command.is_empty() {
                    "shell"
                } else {
                    entry.command
                },
                entry.id
            )
        };
        // Every arm names its read outcome, so a new arm cannot default to `Ok` (#65).
        // Only the two arms of an agent capture a screen to classify it.
        let mut draft = false;
        let (state, detail, read_status) = if entry.dead {
            ("down".into(), "pane process exited".into(), ReadStatus::Ok)
        } else if let Some((_, "waiting")) = event {
            (
                "working".into(),
                "pane_report_waiting".into(),
                ReadStatus::Ok,
            )
        } else if let Some((_, "paused")) = event {
            (
                "blocked".into(),
                "pane_report_paused".into(),
                ReadStatus::Ok,
            )
        } else if let (Some(reported), Some(kind)) = (known.rests(entry), agent) {
            let ((state, detail, waits), read_status) = cache::detect(self, entry, kind, screen);
            // Without the screen nobody has seen the box, and whoever reads a list and sends must not take the report for it.
            if detail == "composer_has_text" || read_status == ReadStatus::Unavailable {
                draft = waits;
                (state, detail, read_status)
            } else {
                (reported.to_owned(), "pane_report".into(), read_status)
            }
        } else if let Some((_, state)) = event {
            (
                state.to_owned(),
                if entry.sample {
                    "local_demo"
                } else {
                    "pane_report"
                }
                .to_owned(),
                ReadStatus::Ok,
            )
        } else if entry.in_mode {
            ("unknown".into(), "pane in mode".into(), ReadStatus::Ok)
        } else if let Some(kind) = agent {
            let ((state, detail, waits), read_status) = cache::detect(self, entry, kind, screen);
            draft = waits;
            (state, detail, read_status)
        } else if kind == Kind::Terminal {
            ("unknown".into(), "terminal process".into(), ReadStatus::Ok)
        } else {
            (
                "unknown".into(),
                "unrecognized process".into(),
                ReadStatus::Ok,
            )
        };
        let activity = feed.reading_for(entry, &state, &detail, read_status);
        let state = activity.effective().to_owned();
        Pane {
            attention: sidebar::snapshot_attention(
                home::activity::label(&state, activity.work_mode),
                entry.active,
                agent.is_some(),
            ),
            activity,
            id: entry.id.to_owned(),
            task: entry.task.to_owned(),
            lane: entry.lane.to_owned(),
            name,
            named: !entry.label.is_empty(),
            pid: entry.pid,
            agent: agent.map(str::to_owned),
            kind,
            draft: draft && state == "unknown",
            state,
            detail,
            report: (!entry.report.is_empty()).then(|| entry.report.to_owned()),
            read_status,
            active: entry.active,
            window: format!("{} {}", entry.index, entry.window_name),
        }
    }

    fn focus(&self, id: &str) -> io::Result<()> {
        let raw = self.session_rows()?;
        let entry = parse_inventory(&raw)?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| io::Error::other("pane no longer available"))?;
        let win = format!("{}:{}", entry.session, entry.window);
        let target = format!("{win}.{}", entry.id);
        self.query(&[
            "select-pane",
            "-t",
            &target,
            ";",
            "select-window",
            "-t",
            &win,
        ])?;
        Ok(())
    }

    fn next(&self) -> io::Result<()> {
        // Keep the identity from the scan that supplied the state. A new scan
        // by pane ID alone would accept another program after a respawn.
        let raw = self.session_rows()?;
        let panes = parse_inventory(&raw)?;
        let now = lifecycle::now();
        let feed = home::activity::Feed::load();
        let start = panes.iter().position(|p| p.active).map_or(0, |n| n + 1);
        let mut done = None;
        for p in panes.iter().cycle().skip(start).take(panes.len()) {
            if p.active || p.dead || p.pid == 0 {
                continue;
            }
            match self.classify_entry(p, now, SCREEN, &feed).state.as_str() {
                "blocked" => return self.select_next(p),
                "done" if done.is_none() => done = Some(p),
                _ => {}
            }
        }
        if let Some(p) = done {
            return self.select_next(p);
        }
        println!("No other pane needs attention.");
        Ok(())
    }

    fn select_next(&self, pane: &Entry<'_>) -> io::Result<()> {
        let win = format!("{}:{}", pane.session, pane.window);
        let target = format!("{win}.{}", pane.id);
        let select = format!(
            "select-pane -t '{target}' ; select-window -t '{win}' ; display-message -p selected"
        );
        let result = self.query(&[
            "if-shell",
            "-F",
            "-t",
            &target,
            &same_pane(&target, pane.pid),
            &select,
        ])?;
        if result != "selected" {
            return Err(io::Error::other("pane changed; try again"));
        }
        Ok(())
    }

    fn start(self, name: &str, detach: bool, demo: bool) -> io::Result<()> {
        self.start_after(name, detach, demo, false)
    }

    /// `asked`: the person has answered about a kept layout. The others are still to be named.
    fn start_after(mut self, name: &str, detach: bool, demo: bool, asked: bool) -> io::Result<()> {
        session_name(name)?;
        if env::var_os("TMUX").is_some() && self.socket.is_empty() {
            return Err(io::Error::other(
                "already inside tmux; use kovan open in this window",
            ));
        }
        if !detach && (!io::stdout().is_terminal() || !io::stdin().is_terminal()) {
            return Err(io::Error::other(
                "start requires a terminal; use start --detach for headless use",
            ));
        }
        let given = self.socket.clone();
        let managed = given.is_empty();
        if managed {
            self.socket = if demo {
                vec!["-L".into(), "kovan-demo".into()]
            } else {
                own_socket()?
            };
        }
        let lock = Self::launch_lock()?;
        let session = format!("={name}");
        let (cols, lines) = crossterm::terminal::size().unwrap_or((120, 32));
        let (width, height) = (cols.max(20).to_string(), lines.max(8).to_string());
        let path = crate::companion::program()?;
        let executable = path
            .to_str()
            .ok_or_else(|| io::Error::other("invalid path"))?;
        let folder = here().map(|way| literal(&way));
        let mut create = Vec::new();
        if managed {
            create.extend(own_server());
        }
        create.extend([
            "new-session",
            "-d",
            "-s",
            name,
            "-n",
            if demo { "design" } else { "work" },
            "-x",
            &width,
            "-y",
            &height,
            "-P",
            "-F",
            "#{session_id}",
        ]);
        if let Some(folder) = &folder {
            create.extend(["-c", folder]);
        }
        if demo {
            create.extend([executable, "sample", "0"]);
        }
        let created = self.query(&create);
        let marker = if demo { "demo" } else { "1" };
        let resumed = created.is_err();
        let sid = match created {
            Ok(sid) if valid_id(&sid, '$') => {
                self.dress(&sid, marker)?;
                if demo {
                    for (num, title) in [("1", "tests"), ("2", "docs")] {
                        self.query(&[
                            "new-window",
                            "-d",
                            "-t",
                            &format!("{sid}:"),
                            "-n",
                            title,
                            executable,
                            "sample",
                            num,
                        ])?;
                    }
                }
                sid
            }
            Err(e) => {
                let record = self
                    .query(&[
                        "display-message",
                        "-p",
                        "-t",
                        &format!("{session}:"),
                        "#{session_id} #{@kovan-session} #{session_name}",
                    ])
                    .map_err(|_| e)?;
                let parts: Vec<_> = record.splitn(3, ' ').collect();
                if parts.len() != 3
                    || parts[1] != marker
                    || parts[2] != name
                    || !valid_id(parts[0], '$')
                {
                    return Err(io::Error::other(
                        "name already in use by an unmanaged session",
                    ));
                }
                parts[0].to_owned()
            }
            _ => return Err(io::Error::other("could not identify new tmux session")),
        };
        self.anchor = Some(format!("{sid}:"));
        // #12: on the first session of a new server, name the checkpoints earlier servers of
        // this socket left, on stderr and once: at once when detached, otherwise when the
        // client returns, because the attached screen would cover an earlier copy.
        let mut earlier = None;
        if asked {
            earlier = workspace::Instance::of(&self, &sid);
        } else if !resumed && !demo {
            let first_session = self
                .query(&["list-sessions", "-F", "#{session_id}"])
                .is_ok_and(|ids| ids.lines().count() == 1);
            if first_session {
                earlier = workspace::Instance::of(&self, &sid);
            }
        }
        // Read in both cases: this reading is also where old checkpoints are pruned.
        let hint = earlier
            .as_ref()
            .map(workspace::Instance::hint)
            .unwrap_or_default();
        if detach {
            for line in &hint {
                eprintln!("{line}");
            }
        }
        if let Some(server) = earlier.as_ref().filter(|_| !asked && !detach) {
            if let Some(kept) = server.kept(name) {
                // The session is made again after the answer. Somebody may think about it for an hour: nobody waits for that.
                server.step_back(&sid)?;
                drop(lock);
                self.anchor = None;
                match kept.ask()? {
                    workspace::Answer::Leave => {
                        return Err(io::Error::other("nothing was started"));
                    }
                    workspace::Answer::Empty => {}
                    workspace::Answer::Back => {
                        if !kept.bring_back(&self, managed)? {
                            return Ok(());
                        }
                    }
                }
                self.socket = given;
                return self.start_after(name, detach, demo, true);
            }
        }
        if resumed {
            // Leave a status line the user has edited alone. The text and its
            // length are two settings and are judged one at a time.
            let shown = |key: &str| self.query(&["show-options", "-v", "-t", &sid, key]);
            let length = shown("status-right-length").unwrap_or_default();
            let ours = length == STATUS_RIGHT_LENGTH_BEFORE_HINT;
            // A length the user chose is kept. The hint is added only if it fits there.
            let room = STATUS_RIGHT_LENGTH.parse::<u32>().unwrap_or(u32::MAX);
            let fits = ours || length.parse::<u32>().is_ok_and(|cells| cells >= room);
            // Both sides are trimmed: the stored text ends in a space, and whether
            // `query` keeps trailing spaces must not decide the upgrade (#140 defect 8).
            let own = |value: &str| {
                STATUS_RIGHT_BEFORE
                    .iter()
                    .any(|before| before.trim_end() == value.trim_end())
            };
            if fits && shown("status-right").is_ok_and(|value| own(&value)) {
                let line = status_right();
                self.query(&["set-option", "-t", &sid, "status-right", line])?;
                if ours {
                    self.query(&[
                        "set-option",
                        "-t",
                        &sid,
                        "status-right-length",
                        STATUS_RIGHT_LENGTH,
                    ])?;
                }
            }
            if demo {
                self.query(&["set-option", "-u", "-t", &sid, "@kovan-ending"])?;
            } else if self.renew_window_sidebar(&sid).is_err() {
                use crate::i18n::Lang;
                eprintln!("{}", match Lang::from_env() {
                    Lang::En => "kovan: could not renew the sidebar hook. Use kovan open in new windows.",
                    Lang::Tr => "kovan: kenar çubuğu kancası yenilenemedi. Yeni pencerelerde kovan open komutunu kullanın.",
                });
            }
            let raw = self.session_rows()?;
            let live = parse_inventory(&raw)?;
            if demo {
                let panels = self.query(&[
                    "list-panes",
                    "-s",
                    "-t",
                    &format!("{sid}:"),
                    "-F",
                    concat!(
                        "#{window_id} #{?",
                        sidebar_mark!(),
                        ",1,0} #{pane_dead} #{window_panes}"
                    ),
                ])?;
                let mut orphans = panels
                    .lines()
                    .filter_map(|row| row.strip_suffix(" 1 0 1"))
                    .filter(|w| valid_id(w, '@'));
                let examples = self.examples(&sid)?;
                for n in 0..lifecycle::EXAMPLES.len() {
                    if examples.iter().any(|(_, index)| *index == n) {
                        continue;
                    }
                    let number = n.to_string();
                    let title = ["design", "tests", "docs"][n];
                    if let Some(win) = orphans.next() {
                        self.query(&[
                            "split-window",
                            "-hd",
                            "-t",
                            &format!("{sid}:{win}"),
                            executable,
                            "sample",
                            &number,
                        ])?;
                    } else {
                        self.query(&[
                            "new-window",
                            "-d",
                            "-t",
                            &format!("{sid}:"),
                            "-n",
                            title,
                            executable,
                            "sample",
                            &number,
                        ])?;
                    }
                }
            } else if !live.iter().any(|row| !row.dead) {
                self.query(&["split-window", "-h", "-t", &format!("{sid}:")])?;
            }
        }
        if demo {
            self.check_demo(&sid)?;
            let windows = self.query(&["list-windows", "-t", &sid, "-F", "#{window_id}"])?;
            for win in windows.lines().filter(|s| valid_id(s, '@')) {
                self.anchor = Some(format!("{sid}:{win}"));
                self.open_locked()?;
            }
        } else {
            self.open_locked()?;
        }
        drop(lock);
        if detach {
            println!("KOVAN session {name} ready");
            return Ok(());
        }
        let result = Command::new(crate::core_path())
            .args(&self.socket)
            .args(["attach-session", "-t", &sid])
            .env_remove("TMUX")
            .env_remove("TMUX_PANE")
            .status();
        // #12: the attached screen would have covered the hint, so it is shown here, once, and
        // read again: its ages are current and a checkpoint recovered meanwhile is not named.
        if let Some(instance) = &earlier {
            for line in instance.hint() {
                eprintln!("{line}");
            }
        }
        if !result?.success() {
            return Err(io::Error::other("could not attach tmux session"));
        }
        Ok(())
    }
}

/// Flags that contradict `-t SESSION` for the command that follows it.
fn targeted_option_conflict(rest: &[String]) -> Option<&'static str> {
    match rest.split_first() {
        Some((command, flags)) if command == "inbox" && flags.iter().any(|f| f == "--all") => {
            Some("choose either -t SESSION or --all")
        }
        _ => None,
    }
}

fn validate_socket(raw: &str) -> io::Result<()> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let socket = std::path::Path::new(raw);
    let uid = rustix::process::geteuid().as_raw();
    if !socket.is_absolute() || raw.chars().any(char::is_control) {
        return Err(io::Error::other("expected an absolute local socket path"));
    }
    let parent = std::fs::metadata(
        socket
            .parent()
            .ok_or_else(|| io::Error::other("missing socket directory"))?,
    )?;
    if parent.uid() != uid || parent.mode() & 0o022 != 0 {
        return Err(io::Error::other(
            "use a socket in your own directory without group or other write access",
        ));
    }
    match std::fs::symlink_metadata(socket) {
        Ok(m) if m.file_type().is_socket() && m.uid() == uid => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        _ => Err(io::Error::other("expected a socket owned by this user")),
    }
}

/// The machine desk's right pane before a terminal is chosen, in the desk's language (#175).
fn machine_welcome(lang: crate::i18n::Lang) -> &'static str {
    crate::i18n::Msg::Welcome.text(lang)
}

fn same_pane(target: &str, pid: u32) -> String {
    format!("#{{==:#{{session_id}}:#{{window_id}}.#{{pane_id}}:#{{pane_pid}}:#{{pane_dead}},{target}:{pid}:0}}")
}

fn read_screen(input: impl Read) -> io::Result<String> {
    const LIMIT: usize = 1 << 20;
    let mut bytes = Vec::new();
    input.take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err(io::Error::other("screen exceeds 1 MiB"));
    }
    String::from_utf8(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "stream did not contain valid UTF-8",
        )
    })
}

pub fn run() -> io::Result<()> {
    let mut args = Vec::new();
    for arg in env::args_os().skip(1) {
        let Some(arg) = arg.to_str() else {
            eprintln!("kovan: arguments must be UTF-8");
            std::process::exit(2);
        };
        args.push(arg.to_owned());
    }
    // Only this exact route checks its installed grant before validating
    // the granted socket. Every other command keeps the normal preflight.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if let [flag, path, verb, format, tail @ ..] = args.as_slice() {
        if flag == "-S" && verb == "operator-site-list" && format == "--json" {
            let rest = tail.iter().map(String::as_str).collect::<Vec<_>>();
            return wire::site::list(std::path::Path::new(path), &rest);
        }
    }
    let mut args = args.into_iter().peekable();
    let mut mux = Mux {
        socket: Vec::new(),
        anchor: None,
    };
    if matches!(args.peek().map(String::as_str), Some("-L" | "-S")) {
        mux.socket.push(args.next().unwrap());
        mux.socket.push(
            args.next()
                .ok_or_else(|| io::Error::other("missing socket"))?,
        );
    } else {
        mux.anchor = env::var("TMUX_PANE").ok().filter(|s| valid_id(s, '%'));
    }
    if let [flag, path] = mux.socket.as_slice() {
        if flag == "-S" {
            // A missing path may be the first start or an offline history lookup.
            // Existing endpoints must already be local sockets owned by the caller.
            validate_socket(path)?;
        }
    }
    // Before the first question: with -t the session is looked up ahead of the command.
    let mut words: Vec<_> = args.clone().collect();
    if words.first().is_some_and(|word| word == "-t") {
        words.drain(..words.len().min(2));
    }
    let person = io::stderr().is_terminal();
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    if words == ["open", "--all"] && mux.socket.is_empty() && env::var_os("TMUX").is_none() {
        mux.socket = own_socket()?;
    }
    MAKES.store(makes(&words), Ordering::Relaxed);
    if may_wait(&words, person) {
        PATIENCE.store(LONGER, Ordering::Relaxed);
    }
    if args.peek().map(String::as_str) == Some("-t") {
        args.next();
        let name = args
            .next()
            .ok_or_else(|| io::Error::other("missing target session"))?;
        if !matches!(
            args.peek().map(String::as_str),
            Some(
                "list"
                    | "preview"
                    | "open"
                    | "next"
                    | "desk"
                    | "board"
                    | "task"
                    | "lane"
                    | "wait"
                    | "inbox"
                    | "handoff"
                    | "accept"
                    | "cancel"
                    | "restore"
                    | "save-workspace"
                    | "history"
            )
        ) {
            return Err(io::Error::other("this command does not take -t SESSION"));
        }
        // An argument conflict needs no server: report it before any lookup (#77).
        let rest = args.clone().collect::<Vec<_>>();
        if let Some(conflict) = targeted_option_conflict(&rest) {
            return Err(io::Error::other(conflict));
        }
        lookup_name(&name)?;
        // Exact command help is local, even when the selected server is offline.
        let help_only =
            matches!(rest.as_slice(), [_, flag] if matches!(flag.as_str(), "--help" | "-h"));
        if help_only || args.peek().is_some_and(|v| v == "wait" || v == "history") {
            mux.anchor = Some(format!("={name}:"));
        } else {
            let listing = mux.query(&[
                "list-sessions",
                "-F",
                "#{session_id} #{s/[\x01-\x1f\x7f]/ /:session_name}",
            ])?;
            let sid = resolve_sid(&listing, &name)?;
            mux.anchor = Some(format!("{sid}:"));
        }
    }
    let args: Vec<_> = args.collect();
    let opts: Vec<_> = args.iter().map(String::as_str).collect();
    match opts.as_slice() {
        ["doctor" | "check-up", flags @ ..] => crate::doctor::run(flags)?,
        // `COMMAND --help` prints that command's usage and exits 0 (#68). It never
        // reaches an arm that would treat `--help` as a name, host or URL.
        [command, "--help" | "-h"] if !OWN_HELP.contains(command) => match command_help(command) {
            Some(text) => println!("{text}"),
            None => return Err(io::Error::other(help(crate::i18n::Lang::from_env()))),
        },
        [] if mux.anchor.is_some() => mux.open()?,
        [] if mux.socket.is_empty() => home::open(mux)?,
        ["home"] => home::open(mux)?,
        // Also inside tmux: `launch` starts on KOVAN's own server and says itself when it needs a terminal outside.
        ["launch", agent, dir, rest @ ..] if mux.socket.is_empty() => {
            let status = launch::run(agent, dir, rest)?;
            if status != 0 {
                std::process::exit(i32::from(status));
            }
        }
        // It asks no server. An anchor can only be the pane that it was typed in: -t does not take this command.
        ["modules", "--json"] if mux.socket.is_empty() => crate::modules::run()?,
        ["modules", action @ ("add" | "on" | "off" | "forget"), args @ ..]
            if mux.socket.is_empty() =>
        {
            if !crate::modules::edit(action, args)? {
                std::process::exit(2);
            }
        }
        ["modules", "count", name, rest @ .., "--json"]
            if mux.socket.is_empty() && matches!(rest, [] | ["--as", _]) =>
        {
            let status = crate::modules::count(name, rest.get(1).copied())?;
            if status != 0 {
                std::process::exit(i32::from(status));
            }
        }
        ["modules", word @ ("questions" | "turns" | "recent"), name, rest @ .., "--json"]
            if mux.socket.is_empty() =>
        {
            let kind = crate::modules::summary_of(word).ok_or(io::ErrorKind::InvalidInput)?;
            let status = crate::modules::summary(kind, name, rest)?;
            if status != 0 {
                std::process::exit(i32::from(status));
            }
        }
        ["settings", rest @ ..] if mux.socket.is_empty() => settings::run(rest)?,
        ["language", rest @ ..] if mux.socket.is_empty() => settings::language::run(rest)?,
        ["worktrees", rest @ ..] if mux.socket.is_empty() => {
            let status = worktrees::run(rest)?;
            if status != 0 {
                std::process::exit(i32::from(status));
            }
        }
        // Not in the help and not in the pages before it is whole.
        ["update", rest @ ..] if mux.socket.is_empty() => update::run(rest)?,
        ["checkpoints", flags @ ..] if mux.socket.is_empty() => workspace::checkpoints(flags)?,
        ["checkpoints"] => workspace::saved(&mux)?,
        ["save-workspace", name] => workspace::save(&mux, name)?,
        ["recover-workspace", name, session] => workspace::recover(&mux, name, session)?,
        ["recover-workspace", name, session, "--json"] => {
            workspace::recover_data(&mux, name, session)?;
        }
        ["kept", "--json"] => workspace::kept_data(&mux)?,
        ["desk", "--machines", file] if mux.socket.is_empty() && mux.anchor.is_none() => {
            machines::run(&mux, "desk", &[file])?
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        ["operator-site-list", ..] => {
            return Err(io::Error::other("site list requires -S PATH and --json"));
        }
        ["machine-welcome"] => {
            println!("{}", machine_welcome(crate::i18n::Lang::from_env()));
            loop {
                thread::park();
            }
        }
        ["desk", "--machines", file, "--mesh"] if mux.socket.is_empty() && mux.anchor.is_none() => {
            machines::run(&mux, "desk", &[file, "--mesh"])?
        }
        [op @ ("flow" | "machine-flow" | "roster" | "machines" | "transfer"
        | "machine-inventory" | "operator-inventory" | "machine-receive" | "machine-join"
        | "internal-machines"), rest @ ..] => machines::run(&mux, op, rest)?,
        ["desk"] => home::desk::open(mux, None, home::desk::Mode::Monitor)?,
        ["desk", "--clients"] => home::desk::clients(&mux)?,
        ["desk", "--interactive"] => home::desk::open(mux, None, home::desk::Mode::Personal)?,
        ["desk", "--interactive", "--groups", path] => {
            home::desk::open(mux, Some(path), home::desk::Mode::Personal)?
        }
        ["desk", "--operator", "--groups", path]
            if mux.socket.first().is_some_and(|s| s == "-S") =>
        {
            home::desk::open(mux, Some(path), home::desk::Mode::Operator)?
        }
        ["desk", "--groups", path, "--monitor"]
            if mux.socket.first().is_some_and(|s| s == "-S") =>
        {
            home::desk::monitor(mux, path)?
        }
        ["desk", "--groups", path] => home::desk::open(mux, Some(path), home::desk::Mode::Monitor)?,
        ["internal-rail", source, file, view] => home::desk::rail(mux, source, file, view)?,
        ["internal-terminal", dest] => home::desk::terminal(&mux, dest)?,
        ["internal-program", "ssh"] => {
            machines::ssh_config()?;
            crate::tools::tell("ssh")?;
        }
        ["home", "--groups", path] => home::grouped(mux, path, false)?,
        ["home", "--groups", path, "--json"] => home::grouped(mux, path, true)?,
        [] | ["start"] => mux.start("main", false, false)?,
        ["start", "--detach"] => mux.start("main", true, false)?,
        ["start", "--detach", name] => mux.start(name, true, false)?,
        ["start", name] => mux.start(name, false, false)?,
        ["demo", "--help" | "-h"] => {
            println!("kovan demo [--detach]    Start three local examples")
        }
        ["demo"] => mux.start("demo", false, true)?,
        ["demo", "--detach"] => mux.start("demo", true, true)?,
        ["sample", n] => mux.sample(n.parse().map_err(|_| io::Error::other("invalid sample"))?)?,
        ["report", "clear"] => mux.report("", "clear")?,
        ["report", agent, state] => mux.report(agent, state)?,
        ["hook", rest @ ..] => hook::run(&mux, rest)?,
        ["board"] => mux.board(false)?,
        ["board", "--print"] => mux.board(true)?,
        ["task", "--clear", id] => mux.clear_task(id)?,
        ["task", id, text] => mux.task(id, text)?,
        ["lane", id, lane] => mux.lane(id, lane)?,
        ["review", rest @ ..] => crate::review::run(rest)?,
        ["browse"] => crate::extras::browse(None)?,
        ["browse", url] => crate::extras::browse(Some(url))?,
        ["remote", "--print", host] => crate::extras::remote(host, "main", true)?,
        ["remote", "--print", host, name] => crate::extras::remote(host, name, true)?,
        ["remote", host] => crate::extras::remote(host, "main", false)?,
        ["remote", host, name] => crate::extras::remote(host, name, false)?,
        ["wait", rest @ ..] => {
            let status = wait::run(&mux, rest)?;
            if status != 0 {
                std::process::exit(i32::from(status));
            }
        }
        ["fleet", rest @ ..] => fleet::run(rest)?,
        ["inbox", rest @ ..] => inbox::run(&mux, rest)?,
        [action @ ("handoff" | "accept" | "cancel" | "restore" | "history"), rest @ ..] => {
            journal::run(&mux, action, rest)?
        }
        ["next"] => mux.next()?,
        ["-h" | "--help" | "help"] => println!("{}", help(crate::i18n::Lang::from_env())),
        ["--version" | "-V"] => println!(
            "{}",
            version_line(
                env!("CARGO_PKG_VERSION"),
                option_env!("KOVAN_BUILD_REVISION"),
                option_env!("KOVAN_BUILD_ID"),
            )
        ),
        ["classify", "--agent", agent, "--question"] => question::classify(agent)?,
        ["classify", "--agent", agent] | ["classify", "--agent", agent, "--title", _] => {
            let screen = read_screen(io::stdin().lock())?;
            let (state, detail) =
                detect::classify(agent, &screen, opts.get(4).copied().unwrap_or_default());
            let mut said = serde_json::json!({"state":state,"detail":detail});
            let title = opts.get(4).copied().unwrap_or_default();
            if detect::rests_with_draft(agent, &screen, title, "") {
                said["draft"] = true.into();
            }
            println!("{said}");
        }
        ["observe", provider @ ("claude" | "codex")] if mux.socket.is_empty() => {
            crate::observe::run(provider, crate::observe::Mode::Legacy)?
        }
        ["observe", "--catalog"] if mux.socket.is_empty() => crate::observe::catalog(),
        ["observe", "--timeline", source] if mux.socket.is_empty() => {
            crate::observe::run(source, crate::observe::Mode::Timeline)?
        }
        ["observe", "--v2", provider @ ("claude" | "codex")] if mux.socket.is_empty() => {
            crate::observe::run(provider, crate::observe::Mode::Snapshot)?
        }
        ["observe", "--replay", provider @ ("claude" | "codex")] if mux.socket.is_empty() => {
            crate::observe::run(provider, crate::observe::Mode::Replay)?
        }
        ["open"] => mux.open()?,
        ["open", "--all"] => mux.open_all()?,
        ["list"] => println!("{}", serde_json::to_string(&mux.list()?)?),
        ["snapshot", flags @ ..] => snapshot::run(&mux, flags)?,
        ["timeline", args @ ..] => timeline::run(&mux, args)?,
        ["question", args @ ..] => question::run(&mux, args)?,
        ["find", args @ ..] => find::run(&mux, args)?,
        ["name", args @ ..] => name::run(&mux, args)?,
        ["say", args @ ..] => say::run(&mux, args)?,
        [op @ ("machine-begin" | "machine-begun"), args @ ..] => begin::run(mux, op, args)?,
        ["preview", rest @ ..] => preview::run(&mux, rest)?,
        ["sidebar", origin] | ["sidebar", origin, "--keep-width"]
            if mux.anchor.as_deref().is_some_and(|a| valid_id(a, '%')) =>
        {
            let (sid, wid) = origin
                .split_once(':')
                .ok_or_else(|| io::Error::other("use kovan open"))?;
            if !valid_id(sid, '$') || !valid_id(wid, '@') {
                return Err(io::Error::other("invalid sidebar origin"));
            }
            let raw = mux.anchor.clone().unwrap_or_default();
            let full = format!("{origin}.{raw}");
            let id = full.as_str();
            mux.anchor = Some(full.clone());
            if mux.query(&["display-message", "-pt", id, "#{pane_pid}"])?
                != std::process::id().to_string()
            {
                return Err(io::Error::other("use kovan open"));
            }
            mux.query(&sidebar_stamp(id))?;
            let mut last_fit = None;
            if opts.len() == 2 {
                let _ = mux.fit_panel(&mut last_fit);
            } else {
                // The width that was there counts as fitted, so that only a new width of the window or of the setting changes it.
                last_fit = mux.fitted();
            }
            let target = SidebarTarget(Arc::new(Mutex::new(full.clone())));
            let reader = target.clone();
            // #12: keep a private layout checkpoint; a failure never stops the sidebar, which says it.
            let say = |unsaved| sidebar::UNSAVED.store(unsaved, Ordering::Relaxed);
            let mut saves = None;
            let own = workspace::Instance::of(&mux, sid).filter(|_| !workspace::disabled());
            if workspace::disabled() {
                workspace::switched_off(&mux, id);
                if let Some(instance) = workspace::Instance::of(&mux, sid) {
                    workspace::Lonely::new(instance, id).run(target.clone());
                }
            } else if let Some(instance) = own.clone() {
                saves = workspace::AutoCheckpoint::new(instance, wid, id)
                    .run(target.clone(), say)
                    .ok();
                // The thread speaks for itself from here on.
                if saves.is_none() {
                    say(true);
                }
            }
            let exit = sidebar::run(
                move || {
                    if saves.as_ref().is_some_and(|saves| saves.is_lost()) {
                        say(true);
                    }
                    Ok(reader
                        .list()?
                        .into_iter()
                        .map(|p| Row {
                            state: p.word().to_owned(),
                            memory: (p.agent.as_deref() == Some("claude") && p.state != "down")
                                .then(|| detect::memory::of(p.pid))
                                .flatten(),
                            id: p.id,
                            name: p.name,
                            window: p.window,
                            agent: p.agent,
                            detail: p.detail,
                            active: p.active,
                        })
                        .collect())
                },
                |id| target.mux().focus(id),
                || {
                    // The session may have switched windows since the last scan.
                    let rows = mux.query(&[
                        "list-panes",
                        "-t",
                        &target.id(),
                        "-F",
                        concat!("#{pane_id} #{window_active} #{pane_active} #{pane_last} #{pane_dead} #{?", sidebar_mark!(), ",1,0}"),
                    ])?;
                    sidebar::previous(&rows, &raw)
                },
                || {
                    let _ = target.mux().fit_panel(&mut last_fit);
                },
                |wake| crate::watch::start(&raw, wake),
            )?;
            // The pane is about to disappear. Say how to get the sidebar back,
            // but only after a close the user asked for, never when the session ends.
            // No -c: this arm runs only without -L/-S (its anchor is TMUX_PANE), so
            // `Mux::client` keeps TMUX_PANE and tmux shows the message to a client
            // of this pane's own session, not of the most recently used one.
            if exit == sidebar::Exit::Closed {
                // With this one a session whose shells have all ended goes, before its next save would have looked.
                if let Some(mut instance) = own {
                    instance.follow(&target.id());
                    let _ = instance.give_back(wid);
                }
                let hint = closed_hint();
                let _ = mux.query(&["display-message", "-d", "5000", "-t", &target.id(), hint]);
            }
        }
        typed => return Err(not_a_command(typed)),
    }
    Ok(())
}

/// `kovan --version`: the package version, then the 40-hex build revision and an optional deployment
/// build ID (#75) inside one pair of parentheses, so `install.sh` still matches `kovan VERSION (...)`.
/// A value that fails its check is left out rather than printed.
fn version_line(version: &str, revision: Option<&str>, build: Option<&str>) -> String {
    let revision = revision.filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()));
    let build = build.filter(|s| {
        (1..=64).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
    });
    match (revision, build) {
        (None, None) => format!("kovan {version}"),
        (Some(r), None) => format!("kovan {version} ({r})"),
        (Some(r), Some(b)) => format!("kovan {version} ({r}, build {b})"),
        (None, Some(b)) => format!("kovan {version} (build {b})"),
    }
}

#[cfg(test)]
mod tests {
    fn with_server(name: &str, test: impl FnOnce(&dyn Fn(&[&str]) -> String)) {
        use std::os::unix::fs::DirBuilderExt;
        let root = env::temp_dir().join(format!(
            "kv-{name}-{}-{}",
            std::process::id(),
            lifecycle::now()
        ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .unwrap();
        let socket = root.join("s");
        let tmux = |args: &[&str]| {
            let out = Command::new("tmux")
                .env_remove("TMUX")
                .env_remove("TMUX_PANE")
                .env("HOME", &root)
                .arg("-S")
                .arg(&socket)
                .args(["-f", "/dev/null"])
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        };
        test(&tmux);
        tmux(&["kill-session", "-t", "=test"]);
        let _ = std::fs::remove_file(socket);
        let _ = std::fs::remove_dir(root);
    }

    #[test]
    fn refresh_records_the_new_process_before_its_reply() {
        with_server("renew", |tmux| {
            let target = tmux(&[
                "new-session",
                "-dP",
                "-F",
                "#{session_id}:#{window_id}.#{pane_id}",
                "-s",
                "test",
                "sleep 15",
            ]);
            tmux(&sidebar_stamp(&target));
            let pid = || tmux(&["display-message", "-pt", &target, "#{pane_pid}"]);
            let before = pid();
            // A child that does not mark itself exposes the parent's order.
            let win = target.split_once('.').unwrap().0;
            let replace = refresh_sidebar_command(&target, "/bin/sh -c 'exec sleep 15'", win);
            assert_eq!(
                tmux(&["if-shell", "-F", "-t", &target, "1", &replace]),
                "replaced"
            );
            assert_ne!(pid(), before);
            assert_eq!(
                tmux(&["show-options", "-pvt", &target, "@kovan-sidebar-pid"]),
                pid()
            );
        });
    }

    #[test]
    fn respawned_sidebar_becomes_an_ordinary_pane() {
        with_server("side", |tmux| {
            let first = tmux(&[
                "new-session",
                "-dP",
                "-F",
                "#{session_id}:#{window_id}.#{pane_id}",
                "-s",
                "test",
                "sleep 15",
            ]);
            let (win, pane) = first.split_once('.').unwrap();
            tmux(&sidebar_stamp(&first));
            let list = || tmux(&["list-panes", "-t", win, "-F", PANE_FORMAT]);
            let open = || {
                tmux(&[
                    "if-shell",
                    "-F",
                    "-t",
                    win,
                    &no_sidebar(win),
                    "display-message -p open",
                ])
            };
            assert!(parse_inventory(&list()).unwrap().is_empty());
            assert_eq!(open(), "");
            tmux(&["respawn-pane", "-k", "-t", &first, "sleep 15"]);
            assert_eq!(parse_inventory(&list()).unwrap()[0].id, pane);
            assert_eq!(open(), "open");
        });
    }

    #[test]
    fn next_rechecks_the_pane_process_at_selection() {
        with_server("next", |tmux| {
            let first = tmux(&[
                "new-session",
                "-dP",
                "-F",
                "#{session_id}:#{window_id}.#{pane_id} #{pane_pid}",
                "-s",
                "test",
                "sleep 15",
            ]);
            let (target, pid) = first.split_once(' ').unwrap();
            let guard = same_pane(target, pid.parse().unwrap());
            let check = || {
                tmux(&[
                    "if-shell",
                    "-F",
                    "-t",
                    target,
                    &guard,
                    "display-message -p selected",
                ])
            };
            let before = check();
            tmux(&["respawn-pane", "-k", "-t", target, "sleep 15"]);
            let after = check();
            assert_eq!(before, "selected");
            assert!(after.is_empty());
        });
    }

    #[test]
    fn open_keeps_the_only_session_before_waiting() {
        let mux = Mux {
            socket: vec!["-L".into(), "example".into()],
            anchor: None,
        };
        let pinned = mux.sole_session("$7").unwrap();
        assert_eq!(pinned.anchor.as_deref(), Some("$7:"));
        assert_eq!(pinned.socket, mux.socket);
        for listing in ["", "$7\n$8", "main", "$7:"] {
            assert!(mux.sole_session(listing).is_err());
        }
    }

    #[test]
    fn screen_limit_precedes_decoding_a_cut_letter() {
        let mut s = "a".repeat(1 << 20);
        assert_eq!(read_screen(s.as_bytes()).unwrap(), s);
        s.push('ş');
        assert_eq!(
            read_screen(s.as_bytes()).unwrap_err().to_string(),
            "screen exceeds 1 MiB"
        );
        assert_eq!(
            read_screen(&[0xff][..]).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn the_window_hook_takes_its_own_place_and_nobody_elses() {
        // Ask tmux to print the actual command. Its quoting differs from the
        // words that KOVAN passes to set-hook.
        use std::os::unix::fs::DirBuilderExt;
        let root = env::temp_dir().join(format!(
            "kv-hook-{}-{}",
            std::process::id(),
            lifecycle::now()
        ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .unwrap();
        let socket = root.join("s");
        let mut tmux = Command::new("tmux");
        let output = tmux
            .env_remove("TMUX")
            .env_remove("TMUX_PANE")
            .env("HOME", &root)
            .arg("-S")
            .arg(&socket)
            .args(["-f", "/dev/null"])
            .args(["new-session", "-d", "-s", "test", "sleep 15", ";"])
            .args(["set-hook", "-t", "=test:", WINDOW_HOOK])
            .arg(window_sidebar().unwrap())
            .args([";", "show-hooks", "-t", "=test:", "after-new-window"])
            .args([";", "kill-session", "-t", "=test"])
            .output()
            .unwrap();
        let _ = std::fs::remove_file(socket);
        let _ = std::fs::remove_dir(root);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let line = String::from_utf8(output.stdout).unwrap();
        let (slot, ours) = line.trim_end().split_once(' ').unwrap();
        assert_eq!(slot, WINDOW_HOOK);
        assert_eq!(window_hook(line.trim_end()), Some((slot, ours)));
        let first = Some(("after-new-window[5682]", ""));
        assert_eq!(window_hook(""), first);
        assert_eq!(window_hook("after-new-window"), first);
        assert_eq!(
            window_hook("after-new-window[0] display-message mine"),
            None
        );
        let both = format!("after-new-window[0] display-message mine\nafter-new-window[4] {ours}");
        assert_eq!(window_hook(&both), Some(("after-new-window[4]", ours)));
        assert_eq!(
            window_hook("after-new-window[0] display-message \"@kovan-window-sidebar open book\""),
            None
        );
        assert_eq!(window_hook(&format!("after-new-window[0]* {ours}")), None);
        assert_eq!(
            window_hook(&format!(
                "after-new-window[0] {ours} ; display-message mine"
            )),
            None
        );
        let other = if ours.contains("LANGUAGE=en") {
            "tr"
        } else {
            "en"
        };
        let current = crate::i18n::Lang::from_env().code();
        let alternate = ours.replace(&format!("LANGUAGE={current}"), &format!("LANGUAGE={other}"));
        assert_ne!(alternate, ours);
        assert_eq!(
            window_hook(&both.replace(ours, &alternate)),
            Some(("after-new-window[4]", alternate.as_str()))
        );
    }

    #[test]
    fn sidebar_refresh_requires_a_direct_launch_for_the_same_window() {
        let matches = |command| super::sidebar_origin(command, "$3:@7").is_some();
        assert!(matches(r#""/a folder/kovan" sidebar "$3:@7""#));
        assert!(matches(r#"/bin/kovan sidebar "$2:@7" --keep-width"#));
        assert!(!matches(r#"/bin/kovan sidebar "$3:@8""#));
        assert!(!matches(r#"/bin/kovan sidebar "$3:@7" extra"#));
        assert!(!matches(r#"/bin/echo /bin/kovan sidebar "$3:@7""#));
        assert!(!matches(r#"/bin/sh -c "kovan sidebar $3:@7""#));
        assert!(!matches("/bin/cat"));
        assert!(!super::other_program(std::process::id(), "$3:@7"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn sidebar_arguments_match_the_original_window_even_after_a_move() {
        let matches = |bytes| super::sidebar_arguments(bytes, "$2:@7");
        assert!(matches(b"/old copy/kovan\0sidebar\0$2:@7\0"));
        assert!(matches(b"/bin/kovan\0sidebar\0$2:@7\0--keep-width\0"));
        assert!(!matches(b"/bin/kovan\0sidebar\0$3:@7\0"));
        assert!(!matches(b"/bin/kovan\0sidebar\0$2:@7\0extra\0"));
        assert!(!matches(b"/bin/kovan\0sidebar\0$2:@7"));
        assert!(!matches(b"/bin/kovan\0"));
    }

    #[test]
    fn tmux_words_keep_spaces_apostrophes_and_backslashes() {
        // #72 review N2: an install path with an apostrophe worked on main and must still work.
        assert_eq!(
            super::tmux_quote("/opt/my tools/kovan"),
            "'/opt/my tools/kovan'"
        );
        assert_eq!(
            super::tmux_quote("/home/O'Brien/kovan"),
            "'/home/O'\"'\"'Brien/kovan'"
        );
        assert_eq!(super::tmux_quote("a\\b"), "'a\\b'");
        // The predicate names this window, so another pane's "sidebar" argument is not a match.
        let cond = super::no_sidebar("$1:@2");
        assert!(
            cond.contains("* sidebar $1:@2,") && cond.contains("* sidebar ?$1:@2?,"),
            "{cond}"
        );
    }
    #[test]
    fn a_word_in_a_format_stays_that_word() {
        // On the right what tmux reads back as the left one, tried with folders of these names.
        for (word, format) in [
            ("/a/plain", "/a/plain"),
            ("/a/#(touch x)", "/a/##(touch x)"),
            ("/a/#{x}#S", "/a/##{x}##S"),
            ("/a/##(x)", "/a/####(x)"),
            ("/a/#[fg=red]", "/a/#[fg=red]"),
            ("/a/##[x]", "/a/##[x]"),
            ("/a/#[#(touch x)]#", "/a/#[##(touch x)]##"),
            ("/a/ğ#ü", "/a/ğ##ü"),
        ] {
            assert_eq!(super::literal(word), format);
        }
    }
    #[test]
    fn help_lists_the_same_commands_in_both_languages() {
        // #175 item 1: --help in English and Turkish, the command column identical.
        use crate::i18n::Lang;
        let en: Vec<&str> = super::help(Lang::En).lines().collect();
        let tr: Vec<&str> = super::help(Lang::Tr).lines().collect();
        assert_eq!(en.len(), tr.len());
        // Only the description is translated: the two lines share their whole command, so
        // they first differ right after a space.
        let mut described = 0;
        for (e, t) in en.iter().zip(&tr) {
            // `COMMAND --help` takes whole lines: what stood on a second one would be lost there.
            assert!(!e.starts_with("   ") && !t.starts_with("   "), "{e}{t}");
            if !e.trim_start().starts_with("kovan") || e == t {
                continue;
            }
            let same = e.bytes().zip(t.bytes()).take_while(|(x, y)| x == y).count();
            // Back to the last space: a description may share its first letters.
            let cut = e[..same].rfind(' ').map_or(0, |space| space + 1);
            let command = e[..cut].trim();
            assert!(command.starts_with("kovan"), "{e}");
            // The rest is prose: no option or placeholder of the command was translated. It may speak of an option that the command
            // has named before.
            for prose in [&e[cut..], &t[cut..]] {
                assert!(!prose.contains('['), "{prose}");
                let mut options = prose.split_whitespace().filter(|w| w.contains("--"));
                assert!(
                    options.all(|word| command.contains(&format!("[{word}]"))),
                    "{prose}"
                );
            }
            described += 1;
        }
        assert!(
            described > 30,
            "only {described} command lines are in Turkish"
        );
        assert!(tr[0].contains("tmux için yerel ajan kenar çubuğu"));
    }
    #[test]
    fn the_machine_welcome_follows_the_language() {
        // #175: after 12-18 the welcome was English whatever KOVAN_LANGUAGE said.
        use crate::i18n::Lang;
        assert!(super::machine_welcome(Lang::En).starts_with("  KOVAN   /   Machines"));
        assert!(super::machine_welcome(Lang::Tr).starts_with("  KOVAN   /   Makineler"));
        assert!(super::machine_welcome(Lang::Tr).contains("Soldan bir terminal seç."));
        assert_ne!(
            super::machine_welcome(Lang::En),
            super::machine_welcome(Lang::Tr)
        );
    }
    #[test]
    fn version_line_adds_an_optional_build_id_inside_the_parentheses() {
        // #75: installs from the same revision printed identical output; a deployment build ID tells them apart.
        let rev = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(version_line("0.9.0", None, None), "kovan 0.9.0");
        assert_eq!(
            version_line("0.9.0", Some(rev), None),
            format!("kovan 0.9.0 ({rev})")
        );
        assert_eq!(
            version_line("0.9.0", Some(rev), Some("ci-42")),
            format!("kovan 0.9.0 ({rev}, build ci-42)")
        );
        assert_eq!(
            version_line("0.9.0", None, Some("2026.12.19+local")),
            "kovan 0.9.0 (build 2026.12.19+local)"
        );
    }
    #[test]
    fn version_line_drops_an_invalid_revision_or_build_id() {
        let rev = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(version_line("0.9.0", Some("abc"), None), "kovan 0.9.0");
        for bad in [
            "",
            "has space",
            "paren)",
            "x".repeat(65).as_str(),
            "semi;colon",
            "new\nline",
        ] {
            assert_eq!(
                version_line("0.9.0", Some(rev), Some(bad)),
                format!("kovan 0.9.0 ({rev})"),
                "{bad:?}"
            );
        }
        assert_eq!(
            version_line("0.9.0", None, Some(&"x".repeat(64))),
            format!("kovan 0.9.0 (build {})", "x".repeat(64))
        );
    }
    use super::*;
    #[test]
    fn only_a_person_or_a_command_that_makes_something_waits_longer() {
        for person in [true, false] {
            for view in [
                &[][..],
                &["home"],
                &["desk", "--interactive"],
                &["demo"],
                &["board"],
                &["snapshot", "--operator"],
                &["snapshot", "--views"],
                &["preview", "%1", "--json"],
                &["wait", "%1"],
            ] {
                assert!(!may_wait(view, person), "{view:?}");
            }
            for makes in [
                &["start", "x"][..],
                &["task", "%1", "Water"],
                &["accept", "h1"],
            ] {
                assert!(may_wait(makes, person), "{makes:?}");
            }
            for reads in [&["list"][..], &["inbox", "--all"], &["board", "--print"]] {
                assert_eq!(may_wait(reads, person), person, "{reads:?}");
            }
        }
    }
    #[test]
    fn a_question_leaves_nothing_behind() {
        for question in [
            &["display-message", "-p", "#{pid}"][..],
            &["-N", "list-panes", "-a", "-F", "new-session"],
            &["show-options", "-pv", "@kovan-task", ";", "has-session"],
            &["-N", "capture-pane", "-p"],
        ] {
            assert!(!leaves_something(question), "{question:?}");
        }
        for asks in [
            &["new-session", "-d"][..],
            &["-N", "set-option", "-p", "@kovan-task", "x"],
            &["display-message", "-p", "x", ";", "split-window"],
            &["source-file", "-"],
        ] {
            assert!(leaves_something(asks), "{asks:?}");
        }
    }
    #[test]
    fn a_wrong_command_names_itself_and_the_nearest_one() {
        for (typed, near) in [
            ("lunch", Some("launch")),
            ("laucnh", Some("launch")),
            ("stat", Some("start")),
            ("dek", Some("desk")),
            ("inbx", Some("inbox")),
            ("cancle", Some("cancel")),
            ("yes", None),
            ("sidebar", None),
            ("", None),
        ] {
            assert_eq!(nearest(typed), near, "{typed}");
        }
        let said = not_a_command(&["lunch", "claude"]).to_string();
        assert!(
            said.contains("lunch")
                && said.contains("kovan launch")
                && said.contains("kovan --help"),
            "{said}"
        );
        assert!(said.lines().count() <= 3, "{said}");
        // A right command with wrong words shows its own lines.
        let said = not_a_command(&["board", "%1"]).to_string();
        assert!(
            said.contains("kovan board [--print]") && said.lines().count() <= 4,
            "{said}"
        );
        // Nothing that a terminal would obey comes back.
        assert!(!not_a_command(&["\x1b[2J\nx"]).to_string().contains('\x1b'));
    }
    #[test]
    fn command_help_selects_the_lines_of_one_command() {
        let desk = command_help("desk").unwrap();
        assert_eq!(desk.lines().count(), 6, "{desk}");
        assert!(desk.lines().all(|l| l.contains(" desk")), "{desk}");
        assert!(command_help("start")
            .unwrap()
            .contains("kovan start [--detach] [NAME]"));
        assert!(command_help("board")
            .unwrap()
            .contains("kovan board [--print]"));
        assert!(command_help("list").unwrap().contains("[-t SESSION] list"));
        assert!(command_help("save-workspace")
            .unwrap()
            .contains("save-workspace NAME"));
        assert!(command_help("cancel")
            .unwrap()
            .contains("accept ID | cancel ID"));
        assert_eq!(command_help("observe").unwrap().lines().count(), 4);
        assert_eq!(command_help("--version"), None);
        assert_eq!(command_help("nosuch"), None);
    }
    #[test]
    fn the_lines_for_a_server_of_ones_own_are_the_same_step() {
        assert_eq!(
            copies_by_hand(),
            r##"  tmux set-option -s get-clipboard off \; set-option -s set-clipboard on \; set-option -s @kovan-copies 0 && \
  tmux set-hook -g 'pane-set-clipboard[5682]' "set-option -pF @kovan-copied '#{e|+:0#{@kovan-copied},1}' ; set-option -pF @kovan-copied-as '#{buffer_name}' ; set-option -sF @kovan-copies '#{e|+:0#{@kovan-copies},1}'""##
        );
    }
    #[test]
    fn a_tmux_failure_names_the_command_and_its_diagnostic() {
        assert_eq!(
            failure_message(&["-f", "/dev/null", "new-session", "-d"], ""),
            "tmux new-session failed; check session, target and socket"
        );
        assert_eq!(
            failure_message(
                &[&OWN_SERVER[..], &OWN_COPIES, &["new-session", "-d"]].concat(),
                ""
            ),
            "tmux new-session failed; check session, target and socket"
        );
        // #76: a leading global flag was reported as the operation ("tmux -N failed").
        assert_eq!(
            failure_message(&["-N", "list-panes", "-a", "-F", "x"], ""),
            "tmux list-panes failed; check session, target and socket"
        );
        assert_eq!(
            failure_message(
                &["capture-pane", "-p", "-t", "s:1.%2"],
                "can't find pane: %2\nsecond line\n"
            ),
            "tmux capture-pane failed; check session, target and socket (tmux: can't find pane: %2)"
        );
        // Control bytes are dropped and the diagnostic is bounded.
        let long = format!("\x1b[31m{}\n", "x".repeat(500));
        let text = failure_message(&["has-session"], &long);
        assert!(!text.contains('\x1b'));
        let hidden = failure_message(&["has-session"], "can't find \u{202E}session\u{200B}: x");
        assert!(
            hidden.ends_with("(tmux: can't find session: x)"),
            "{hidden}"
        );
        assert!(text.len() < 200, "{text}");
        assert_eq!(
            failure_message(&["-N"], ""),
            "tmux command failed; check session, target and socket"
        );
    }
    #[test]
    fn lookup_accepts_existing_names_that_creation_refuses() {
        for name in [
            "studio room",
            "Ünlü",
            "a+b",
            "dev_2",
            "-x",
            "=x",
            "$1",
            "@a",
            "%9",
            "~a",
            "!b",
            &"x".repeat(1024),
        ] {
            assert!(lookup_name(name).is_ok(), "{name}");
        }
        assert!(session_name("studio room").is_err());
        assert!(session_name("dev_2").is_ok());
        for bad in [
            "",
            "a:b",
            "a.b",
            "a\tb",
            "a\u{1b}b",
            "a\u{202e}b",
            &"x".repeat(1025),
        ] {
            assert!(lookup_name(bad).is_err(), "{bad:?}");
        }
    }
    #[test]
    fn a_target_name_resolves_to_exactly_one_session_id() {
        let listing = "$0 work\n$4 studio room\n$5 $1\n$6 =x\n$7 a b\n$8 a b\n$9 %9\nbad line\n";
        assert_eq!(resolve_sid(listing, "studio room").unwrap(), "$4");
        // A name that looks like an id or a target prefix is still matched as a name.
        assert_eq!(resolve_sid(listing, "$1").unwrap(), "$5");
        assert_eq!(resolve_sid(listing, "=x").unwrap(), "$6");
        assert_eq!(resolve_sid(listing, "%9").unwrap(), "$9");
        // Two sessions that read alike (one had a control character) are ambiguous.
        let err = resolve_sid(listing, "a b").unwrap_err();
        assert_eq!(err.to_string(), "target session name is ambiguous");
        assert_eq!(
            resolve_sid(listing, "studio").unwrap_err().to_string(),
            "target session not found"
        );
    }
    #[test]
    fn only_a_client_with_a_socket_option_drops_its_pane_identity() {
        // #140 review, defect 2. The sidebar's closing hint is sent without -c, so
        // tmux picks the client through TMUX_PANE. A pane-local client must keep it.
        let removed = |mux: &Mux| {
            let command = mux.client(&["display-message", closed_hint()]);
            let mut names: Vec<String> = command
                .get_envs()
                .filter(|(_, value)| value.is_none())
                .map(|(key, _)| key.to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        let pane = Mux {
            socket: Vec::new(),
            anchor: Some("$1:@2.%3".into()),
        };
        assert_eq!(removed(&pane), Vec::<String>::new());
        let named = Mux {
            socket: vec!["-L".into(), "kovan".into()],
            anchor: None,
        };
        assert_eq!(removed(&named), ["TMUX", "TMUX_PANE"]);
    }
    #[test]
    fn only_numeric_tmux_ids() {
        assert!(valid_id("%15", '%'));
        for bad in ["%", "%1\n%10", "@22", "%1.a", "x%2", "%١"] {
            assert!(!valid_id(bad, '%'));
        }
    }

    #[test]
    fn a_divider_drag_lasts_until_the_next_window_resize() {
        let last = Some((183, Some(30)));
        assert_eq!(sidebar_resize(183, 31, Some(30), last), None);
        assert_eq!(sidebar_resize(183, 36, Some(30), last), None);
        assert_eq!(sidebar_resize(184, 31, Some(30), last), Some(30));
        assert_eq!(sidebar_resize(183, 31, Some(32), last), Some(32));
        assert_eq!(sidebar_resize(183, 29, None, None), None);
        assert_eq!(sidebar_resize(183, 30, None, None), Some(26));
        assert_eq!(sidebar_resize(39, 14, Some(30), last), None);
    }

    #[test]
    fn keep_width_remembers_an_unset_preference() {
        let last = Some((120, None));
        assert_eq!(sidebar_resize(120, 36, None, last), None);
        assert_eq!(sidebar_resize(121, 36, None, last), Some(26));
        assert_eq!(sidebar_resize(120, 36, Some(32), last), Some(32));
        assert_eq!(sidebar_resize(120, 36, None, None), Some(26));
    }

    #[test]
    fn preferred_sidebar_leaves_room_for_work() {
        for (cols, value, expected) in [
            (183, "300", 73),
            (183, "65535", 73),
            (183, "65536", 26),
            (183, "11", 26),
            (183, "12", 12),
            (183, "", 26),
            (183, "bad value", 26),
            (70, "30", 28),
            (40, "30", 16),
        ] {
            assert_eq!(sidebar_width(cols, sidebar_preference(value)), expected);
        }
    }

    /// One `list` element for a pane running `command`; `dead` is tmux's `pane_dead` flag.
    fn listed(command: &str, dead: &str) -> serde_json::Value {
        serde_json::to_value(listed_pane(command, dead, "")).unwrap()
    }

    fn listed_pane(command: &str, dead: &str, label: &str) -> Pane {
        // `:` is not a usable socket, so a capture cannot reach a real tmux server.
        let mux = Mux {
            socket: vec!["-S".into(), ":".into()],
            anchor: None,
        };
        let feed = home::activity::Feed::default();
        // PANE_FORMAT order; "-" stands for an empty field.
        let fields: Vec<&str> =
            "$1 @1 %1 0 1:80:24 1 1 DEAD 0 0 0 work CMD - 0 0 - - - - - main /tmp/sock - -"
                .split(' ')
                .map(|field| match field {
                    "-" => "",
                    "DEAD" => dead,
                    "CMD" => command,
                    other => other,
                })
                .collect();
        // The two substituted fields sit where PANE_FORMAT has pane_dead and pane_current_command.
        // (The control-character class of the sanitising substitutions contains the separator.)
        let format = PANE_FORMAT.replace("[\x01-\x1f\x7f]", "");
        let format: Vec<&str> = format.split('\t').collect();
        assert_eq!(format.len(), fields.len());
        assert_eq!(format[7], "#{pane_dead}");
        assert_eq!(format[12], "#{s// /:pane_current_command}");
        let raw = fields.join("\t");
        let mut entry = parse_inventory(&raw).unwrap().remove(0);
        entry.label = label;
        assert_eq!((entry.dead, entry.command), (dead == "1", command));
        mux.classify_entry(&entry, 0, Duration::from_millis(1), &feed)
    }

    #[test]
    fn a_given_name_can_end_in_the_pane_id() {
        for command in ["bash", "codex"] {
            let generated = listed_pane(command, "1", "");
            assert_eq!(home::pretty(&generated), "work");
            for label in ["build-server %1", generated.name.as_str()] {
                let named = listed_pane(command, "1", label);
                assert_eq!(home::pretty(&named), label);
                let json = serde_json::to_value(&named).unwrap();
                assert_eq!(json["name"], label);
                assert!(json.get("named").is_none());
            }
        }
    }

    #[test]
    fn list_reports_a_terminal_kind_for_a_recognised_terminal_pane() {
        // #69: a tool or dashboard pane had no kind in list JSON, only state "unknown".
        for command in ["htop", "bash", "-zsh", "/usr/bin/less", "cat", "k9s", "VIM"] {
            let pane = listed(command, "0");
            assert_eq!(pane["agent"], serde_json::Value::Null);
            assert_eq!(pane["kind"], "terminal", "{command}: {pane}");
            // The six-state contract of wait, inbox and fleet is unchanged.
            assert_eq!(pane["state"], "unknown", "{command}");
            // The detail agrees with the kind: the process was recognised.
            assert_eq!(pane["detail"], "terminal process", "{command}");
            assert_eq!(pane["state_reason"], "terminal process", "{command}");
        }
    }

    #[test]
    fn kind_is_a_recognition_not_an_alias_of_a_missing_agent() {
        // A process that is neither an agent nor a known shell or tool is not called a terminal:
        // an agent behind a wrapper (`node`, `python3`) must not be published as one.
        for command in ["node", "python3", "ssh", "my-agent", "bashful", "htop2", ""] {
            assert!(!detect::terminal_command(command), "{command}");
            let pane = listed(command, "0");
            assert_eq!(pane["agent"], serde_json::Value::Null);
            assert_eq!(pane["kind"], "unknown", "{command}: {pane}");
            assert_eq!(pane["state"], "unknown", "{command}");
            assert_eq!(pane["detail"], "unrecognized process", "{command}");
        }
        // No agent name is also a terminal name, so `agent` always wins.
        for command in ["claude", "codex", "gemini", "cursor-agent", "amp", "pi"] {
            assert!(detect::canonical_agent(command).is_some(), "{command}");
            assert!(!detect::terminal_command(command), "{command}");
        }
        // The three values of the contract, as serialised.
        let kinds = serde_json::to_value([Kind::Agent, Kind::Terminal, Kind::Unknown]).unwrap();
        assert_eq!(kinds, serde_json::json!(["agent", "terminal", "unknown"]));
    }

    #[test]
    fn a_dead_pane_is_down_and_keeps_its_kind() {
        // A dead pane needs no capture: state and detail come from pane_dead alone.
        let agent = listed("codex", "1");
        assert_eq!(agent["agent"], "codex");
        assert_eq!(agent["kind"], "agent", "{agent}");
        assert_eq!(agent["state"], "down", "{agent}");
        assert_eq!(agent["detail"], "pane process exited", "{agent}");
        let tool = listed("htop", "1");
        assert_eq!(tool["agent"], serde_json::Value::Null);
        assert_eq!(tool["kind"], "terminal", "{tool}");
        assert_eq!(tool["state"], "down", "{tool}");
        assert_eq!(tool["detail"], "pane process exited", "{tool}");
        let other = listed("node", "1");
        assert_eq!(other["kind"], "unknown", "{other}");
        assert_eq!(other["state"], "down", "{other}");
        assert_eq!(other["detail"], "pane process exited", "{other}");
    }

    #[test]
    fn every_serialised_pane_carries_kind_in_one_place() {
        // `Pane` is written by `list` and inside `home --groups FILE --json`; nothing in the crate
        // parses it back. The key sits between `agent` and `state`, once.
        let json = serde_json::to_string(&listed("htop", "0")).unwrap();
        assert_eq!(json.matches("\"kind\":").count(), 1, "{json}");
        let pane = serde_json::to_string(&Pane {
            activity: Default::default(),
            attention: false,
            id: "%1".into(),
            name: String::new(),
            named: false,
            pid: 0,
            window: String::new(),
            agent: None,
            kind: Kind::Terminal,
            state: "idle".into(),
            detail: String::new(),
            draft: false,
            active: false,
            task: String::new(),
            lane: String::new(),
            report: None,
            read_status: ReadStatus::Ok,
        })
        .unwrap();
        let order = r#""agent":null,"kind":"terminal","state":"idle""#;
        assert!(pane.contains(order), "{pane}");
    }

    #[test]
    fn pane_json_carries_display_text_only() {
        let dirty = "a\x1b]2;x\u{7}\u{9b}b\u{202e}c";
        let pane = Pane {
            activity: home::activity::Reading::default(),
            attention: false,
            id: "%1".into(),
            name: dirty.into(),
            named: true,
            pid: 0,
            window: dirty.into(),
            agent: Some(dirty.into()),
            kind: Kind::Agent,
            state: "idle".into(),
            detail: dirty.into(),
            draft: false,
            active: false,
            task: dirty.into(),
            lane: dirty.into(),
            report: Some(dirty.into()),
            read_status: ReadStatus::Ok,
        };
        let json = serde_json::to_string(&pane).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        for key in [
            "name", "window", "agent", "detail", "task", "lane", "report",
        ] {
            let text = value[key].as_str().unwrap();
            assert_eq!(text, inbox::clean(dirty), "{key}");
            assert!(
                !text.chars().any(|c| c.is_control() || c == '\u{202e}'),
                "{key}"
            );
        }
        assert_eq!(value["id"], "%1");
        // The read status is internal: `kovan list` JSON is unchanged (#65).
        assert!(value.get("read_status").is_none());
    }
}
