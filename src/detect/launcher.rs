//! Process hints for native Claude and foreground launchers. This is a display hint, never
//! proof of identity. Never read argv, environ, file descriptors or terminals.

fn native_claude(pid: u32, name: &str) -> Option<&'static str> {
    // An arbitrary program named like a version is not sufficient.
    let mut parts = name.split('.');
    for _ in 0..3 {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    if parts.next().is_some() || pid == 0 {
        return None;
    }
    let exe = executable(pid)?;
    (exe.is_absolute() && exe.ends_with(std::path::Path::new("claude/versions").join(name)))
        .then_some("claude")
}

#[cfg(target_os = "linux")]
fn executable(pid: u32) -> Option<std::path::PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
}

#[cfg(target_os = "macos")]
fn executable(pid: u32) -> Option<std::path::PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let mut buf = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the writable buffer lives across this call and its byte length
    // is passed exactly. Use only the returned, bounds-checked path bytes.
    let n = unsafe {
        libc::proc_pidpath(
            pid.try_into().ok()?,
            buf.as_mut_ptr().cast(),
            buf.len() as u32,
        )
    };
    let bytes = buf.get(..usize::try_from(n).ok()?)?;
    Some(std::ffi::OsStr::from_bytes(bytes).into())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn executable(_: u32) -> Option<std::path::PathBuf> {
    None
}

/// Python as tmux names it: `python`, `python3`, `python3.12`, and `python3.13t`, which is the one without a common lock. An agent can be a script behind it.
fn python(name: &str) -> bool {
    let number = |text: &str| text.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    name.strip_prefix("python").is_some_and(|rest| {
        number(rest)
            || rest
                .strip_suffix('t')
                .is_some_and(|rest| !rest.is_empty() && number(rest))
    })
}

pub fn identify(pane_pid: u32, command: &str) -> Option<&'static str> {
    let name = command.rsplit('/').next()?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if pane_pid != 0 && (jobs::supported(name) || python(name) || jobs::shell_executable(pane_pid))
    {
        return jobs::lookup(pane_pid);
    }
    native_claude(pane_pid, name)
}

/// The process a reading of this pane is about: its number and its start, in clock ticks since boot
/// on Linux and in microseconds of the calendar on macOS. The start is for comparing only.
/// A shell outlives the agents started from it, so the pane process alone cannot tell two agents
/// apart. This is the agent when it is found, otherwise the leader of the foreground job.
/// None when the answer is not certain.
pub fn subject(pane_pid: u32) -> Option<(u32, u64)> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    return jobs::subject(pane_pid);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = pane_pid;
        None
    }
}

/// Who is in front in a pane.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Front {
    Agent(&'static str),
    /// A program that shows the terminal of another computer, user or room. An agent can stand behind it, and nobody finds it here.
    Door,
    Other,
}

/// Who is in front in this pane, as a reading of the pane finds an agent. None when that cannot be said now.
pub fn front(pane_pid: u32) -> Option<Front> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    return jobs::front(pane_pid);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = pane_pid;
        None
    }
}

/// The name of this process while it leads the job in front of its terminal and has started nothing into that job. A script, `$(…)` or `(…)`
/// starts its programs into its own job, and tmux calls the whole job by the name of the shell.
pub fn alone(pid: u32, started: u64) -> Option<String> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    return jobs::alone(pid, started);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (pid, started);
        None
    }
}

/// Whether the program of this process is a shell that we know, whatever it calls itself.
pub fn is_shell(pid: u32) -> bool {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    return jobs::shell_executable(pid);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = pid;
        false
    }
}

/// The start of any living process, as `subject` numbers it. It needs no terminal of this server.
pub(super) fn began(pid: u32) -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // Behind the name, which can hold blanks and brackets: the state, and the start as the twentieth word.
        let mut words = stat.rsplit_once(") ")?.1.split_ascii_whitespace();
        let state = words.next()?;
        (!matches!(state, "Z" | "X")).then(|| words.nth(18)?.parse().ok())?
    }
    #[cfg(target_os = "macos")]
    return lifetime(pid)
        .filter(|(state, _)| *state != 5)
        .map(|(_, began)| began);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = pid;
        None
    }
}

/// The files that a process of this person has open for writing. None when the system does not say.
#[cfg(target_os = "linux")]
pub(super) fn written_by(pid: u32) -> Option<Vec<std::path::PathBuf>> {
    use std::os::unix::fs::MetadataExt;
    let mut files = vec![];
    for entry in std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?.flatten() {
        // The entry is a link, and its own letters say how the file is open. One can close meanwhile.
        let writes = entry.metadata().is_ok_and(|link| link.mode() & 0o200 != 0);
        if let Some(file) = writes
            .then(|| std::fs::read_link(entry.path()).ok())
            .flatten()
        {
            files.push(file);
        }
    }
    Some(files)
}

/// The files that a process of this person has open for writing. None when the system does not say.
#[cfg(target_os = "macos")]
pub(super) fn written_by(pid: u32) -> Option<Vec<std::path::PathBuf>> {
    use std::os::unix::ffi::OsStringExt;
    // sys/proc_info.h and sys/fcntl.h
    const PATH_OF_A_FILE: i32 = 2;
    const FWRITE: u32 = 2;
    #[repr(C)]
    struct Open {
        flags: u32,
        status: u32,
        offset: i64,
        kind: i32,
        guard: u32,
        file: libc::vnode_info_path,
    }
    let pid = i32::try_from(pid).ok().filter(|pid| *pid > 0)?;
    let mut table = vec![
        libc::proc_fdinfo {
            proc_fd: 0,
            proc_fdtype: 0
        };
        256
    ];
    let count = loop {
        let size = i32::try_from(std::mem::size_of_val(table.as_slice())).ok()?;
        // SAFETY: the buffer is writable for the call, and its size in bytes is passed exactly.
        let filled = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDLISTFDS,
                0,
                table.as_mut_ptr().cast(),
                size,
            )
        };
        let count = usize::try_from(filled).ok().filter(|filled| *filled > 0)?
            / std::mem::size_of::<libc::proc_fdinfo>();
        // A list that fills the buffer may have been cut.
        if count < table.len() {
            break count;
        }
        table = vec![
            libc::proc_fdinfo {
                proc_fd: 0,
                proc_fdtype: 0
            };
            table.len() * 2
        ];
    };
    let mut files = vec![];
    for one in &table[..count] {
        if one.proc_fdtype != libc::PROX_FDTYPE_VNODE as u32 {
            continue;
        }
        // SAFETY: the record holds only numbers and letters; all zeros is a value of it.
        let mut open: Open = unsafe { std::mem::zeroed() };
        let size = i32::try_from(std::mem::size_of::<Open>()).ok()?;
        // SAFETY: the record is writable for the call, and its size is passed exactly.
        let read = unsafe {
            libc::proc_pidfdinfo(
                pid,
                one.proc_fd,
                PATH_OF_A_FILE,
                (&raw mut open).cast(),
                size,
            )
        };
        // One can close meanwhile.
        if read != size || open.flags & FWRITE == 0 {
            continue;
        }
        let path = open.file.vip_path.iter().flatten().map(|c| *c as u8);
        let path: Vec<u8> = path.take_while(|b| *b != 0).collect();
        files.push(std::ffi::OsString::from_vec(path).into());
    }
    Some(files)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn written_by(_: u32) -> Option<Vec<std::path::PathBuf>> {
    None
}

/// Every process of this person that is this agent by its name, in a pane or not.
#[cfg(target_os = "linux")]
pub(super) fn every(agent: &str) -> Vec<u32> {
    use std::os::unix::fs::MetadataExt;
    let me = rustix::process::geteuid().as_raw();
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|entry| {
        let pid = entry.file_name().to_str()?.parse().ok()?;
        let ours = entry.metadata().is_ok_and(|meta| meta.uid() == me);
        let name = ours.then(|| std::fs::read_to_string(entry.path().join("comm")).ok())??;
        (jobs::agent(name.trim_end_matches('\n')) == Some(agent)).then_some(pid)
    })
    .collect()
}

/// Every process of this person that is this agent by its name, in a pane or not.
#[cfg(target_os = "macos")]
pub(super) fn every(agent: &str) -> Vec<u32> {
    let all = crate::worktree::away::of_this_account().unwrap_or_default();
    all.into_iter()
        .filter_map(|pid| u32::try_from(pid).ok())
        .filter(|pid| {
            jobs::record(*pid).is_some_and(|info| jobs::agent(&jobs::name(&info)) == Some(agent))
        })
        .collect()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn every(_: &str) -> Vec<u32> {
    vec![]
}

/// Any process of macOS, with a terminal or without: its state as the kernel numbers it, and its start in microseconds.
/// None when it has ended.
#[cfg(target_os = "macos")]
pub fn lifetime(pid: u32) -> Option<(u32, u64)> {
    let info = jobs::record(pid)?;
    Some((info.pbi_status, jobs::began(&info)?))
}

/// Whether this process is an agent itself, by its name. Unlike the reading of a pane it needs no
/// terminal: an agent starts the programs of its tools without one.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn is_agent(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|name| name.trim_end_matches('\n').to_owned());
    #[cfg(target_os = "macos")]
    let name = jobs::record(pid).map(|info| jobs::name(&info));
    name.is_some_and(|name| {
        super::canonical_agent(&name).is_some()
            || jobs::agent(&name).is_some()
            || native_claude(pid, &name).is_some()
    })
}

/// The parent of any process of macOS, with a terminal or without.
#[cfg(target_os = "macos")]
pub fn parent(pid: u32) -> Option<u32> {
    Some(jobs::record(pid)?.pbi_ppid)
}

/// The processes that this one has started and that still live. None when there are more than `N - 1`.
#[cfg(target_os = "macos")]
pub fn started_by<const N: usize>(pid: u32) -> Option<Vec<u32>> {
    jobs::listed::<N>(pid)
}

/// The processor time of a process of macOS and of its children that have ended, in milliseconds.
#[cfg(target_os = "macos")]
pub fn cpu_ms(pid: u32) -> Option<u64> {
    // SAFETY: the record holds only integers; all zeros is a value of it.
    let mut used: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    // SAFETY: the record is writable for the call and is of the version that is asked for.
    let failed = unsafe {
        libc::proc_pid_rusage(
            pid.try_into().ok()?,
            libc::RUSAGE_INFO_V2,
            (&raw mut used).cast(),
        )
    };
    let ticks = [
        used.ri_user_time,
        used.ri_system_time,
        used.ri_child_user_time,
        used.ri_child_system_time,
    ];
    (failed == 0).then(|| nanoseconds(ticks.iter().sum()) / 1_000_000)
}

/// The kernel of macOS counts in ticks of its own: 125/3 of a nanosecond on Apple Silicon, one on Intel.
#[cfg(target_os = "macos")]
#[allow(deprecated)] // libc points to another crate for this one call
fn nanoseconds(ticks: u64) -> u64 {
    let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: the pair of numbers is writable for the call.
    unsafe { libc::mach_timebase_info(&raw mut base) };
    let ns = u128::from(ticks) * u128::from(base.numer) / u128::from(base.denom.max(1));
    u64::try_from(ns).unwrap_or(u64::MAX)
}

/// Which process of a terminal is the agent. The rules are the same on both systems; only `process`
/// and `children` ask the kernel in its own way.
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod jobs {
    #[cfg(target_os = "linux")]
    use std::{fs, io::Read};

    #[cfg(target_os = "linux")]
    const MAX_TASKS: usize = 32;
    const MAX_CHILDREN: usize = 32;
    #[cfg(target_os = "linux")]
    const MAX_BYTES: usize = 4096;
    const MAX_HOPS: usize = 4;
    // Login shells can precede the launcher in separate jobs or in one
    // foreground group. Bound the shell prefix without extending timeout chains.
    const MAX_SHELLS: usize = 12;
    // Of a whole job, where only the programs in it are looked for.
    const MAX_JOB: usize = 128;
    #[cfg(target_os = "linux")]
    const MAX_THREADS: usize = 512;

    fn node(name: &str) -> bool {
        matches!(name, "node" | "nodejs")
    }

    fn shell(name: &str) -> bool {
        matches!(
            name.strip_prefix('-').unwrap_or(name),
            "bash" | "sh" | "dash" | "zsh"
        )
    }

    // A shebang script can have a script name in comm. Only accept the
    // interpreter behind it when the executable is a known shell.
    pub(super) fn shell_executable(pid: u32) -> bool {
        super::executable(pid)
            .is_some_and(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(shell))
    }

    pub(super) fn supported(name: &str) -> bool {
        node(name) || shell(name) || name == "timeout"
    }

    fn wrapper(p: &Process) -> bool {
        supported(&p.name) || shell_executable(p.pid)
    }

    pub(super) fn agent(name: &str) -> Option<&'static str> {
        // Linux truncates the name to 15 bytes, macOS to 31. Match only exact
        // known names, never a broad prefix such as codex-* or claude-*.
        match name {
            "codex-x86_64-un" | "codex-aarch64-u" => Some("codex"),
            "codex-x86_64-apple-darwin" | "codex-aarch64-apple-darwin" => Some("codex"),
            "codex" | "codex-cli" | "claude" | "claude-code" => super::super::canonical_agent(name),
            _ => None,
        }
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum State {
        Runs,
        Stopped,
        Ended,
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct Process {
        pid: u32,
        name: String,
        parent: u32,
        group: u32,
        session: u32,
        tty: i32,
        foreground: u32,
        started: u64,
    }

    #[cfg(target_os = "linux")]
    fn read(path: String, budget: usize) -> Option<String> {
        let mut data = Vec::new();
        fs::File::open(path)
            .ok()?
            .take((budget + 1) as u64)
            .read_to_end(&mut data)
            .ok()?;
        // Linux can cut the last letter of comm in the middle of a
        // multibyte character. Keep the numeric job-control fields.
        (data.len() <= budget).then(|| String::from_utf8_lossy(&data).into_owned())
    }

    /// A process that runs. One that is stopped or has ended is no answer.
    fn process(pid: u32) -> Option<Process> {
        any(pid).and_then(|(state, p)| (state == State::Runs).then_some(p))
    }

    #[cfg(target_os = "linux")]
    fn any(pid: u32) -> Option<(State, Process)> {
        any_of(pid, &read(format!("/proc/{pid}/stat"), MAX_BYTES)?)
    }

    #[cfg(test)]
    fn parse(pid: u32, stat: &str) -> Option<Process> {
        any_of(pid, stat).and_then(|(state, p)| (state == State::Runs).then_some(p))
    }

    #[cfg(any(target_os = "linux", test))]
    fn any_of(pid: u32, stat: &str) -> Option<(State, Process)> {
        // comm may contain spaces and parentheses. Fields 4–8 are job
        // control metadata, and field 22 distinguishes reused process IDs.
        let (number, rest) = stat.split_once(" (")?;
        let (name, tail) = rest.rsplit_once(") ")?;
        let mut fields = tail.split_ascii_whitespace();
        if number.parse::<u32>().ok()? != pid {
            return None;
        }
        let state = match fields.next()? {
            "R" | "S" | "D" | "I" => State::Runs,
            "T" | "t" => State::Stopped,
            "Z" | "X" => State::Ended,
            _ => return None,
        };
        let p = Process {
            pid,
            name: name.to_owned(),
            parent: fields.next()?.parse().ok()?,
            group: fields.next()?.parse().ok()?,
            session: fields.next()?.parse().ok()?,
            tty: fields.next()?.parse().ok()?,
            // -1 where there is no terminal.
            foreground: fields.next()?.parse::<i64>().ok()?.try_into().unwrap_or(0),
            started: fields.nth(13)?.parse().ok()?,
        };
        let attached = p.tty != 0 && p.foreground > 0 && p.session > 0;
        (attached || state == State::Ended).then_some((state, p))
    }

    /// What the kernel of macOS says about one process: the whole record or nothing.
    #[cfg(target_os = "macos")]
    pub(super) fn record(pid: u32) -> Option<libc::proc_bsdinfo> {
        said(pid, 0)
    }

    /// `ended`: 1 asks also for a process that has ended and that nobody has collected yet. With 0 the kernel does not know it.
    #[cfg(target_os = "macos")]
    fn said(pid: u32, ended: u64) -> Option<libc::proc_bsdinfo> {
        let id = i32::try_from(pid).ok().filter(|id| *id > 0)?;
        // SAFETY: the record holds only integers and character arrays; all zeros is a value of it.
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = i32::try_from(std::mem::size_of_val(&info)).ok()?;
        // SAFETY: the record is writable for the call, and its size in bytes is passed exactly.
        let filled = unsafe {
            libc::proc_pidinfo(
                id,
                libc::PROC_PIDTBSDINFO,
                ended,
                (&raw mut info).cast(),
                size,
            )
        };
        (filled == size && info.pbi_pid == pid).then_some(info)
    }

    #[cfg(target_os = "macos")]
    pub(super) fn began(info: &libc::proc_bsdinfo) -> Option<u64> {
        info.pbi_start_tvsec
            .checked_mul(1_000_000)?
            .checked_add(info.pbi_start_tvusec)
    }

    #[cfg(target_os = "macos")]
    pub(super) fn name(info: &libc::proc_bsdinfo) -> String {
        let text = |field: &[libc::c_char]| {
            let end = field.iter().position(|c| *c == 0).unwrap_or(field.len());
            let bytes: Vec<u8> = field[..end].iter().map(|c| *c as u8).collect();
            String::from_utf8_lossy(&bytes).into_owned()
        };
        // The long name can be empty; the short one is cut to 15 bytes.
        let name = text(&info.pbi_name);
        if name.is_empty() {
            return text(&info.pbi_comm);
        }
        name
    }

    #[cfg(target_os = "macos")]
    fn any(pid: u32) -> Option<(State, Process)> {
        // One that has ended has no session any more.
        let info = said(pid, 1)?;
        if info.pbi_status == 5 {
            return job(&info, 0);
        }
        // SAFETY: no memory is passed. A process that has ended gives -1.
        let session = unsafe { libc::getsid(i32::try_from(pid).ok()?) };
        job(&info, session)
    }

    #[cfg(target_os = "macos")]
    fn job(info: &libc::proc_bsdinfo, session: i32) -> Option<(State, Process)> {
        // Of sys/proc.h.
        let state = match info.pbi_status {
            2 | 3 => State::Runs, // SRUN, SSLEEP
            4 => State::Stopped,  // SSTOP
            5 => State::Ended,    // SZOMB
            _ => return None,
        };
        let p = Process {
            pid: info.pbi_pid,
            name: name(info),
            parent: info.pbi_ppid,
            group: info.pbi_pgid,
            session: session.try_into().ok()?,
            tty: info.e_tdev as i32,
            foreground: info.e_tpgid,
            started: began(info).unwrap_or(0),
        };
        // Without a terminal the kernel leaves these at 0 or -1.
        let attached =
            !matches!(p.tty, 0 | -1) && !matches!(p.foreground, 0 | u32::MAX) && p.session > 0;
        (attached && p.started > 0 || state == State::Ended).then_some((state, p))
    }

    fn same_terminal(a: &Process, b: &Process) -> bool {
        a.tty == b.tty && a.session == b.session && a.foreground == b.foreground
    }

    /// The leader of the job in front, begun by this process or this process itself.
    fn leads(pane: &Process, leader: &Process) -> bool {
        same_terminal(pane, leader)
            && leader.pid == pane.foreground
            && leader.group == pane.foreground
            && (leader.pid == pane.pid || leader.parent == pane.pid)
    }

    #[cfg(target_os = "macos")]
    fn children(pid: u32) -> Option<Vec<u32>> {
        listed::<{ MAX_CHILDREN + 1 }>(pid)
    }

    #[cfg(target_os = "macos")]
    fn many_children(pid: u32) -> Option<Vec<u32>> {
        listed::<{ MAX_JOB + 1 }>(pid)
    }

    // One place more than is allowed: a list that fills it may have been cut.
    #[cfg(target_os = "macos")]
    pub(super) fn listed<const N: usize>(pid: u32) -> Option<Vec<u32>> {
        const PROC_PPID_ONLY: u32 = 6; // sys/proc_info.h
        let mut ids = [0i32; N];
        let size = i32::try_from(std::mem::size_of_val(&ids)).ok()?;
        // SAFETY: the array is writable for the call, and its size in bytes is passed exactly.
        let filled =
            unsafe { libc::proc_listpids(PROC_PPID_ONLY, pid, ids.as_mut_ptr().cast(), size) };
        let count = usize::try_from(filled).ok()? / std::mem::size_of::<i32>();
        if count >= N {
            return None;
        }
        ids[..count]
            .iter()
            .filter(|id| **id != 0)
            .map(|id| u32::try_from(*id).ok())
            .collect()
    }

    // Linux tracks direct children per spawning thread. A missing file
    // or exhausted budget makes the result inconclusive, never partial.
    #[cfg(target_os = "linux")]
    fn children(pid: u32) -> Option<Vec<u32>> {
        children_within(pid, MAX_TASKS, MAX_CHILDREN)
    }

    #[cfg(target_os = "linux")]
    fn many_children(pid: u32) -> Option<Vec<u32>> {
        children_within(pid, MAX_THREADS, MAX_JOB)
    }

    #[cfg(target_os = "linux")]
    fn children_within(pid: u32, threads: usize, most: usize) -> Option<Vec<u32>> {
        let mut ids = Vec::new();
        let mut remaining = MAX_BYTES;
        let tasks = fs::read_dir(format!("/proc/{pid}/task")).ok()?;
        for (i, entry) in tasks.enumerate() {
            if i >= threads {
                return None;
            }
            let tid: u32 = entry.ok()?.file_name().to_str()?.parse().ok()?;
            let data = read(format!("/proc/{pid}/task/{tid}/children"), remaining)?;
            remaining -= data.len();
            for token in data.split_ascii_whitespace() {
                if ids.len() >= most {
                    return None;
                }
                ids.push(token.parse().ok()?);
            }
        }
        Some(ids)
    }

    fn candidate<'a>(leader: &Process, children: &'a [Process]) -> Option<&'a Process> {
        let mut matched = None;
        for child in children {
            if child.parent != leader.pid {
                return None;
            }
            if child.group != leader.group {
                continue;
            }
            if !same_terminal(leader, child) || matched.is_some() {
                return None;
            }
            matched = Some(child);
        }
        matched
    }

    fn only_child(parent: &Process) -> Option<Process> {
        let processes = children(parent.pid)?
            .into_iter()
            .map(process)
            .collect::<Option<Vec<_>>>()?;
        let child = candidate(parent, &processes)?;
        process(child.pid).filter(|now| now == child)
    }

    // Follow only the foreground leader's direct ancestors. Nested login
    // shells can have separate process groups on the same controlling tty.
    fn shell_chain(
        pane: &Process,
        leader: &Process,
        read_process: impl Fn(u32) -> Option<Process>,
    ) -> Option<Vec<Process>> {
        let mut chain = Vec::new();
        let mut next = leader.parent;
        while next != pane.pid && leader.pid != pane.pid {
            if chain.len() == MAX_SHELLS || next == 0 {
                return None;
            }
            let parent = read_process(next)?;
            if parent.pid != next
                || !same_terminal(pane, &parent)
                || !(shell(&parent.name) || shell_executable(parent.pid))
            {
                return None;
            }
            next = parent.parent;
            chain.push(parent);
        }
        leads(chain.first().unwrap_or(pane), leader).then_some(chain)
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub(super) fn lookup(pid: u32) -> Option<&'static str> {
        find(pid).map(|(kind, _)| kind)
    }

    pub(super) fn subject(pid: u32) -> Option<(u32, u64)> {
        let found = match find(pid) {
            Some((_, agent)) => agent,
            None => process(process(pid)?.foreground)?,
        };
        Some((found.pid, found.started))
    }

    fn door(name: &str) -> bool {
        // Linux calls the client of tmux "tmux: client". KOVAN itself shows the panes of others: a view, or its desk.
        name.starts_with("tmux")
            || matches!(
                name,
                "ssh"
                    | "mosh-client"
                    | "et"
                    | "screen"
                    | "zellij"
                    | "script"
                    | "sudo"
                    | "su"
                    | "doas"
                    | "docker"
                    | "podman"
                    | "kubectl"
                    | "lxc"
                    | "incus"
                    | "machinectl"
                    | "kovan"
            )
    }

    pub(super) fn front(pid: u32) -> Option<super::Front> {
        use super::Front;
        let front = || process(process(pid)?.foreground);
        // Another program can come to the front while we look.
        (0..3).find_map(|_| {
            let Some(before) = front() else {
                return rest_of_a_pipe(pid);
            };
            if let Some(agent) = lookup(pid) {
                return Some(Front::Agent(agent));
            }
            let who = match job_of(pid, before.clone()) {
                Job::Unclear => return None,
                Job::Plain if !door(&before.name) => Front::Other,
                _ => Front::Door,
            };
            (front()? == before).then_some(who)
        })
    }

    fn named(p: &Process) -> bool {
        agent(&p.name).is_some()
            || super::super::canonical_agent(&p.name).is_some()
            || super::native_claude(p.pid, &p.name).is_some()
    }

    /// What the programs of the job in front say when its leader is no agent.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Job {
        Plain,
        /// One of them can be an agent under another name, or show one: a shell, `node`, Python, ssh.
        Hides,
        /// One of them is an agent by its name, or not all of them could be looked at.
        Unclear,
    }

    /// The programs that this one has started into the job `group`. None: there are more than are looked at, or one of them is stopped, and
    /// what it has begun can run on.
    fn started(parent: &Process, group: u32) -> Option<Vec<Process>> {
        let of_job = |ids: Vec<u32>| {
            ids.into_iter()
                .filter_map(any)
                .filter(|(state, p)| {
                    *state != State::Ended && p.group == group && p.tty == parent.tty
                })
                .map(|(state, p)| (state == State::Runs).then_some(p))
                .collect()
        };
        // Threads come and go while they are read, and then the list is not whole.
        let ids = (0..3).find_map(|_| many_children(parent.pid));
        match ids {
            Some(ids) => of_job(ids),
            None if any(parent.pid)
                .is_some_and(|(state, p)| state != State::Ended && p.started == parent.started) =>
            {
                None
            }
            None => Some(Vec::new()),
        }
    }

    /// An agent can read the terminal in front although it does not lead the job by a way that `find` knows: `xargs claude`, a command out
    /// of an editor, or behind a pipe whose first program still runs. `first`: the programs with which the look down begins.
    fn classify_job(first: Vec<Process>, leader: Option<u32>) -> Job {
        let mut found = Job::Plain;
        let mut seen = first;
        let mut next = 0;
        while let Some(p) = seen.get(next) {
            if next == MAX_JOB || named(p) {
                return Job::Unclear;
            }
            if Some(p.pid) != leader && (wrapper(p) || super::python(&p.name) || door(&p.name)) {
                found = Job::Hides;
            }
            let Some(more) = started(p, p.group) else {
                return Job::Unclear;
            };
            let new = |p: &Process| seen.iter().all(|s| s.pid != p.pid);
            let more: Vec<_> = more.into_iter().filter(new).collect();
            seen.extend(more);
            next += 1;
        }
        found
    }

    /// The leader, and what the same shell has begun beside it: the other programs of a pipe.
    fn job_of(pid: u32, leader: Process) -> Job {
        let id = leader.pid;
        let shell = process(pid)
            .filter(|pane| pane.pid != id)
            .and_then(|pane| any(leader.parent).filter(|(_, p)| same_terminal(&pane, p)));
        let beside = match shell {
            Some((State::Stopped, _)) => None,
            Some((State::Runs, shell)) => started(&shell, leader.group),
            _ => Some(Vec::new()),
        };
        let Some(beside) = beside else {
            return Job::Unclear;
        };
        let mut first = vec![leader];
        first.extend(beside.into_iter().filter(|p| p.pid != id));
        classify_job(first, Some(id))
    }

    /// The first program of a pipe leads its job, and `ls | less` goes on for long behind its end. The others are in front then. They are
    /// looked for below the pane's own process and below the shells that were begun in it. Where they are not found nothing is said.
    fn rest_of_a_pipe(pid: u32) -> Option<super::Front> {
        let look = || {
            let pane = process(pid)?;
            // None: the shell has taken note of its end.
            if any(pane.foreground).is_some_and(|(state, _)| state != State::Ended) {
                return None;
            }
            let mut shells = vec![pane.pid];
            let mut rest = Vec::new();
            let mut next = 0;
            while rest.is_empty() && next < shells.len() {
                for child in children(shells[next])? {
                    let (state, child) = any(child)?;
                    if state == State::Ended {
                        continue;
                    }
                    if child.group == pane.foreground {
                        if state == State::Stopped || !same_terminal(&pane, &child) {
                            return None;
                        }
                        rest.push(child);
                    } else if state == State::Runs
                        && same_terminal(&pane, &child)
                        && shells.len() < MAX_SHELLS
                        && (shell(&child.name) || shell_executable(child.pid))
                    {
                        shells.push(child.pid);
                    }
                }
                next += 1;
            }
            (!rest.is_empty()).then_some(rest)
        };
        let rest = look()?;
        let found = classify_job(rest.clone(), None);
        if look()? != rest {
            return None;
        }
        match found {
            Job::Plain => Some(super::Front::Other),
            Job::Hides => Some(super::Front::Door),
            Job::Unclear => None,
        }
    }

    pub(super) fn alone(pid: u32, started: u64) -> Option<String> {
        let it = process(pid)?;
        let leads = it.started == started && it.group == pid && it.foreground == pid;
        let beside = |child: Process| child.group == it.group;
        // A child without this terminal, or one that has just ended, is none of the job.
        if !leads || children(pid)?.into_iter().filter_map(process).any(beside) {
            return None;
        }
        Some(it.name)
    }

    fn find(pid: u32) -> Option<(&'static str, Process)> {
        let pane = process(pid)?;
        let leader = process(pane.foreground)?;
        let chain = shell_chain(&pane, &leader, process)?;
        let as_before = |leader: &Process| {
            process(leader.pid).as_ref() == Some(leader)
                && process(pid).as_ref() == Some(&pane)
                && chain.iter().all(|p| process(p.pid).as_ref() == Some(p))
        };
        if !wrapper(&leader) {
            // tmux reads the first word of the command line, and for a script that is its Python. Linux keeps the name of the script itself.
            let kind = super::super::canonical_agent(&leader.name)
                .or_else(|| super::native_claude(leader.pid, &leader.name))?;
            return as_before(&leader).then_some((kind, leader));
        }
        // Only a unique same-job path can identify an agent. A Node process
        // must launch the agent directly, never an arbitrary script tree.
        let mut path = vec![leader];
        let mut shells = chain.len();
        let mut hops = 0;
        while hops < MAX_HOPS {
            let parent = path.last()?;
            let child = only_child(parent)?;
            // A shell runs the commands of a script in copies of itself, and until such a copy becomes another program it is called like the
            // script. One that is called "claude" is no second Claude.
            let copy = child.name == parent.name && shell_executable(child.pid);
            if let Some(kind) = agent(&child.name)
                .or_else(|| super::native_claude(child.pid, &child.name))
                .filter(|_| !copy)
            {
                // Recheck the entire path, including start times and sibling
                // ambiguity, before trusting a snapshot taken over many reads.
                path.push(child);
                for pair in path.windows(2).rev() {
                    if only_child(&pair[0])? != pair[1] {
                        return None;
                    }
                }
                if !as_before(&path[0]) {
                    return None;
                }
                return Some((kind, path.pop()?));
            }
            if node(&parent.name) || !wrapper(&child) {
                return None;
            }
            if hops == 0 && shell(&parent.name) && shell(&child.name) {
                if shells == MAX_SHELLS {
                    return None;
                }
                shells += 1;
            } else {
                hops += 1;
            }
            path.push(child);
        }
        None
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[cfg(target_os = "linux")]
        struct Foreground(std::path::PathBuf);

        #[cfg(target_os = "linux")]
        impl Foreground {
            fn install(path: &std::path::Path) {
                // Keep the writable descriptor out of parallel tests that
                // fork while the fixture is copied (ETXTBSY on exec).
                assert!(std::process::Command::new("/bin/cp")
                    .arg("/bin/sleep")
                    .arg(path)
                    .status()
                    .unwrap()
                    .success());
            }

            fn new(tag: &str) -> Self {
                use std::os::unix::fs::DirBuilderExt;
                let dir = std::env::temp_dir().join(format!("kv-{tag}-{}", std::process::id()));
                fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
                Self(dir)
            }

            fn tmux(&self, args: &[&str]) -> String {
                let exe = std::env::current_exe().unwrap();
                let core = exe.ancestors().nth(3).unwrap().join("core/tmux");
                let reply = std::process::Command::new(core)
                    .env_remove("TMUX")
                    .env_remove("TMUX_PANE")
                    .env("HOME", &self.0)
                    .arg("-S")
                    .arg(self.0.join("s"))
                    .args(args)
                    .output()
                    .unwrap();
                assert!(
                    reply.status.success(),
                    "{}",
                    String::from_utf8_lossy(&reply.stderr)
                );
                String::from_utf8(reply.stdout).unwrap().trim().to_owned()
            }

            fn begin(&self, file: &str, script: &str) -> u32 {
                let exe = self.0.join(file);
                fs::create_dir_all(exe.parent().unwrap()).unwrap();
                Self::install(&exe);
                let pane = self.tmux(&[
                    "-f",
                    "/dev/null",
                    "new-session",
                    "-d",
                    "-s",
                    "job",
                    "-P",
                    "-F",
                    "#{pane_pid}",
                    "/bin/bash",
                    "--norc",
                    "-c",
                    script,
                    "job",
                    exe.to_str().unwrap(),
                ]);
                pane.parse().unwrap()
            }

            fn launch(&self, file: &str, script: &str) -> u32 {
                let exe = self.0.join(file);
                let pid = self.begin(file, script);
                let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
                loop {
                    if children(pid)
                        .unwrap()
                        .iter()
                        .any(|p| super::super::executable(*p).as_ref() == Some(&exe))
                    {
                        return pid;
                    }
                    assert!(std::time::Instant::now() < until);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        }

        #[cfg(target_os = "linux")]
        impl Drop for Foreground {
            fn drop(&mut self) {
                if self.0.join("s").exists() {
                    self.tmux(&["kill-session", "-t", "=job"]);
                }
                fs::remove_dir_all(&self.0).unwrap();
            }
        }

        #[cfg(target_os = "linux")]
        #[test]
        fn native_claude_as_foreground_leader_of_bash() {
            for (dir, path, expected) in [
                ("other", "other/versions/2.1.356", None),
                ("native", "claude/versions/2.1.356", Some("claude")),
            ] {
                let server = Foreground::new(dir);
                let pid = server.launch(path, r#"set -m; "$1" 30; :"#);
                let leader = process(pid).unwrap().foreground;
                assert_ne!(pid, leader);
                assert_eq!(process(leader).unwrap().name, "2.1.356");
                assert_eq!(super::super::identify(pid, "2.1.356"), expected);
            }
        }

        #[cfg(target_os = "linux")]
        #[test]
        fn behind_the_end_of_the_first_program_of_a_pipe_the_others_are_in_front() {
            use super::super::Front;
            for (file, expected) in [
                ("pager", Some(Front::Other)),
                ("ssh", Some(Front::Door)),
                ("kovan", Some(Front::Door)),
                ("claude", None),
                ("node", Some(Front::Door)),
                ("python3", Some(Front::Door)),
                ("claude/versions/2.1.356", None),
            ] {
                let server = Foreground::new(&format!("pipe-{}", file.replace('/', "-")));
                let pid = server.launch(file, r#"set -m; true | "$1" 30; :"#);
                let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while any(process(pid).unwrap().foreground).is_some() {
                    assert!(std::time::Instant::now() < until);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                assert_eq!(front(pid), expected, "{file}");
            }
        }

        #[cfg(target_os = "linux")]
        #[test]
        fn an_agent_that_another_program_has_begun_into_the_job_in_front_is_no_other_program() {
            use super::super::Front;
            let mut wrong = Vec::new();
            let (other, door) = (Some(Front::Other), Some(Front::Door));
            // Many beside it, more than are looked at, and a shell in the shell that has begun the job.
            let many =
                r#"set -m; bash -c 'for i in $(seq 33); do sleep 30 & done; "$0" 30; :' "$1"; :"#;
            let too_many =
                r#"set -m; bash -c 'for i in $(seq 140); do sleep 30 & done; "$0" 30; :' "$1"; :"#;
            let inner = r#"set -m; bash -c 'set -m; sleep 30 | "$0" 30; :' "$1"; :"#;
            let inner_ended = r#"set -m; bash -c 'set -m; true | "$0" 30; :' "$1"; :"#;
            let shell = r#"set -m; xargs sh -c '"$0" 30; :' "$1" <<< 1; :"#;
            let stopped = r#"set -m; xargs sh -c '"$0" 30 & kill -STOP $$; :' "$1" <<< 1; :"#;
            for (n, (file, script, expected)) in [
                ("claude", r#"set -m; echo 30 | xargs "$1"; :"#, None),
                ("claude", r#"set -m; xargs "$1" <<< 30; :"#, None),
                ("codex", r#"set -m; sleep 30 | "$1" 30; :"#, None),
                ("claude", shell, None),
                ("claude", many, None),
                ("claude", inner, None),
                ("claude", inner_ended, None),
                ("helper", too_many, None),
                ("helper", r#"set -m; xargs "$1" <<< 30; :"#, other),
                ("helper", r#"set -m; echo 30 | xargs "$1"; :"#, other),
                ("helper", r#"set -m; sleep 30 | "$1" 30; :"#, other),
                ("helper", many, other),
                ("helper", inner, other),
                ("helper", inner_ended, other),
                // What runs in these can be an agent under another name.
                ("helper", shell, door),
                ("python3", r#"set -m; xargs "$1" <<< 30; :"#, door),
                ("node", r#"set -m; echo 30 | xargs "$1"; :"#, door),
                ("python3", r#"set -m; sleep 30 | "$1" 30; :"#, door),
                ("ssh", r#"set -m; sleep 30 | "$1" 30; :"#, door),
                // The shell between them has stopped, and what it has begun runs on.
                ("claude", stopped, None),
                ("helper", stopped, None),
                // By itself in front it is what it was.
                ("node", r#"set -m; "$1" 30; :"#, other),
                // One that runs behind, in a job of its own, does not read the terminal.
                ("claude", r#"set -m; "$1" 30 & sleep 30; :"#, other),
            ]
            .into_iter()
            .enumerate()
            {
                let server = Foreground::new(&format!("begun-{n}"));
                let exe = server.0.join(file);
                let pid = server.begin(file, script);
                let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
                // The program can be deep in the job, so it is looked for by its own path. Then the first of a pipe has its time to end.
                let runs = || {
                    fs::read_dir("/proc")
                        .unwrap()
                        .flatten()
                        .any(|p| fs::read_link(p.path().join("exe")).is_ok_and(|e| e == exe))
                };
                while !runs() {
                    assert!(std::time::Instant::now() < until, "{script}");
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
                let found = front(pid);
                if found != expected {
                    wrong.push(format!("{file}: {script}: {found:?}, not {expected:?}"));
                }
            }
            assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        }

        #[cfg(target_os = "linux")]
        #[test]
        fn is_agent_accepts_supported_process_names() {
            let root = Foreground::new("names");
            let mut found = Vec::new();
            for name in ["opencode", "gemini", "qwen", "ordinary-tool"] {
                let path = root.0.join(name);
                Foreground::install(&path);
                let mut child = std::process::Command::new(path).arg("30").spawn().unwrap();
                let pid = child.id();
                // Linux lets the parent go on a moment before the child has its new name.
                let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
                let named = || fs::read_to_string(format!("/proc/{pid}/comm")).unwrap();
                while named().trim() != name && std::time::Instant::now() < until {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                let value = super::super::is_agent(pid);
                let comm = named();
                child.kill().unwrap();
                child.wait().unwrap();
                assert_eq!(comm.trim(), name);
                found.push(value);
            }
            assert_eq!(found, [true, true, true, false]);
        }

        #[cfg(target_os = "linux")]
        #[test]
        fn linux_alone_rejects_a_child_with_truncated_utf8() {
            let server = Foreground::new("wide");
            let pid = server.launch("12345678901234界", r#"set +m; "$1" 30; read -r line"#);
            let leader = process(pid).unwrap();
            let child = children(pid).unwrap()[0];
            let raw = fs::read(format!("/proc/{child}/stat")).unwrap();
            assert!(std::str::from_utf8(&raw).is_err());
            let stat = String::from_utf8_lossy(&raw);
            assert_eq!(parse(child, &stat).unwrap().group, leader.group);
            assert_eq!(alone(pid, leader.started), None);
        }

        fn row(pid: u32, name: &str, parent: u32, group: u32) -> Process {
            let data = format!(
                "{pid} ({name}) S {parent} {group} 10 34816 20 0 0 0 0 0 0 0 0 0 0 0 0 0 12345 0"
            );
            parse(pid, &data).unwrap()
        }

        #[test]
        fn validates_foreground_and_process_names() {
            let pane = row(10, "bash (x)", 1, 10);
            assert_eq!(pane.started, 12345);
            let leader = row(20, "node", 10, 20);
            assert!(leads(&pane, &leader));
            assert!(leads(&leader, &leader));
            assert!(!leads(&pane, &row(20, "node", 99, 20)));
            assert!(!leads(&pane, &row(20, "node", 10, 21)));
            assert!(wrapper(&leader) && !wrapper(&row(20, "python3", 10, 20)));
            for name in ["python", "python3", "python3.12", "python3.13t"] {
                assert!(super::super::python(name), "{name}");
            }
            for name in ["pythonw", "pythont", "python-kimi", "ipython", "python3x"] {
                assert!(!super::super::python(name), "{name}");
            }
            assert_eq!(agent("codex-aarch64-u"), Some("codex"));
            assert_eq!(agent("codex-x86_64-un"), Some("codex"));
            assert_eq!(agent("codex-cli"), Some("codex"));
            assert_eq!(agent("claude-code"), Some("claude"));
            assert_eq!(agent("codex-aarch64-apple-darwin"), Some("codex"));
            assert_eq!(agent("codex-aarch64-apple"), None);
            assert_eq!(agent("codex-helper"), None);
            assert_eq!(agent("node"), None);
        }

        #[test]
        fn nested_shells_must_connect_the_foreground_job_to_this_pane() {
            let pane = row(10, "bash", 1, 10);
            let leader = row(20, "bash", 19, 20);
            let read = |pid| match pid {
                19 => Some(row(19, "bash", 18, 19)),
                18 => Some(row(18, "-bash", 10, 18)),
                _ => None,
            };
            assert_eq!(shell_chain(&pane, &leader, read).unwrap().len(), 2);
            let nested = |pid| Some(row(pid, "bash", pid - 1, pid));
            assert_eq!(shell_chain(&pane, &leader, nested).unwrap().len(), 9);
            let too_deep = row(20, "bash", 40, 20);
            assert!(shell_chain(&pane, &too_deep, nested).is_none());
            assert!(shell_chain(&pane, &leader, |_| None).is_none());
            assert!(shell_chain(&pane, &leader, |p| Some(row(p, "bash", p, p))).is_none());
            assert!(shell_chain(&pane, &leader, |p| Some(row(p, "python", 10, p))).is_none());
            for key in 0..3 {
                assert!(shell_chain(&pane, &leader, |pid| {
                    let mut p = read(pid)?;
                    match key {
                        0 => p.tty += 1,
                        1 => p.session += 1,
                        _ => p.foreground += 1,
                    }
                    Some(p)
                })
                .is_none());
            }
        }

        #[test]
        fn foreground_bash_can_hold_one_node_launcher() {
            let pane = row(10, "bash", 1, 10);
            let leader = row(20, "bash", 10, 20);
            assert!(leads(&pane, &leader));
            assert!(candidate(&leader, &[row(21, "node", 20, 20)]).is_some());
            assert!(candidate(&leader, &[row(21, "node", 20, 21)]).is_none());
            assert!(candidate(&leader, &[row(21, "node", 10, 20)]).is_none());
            assert!(!supported("codex"));
            assert!(!supported("node-helper"));
            let mut other = row(21, "node", 20, 20);
            other.session += 1;
            assert!(candidate(&leader, &[other]).is_none());
        }

        #[test]
        fn rejects_ambiguous_stale_and_background_children() {
            let leader = row(20, "node", 10, 20);
            let mut children = vec![row(21, "codex", 20, 21)];
            assert!(candidate(&leader, &children).is_none());
            children.push(row(22, "claude", 20, 20));
            assert_eq!(candidate(&leader, &children).unwrap().pid, 22);
            children[1].tty += 1;
            assert!(candidate(&leader, &children).is_none());
            children[1].tty -= 1;
            children[0].group = 20;
            assert!(candidate(&leader, &children).is_none());
            assert!(candidate(&leader, &[row(22, "codex", 99, 20)]).is_none());
        }

        #[cfg(target_os = "macos")]
        #[test]
        fn the_kernel_of_macos_describes_a_child_of_this_process() {
            let mut child = std::process::Command::new("/bin/sleep")
                .arg("5")
                .spawn()
                .unwrap();
            let me = std::process::id();
            assert!(children(me).unwrap().contains(&child.id()));
            let mut info = record(child.id()).unwrap();
            assert_eq!(info.pbi_ppid, me);
            // The test may run without a terminal, so the fields of one are set here.
            info.e_tdev = 7;
            info.e_tpgid = info.pbi_pgid;
            info.pbi_status = 3;
            let (state, p) = job(&info, 10).unwrap();
            assert_eq!(state, State::Runs);
            assert_eq!((p.pid, p.parent, p.session), (child.id(), me, 10));
            assert_eq!(p.name, "sleep");
            assert!(p.started > 1_600_000_000_000_000);
            for change in 0..4 {
                let mut other = info;
                match change {
                    0 => other.e_tdev = u32::MAX,
                    1 => other.e_tpgid = 0,
                    2 => other.pbi_status = 4, // stopped
                    _ => other.pbi_status = 5, // zombie
                }
                let runs = job(&other, 10).is_some_and(|(state, _)| state == State::Runs);
                assert!(!runs, "change {change}");
            }
            assert!(job(&info, -1).is_none());
            child.kill().unwrap();
            child.wait().unwrap();
            assert!(record(child.id()).is_none());
            assert!(record(0).is_none());
        }

        #[test]
        fn a_child_that_has_ended_and_is_not_collected_is_known_as_ended() {
            let mut child = std::process::Command::new("/bin/sleep")
                .arg("30")
                .stdin(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let pid = child.id();
            // It runs. Without a terminal it is no job, and with one it is.
            assert_ne!(any(pid).map(|(state, _)| state), Some(State::Ended));
            child.kill().unwrap();
            let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while any(pid).map(|(state, _)| state) != Some(State::Ended) {
                assert!(std::time::Instant::now() < until, "{:?}", any(pid));
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(process(pid).is_none());
            child.wait().unwrap();
            assert!(any(pid).is_none());
        }

        #[test]
        fn rejects_missing_stat_and_dead_or_unattached_jobs() {
            assert!(parse(1, "1 (node) S 2").is_none());
            for fields in ["Z 1 2 3 45 2", "S 1 2 3 0 2", "S 1 2 3 45 -1"] {
                let data = format!("2 (node) {fields} 0 0 0 0 0 0 0 0 0 0 0 0 0 9");
                assert!(parse(2, &data).is_none());
            }
        }
    }
}
