//! Measure one explicitly selected endpoint under its existing operator grant.
//! No shell fallback, attachment, terminal contents, user-supplied commands or keys.
use super::{connect, hello, unexpected, Line};
#[cfg(test)]
use std::fs;
use std::{
    io,
    os::unix::{ffi::OsStrExt, net::UnixStream},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Instance {
    pid: u32,
    birth: u64,
    tmux_start: u64,
    node: (u64, u64),
}

#[derive(Debug, PartialEq, Eq)]
enum Continuity {
    Same,
    SocketRecreated,
    Replaced,
}

impl Instance {
    fn compare(&self, next: &Self) -> Continuity {
        if (self.pid, self.birth, self.tmux_start) != (next.pid, next.birth, next.tmux_start) {
            Continuity::Replaced
        } else if self.node != next.node {
            Continuity::SocketRecreated
        } else {
            Continuity::Same
        }
    }
}

#[cfg(target_os = "linux")]
fn peer(stream: &UnixStream) -> io::Result<u32> {
    use std::os::fd::AsRawFd;
    // A peer outside this PID namespace can have a zero PID. Check the
    // signed kernel value before converting to a process identifier.
    let mut creds = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of_val(&creds) as libc::socklen_t;
    // SAFETY: the borrowed socket stays open and the buffer is a writable
    // ucred whose full byte size is given to getsockopt.
    if unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut creds).cast(),
            &mut len,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    if len as usize != std::mem::size_of_val(&creds)
        || creds.uid != rustix::process::geteuid().as_raw()
        || creds.pid <= 0
    {
        return Err(unexpected());
    }
    Ok(creds.pid as u32)
}

#[cfg(target_os = "macos")]
fn peer(stream: &UnixStream) -> io::Result<u32> {
    use std::os::fd::AsRawFd;
    let (mut uid, mut gid, mut pid) = (0, 0, 0i32);
    let mut len = std::mem::size_of_val(&pid) as libc::socklen_t;
    // SAFETY: the stream is borrowed for both calls and each output has the
    // exact OS type and size expected by the corresponding system call.
    unsafe {
        if libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) != 0
            || libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_LOCAL,
                libc::LOCAL_PEERPID,
                (&raw mut pid).cast(),
                &mut len,
            ) != 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    if uid != rustix::process::geteuid().as_raw()
        || pid <= 0
        || len as usize != std::mem::size_of_val(&pid)
    {
        return Err(unexpected());
    }
    Ok(pid as u32)
}

fn birth(pid: u32) -> io::Result<u64> {
    #[cfg(target_os = "linux")]
    let start = crate::mux::wait::start_ticks(pid);
    #[cfg(target_os = "macos")]
    let start = crate::detect::launcher::lifetime(pid).map(|(_, start)| start);
    start.filter(|t| *t != 0).ok_or_else(unexpected)
}

#[cfg(target_os = "linux")]
fn require_no_acl(fd: &rustix::fd::OwnedFd) -> io::Result<()> {
    match rustix::fs::fgetxattr_query(fd, "system.posix_acl_access") {
        Err(rustix::io::Errno::NODATA) => Ok(()),
        Err(rustix::io::Errno::OPNOTSUPP) => Err(io::Error::other(
            "cannot check access lists on this filesystem",
        )),
        Err(e) => Err(e.into()),
        Ok(_) => Err(io::Error::other(
            "extended access list on the socket folder",
        )),
    }
}

#[cfg(target_os = "macos")]
fn require_no_acl(fd: &rustix::fd::OwnedFd) -> io::Result<()> {
    use libc::{c_int, c_void};
    use std::os::fd::AsRawFd;
    unsafe extern "C" {
        fn acl_get_fd_np(fd: c_int, kind: c_int) -> *mut c_void;
        fn acl_free(acl: *mut c_void) -> c_int;
    }
    // SAFETY: ACL_TYPE_EXTENDED from Darwin sys/acl.h. The borrowed descriptor
    // stays open. Free every returned ACL, including an empty allocation.
    unsafe {
        let acl = acl_get_fd_np(fd.as_raw_fd(), 0x100);
        if !acl.is_null() {
            acl_free(acl);
            return Err(io::Error::other(
                "extended access list on the socket folder",
            ));
        }
        // On APFS an existing open directory without an ACL gives ENOENT.
        // Do not treat a detached directory or an unsupported query as empty.
        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(libc::ENOENT) || rustix::fs::fstat(fd)?.st_nlink == 0 {
            return Err(err);
        }
    }
    Ok(())
}

fn node(path: &Path) -> io::Result<(u64, u64)> {
    use rustix::fs::{fstat, open, openat, statat, AtFlags, FileType, Mode, OFlags};
    let parent = path.parent().ok_or_else(unexpected)?;
    let leaf = path.file_name().ok_or_else(unexpected)?;
    let uid = rustix::process::geteuid().as_raw();
    let named = format!("tmux-{uid}");
    if !path.is_absolute()
        || parent.file_name() != Some(named.as_ref())
        || path
            .as_os_str()
            .as_bytes()
            .split(|b| *b == b'/')
            .skip(1)
            .any(|part| matches!(part, b"" | b"." | b".."))
    {
        return Err(io::Error::other("invalid socket path"));
    }
    let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY;
    let mut dir = open("/", flags, Mode::empty())?;
    let mut position = PathBuf::from("/");
    #[cfg(target_os = "linux")]
    let shared = Path::new("/tmp");
    #[cfg(target_os = "macos")]
    let shared = Path::new("/private/tmp");
    #[cfg(target_os = "macos")]
    if path.starts_with("/tmp") {
        return Err(io::Error::other(
            "use the physical socket path under /private/tmp",
        ));
    }
    for component in parent.strip_prefix("/").map_err(|_| unexpected())? {
        let below_shared = position == shared;
        position.push(component);
        dir = openat(&dir, component, flags, Mode::empty())?;
        let info = fstat(&dir)?;
        let mode = info.st_mode as u32;
        // On macOS check ACLs here and at the first private directory below
        // shared tmp. Other ancestors are checked by owner and mode only.
        if position == parent || below_shared {
            if info.st_uid != uid || mode & 0o7777 != 0o700 {
                return Err(io::Error::other("socket folder must be private (0700)"));
            }
            require_no_acl(&dir)?;
        } else {
            if position == shared {
                if info.st_uid != 0 || mode & 0o1000 == 0 {
                    return Err(unexpected());
                }
            } else if (info.st_uid != 0 && info.st_uid != uid) || mode & 0o022 != 0 {
                return Err(io::Error::other("untrusted parent of socket folder"));
            }
        }
    }
    let info = statat(&dir, leaf, AtFlags::SYMLINK_NOFOLLOW)?;
    if FileType::from_raw_mode(info.st_mode) != FileType::Socket || info.st_uid != uid {
        return Err(unexpected());
    }
    Ok((info.st_dev as u64, info.st_ino as u64))
}

// Test-only identity control. A site list must go through inventory.
#[cfg(test)]
fn measure(path: &Path) -> io::Result<Instance> {
    let before = node(path)?;
    let timeout = Duration::from_secs(3);
    let end = Instant::now() + timeout;
    let stream = connect(path, timeout)?;
    let pid = peer(&stream)?;
    let started = birth(pid)?;
    let request =
        hello(&["display-message", "-p", "#{pid} #{start_time}"]).ok_or_else(unexpected)?;
    let reply = Line { stream, end }
        .run(&request, None)?
        .ok_or_else(unexpected)?;
    if reply.code != 0 || !reply.err.is_empty() || birth(pid)? != started || node(path)? != before {
        return Err(unexpected());
    }
    let text = std::str::from_utf8(&reply.out).map_err(|_| unexpected())?;
    let mut fields = text.split_ascii_whitespace();
    let claimed = fields.next().and_then(|s| s.parse::<u32>().ok());
    let tmux_start = fields
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|t| *t != 0)
        .ok_or_else(unexpected)?;
    if claimed != Some(pid) || fields.next().is_some() {
        return Err(unexpected());
    }
    Ok(Instance {
        pid,
        birth: started,
        tmux_start,
        node: before,
    })
}

/// A place that whoever runs a trial by hand names. No setting of KOVAN.
#[cfg(test)]
fn given(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap())
}

#[test]
#[ignore = "requires the absolute path of a reviewed tmux and an unused private test folder"]
fn endpoint_replacement() {
    use std::{env, os::unix::fs::DirBuilderExt, process::Command};
    let executable = given("TRIAL_TMUX");
    let home = given("TRIAL_HOME");
    assert!(executable.is_absolute() && executable.is_file());
    assert!(home.is_absolute() && home.starts_with(env::temp_dir()));
    fs::DirBuilder::new().mode(0o700).create(&home).unwrap();
    let directory = home.join(format!("tmux-{}", rustix::process::geteuid().as_raw()));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&directory)
        .unwrap();
    let socket = directory.join("server");
    let call = |args: &[&str]| {
        let result = Command::new(&executable)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &home)
            .env("SHELL", "/bin/sh")
            .env("TERM", "xterm-256color")
            .current_dir(&home)
            .arg("-S")
            .arg(&socket)
            .args(["-f", "/dev/null"])
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result.stderr);
        String::from_utf8(result.stdout).unwrap()
    };
    let one = || {
        call(&[
            "new-session",
            "-d",
            "-s",
            "proof",
            "-x",
            "97",
            "-y",
            "33",
            "/bin/sleep",
            "90",
        ]);
        let fields = ["list-panes","-a","-F","#{pid} #{session_name} #{session_attached} #{pane_pid} #{window_width} #{window_height}"];
        let before = call(&fields);
        assert_eq!(before.lines().count(), 1);
        assert!(before.contains(" proof 0 ") && before.ends_with(" 97 33\n"));
        let first = measure(&socket);
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).unwrap();
        let denied = measure(&socket).unwrap_err();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        #[cfg(target_os = "linux")]
        let (tool, add, restore) = (
            "/usr/bin/setfacl",
            &["-m", "u:0:---,m:---"][..],
            &["-b"][..],
        );
        #[cfg(target_os = "macos")]
        let (tool, add, restore) = (
            "/bin/chmod",
            &["+a", "everyone deny delete"][..],
            &["-a", "everyone deny delete"][..],
        );
        let change = |args: &[&str]| {
            Command::new(tool)
                .args(args)
                .arg(&directory)
                .status()
                .unwrap()
                .success()
        };
        assert!(change(add));
        let with_acl = measure(&socket);
        assert!(change(restore));
        let second = measure(&socket);
        assert_eq!(before, call(&fields));
        assert_eq!(call(&["list-clients", "-F", "#{client_pid}"]), "");
        call(&["kill-session", "-t", "=proof"]);
        assert_eq!(denied.to_string(), "socket folder must be private (0700)");
        assert_eq!(
            with_acl.unwrap_err().to_string(),
            "extended access list on the socket folder"
        );
        println!("refused 0755 and extended ACL, rechecked after restoring 0700");
        let view = first.unwrap();
        assert_eq!(view.compare(&second.unwrap()), Continuity::Same);
        assert!(before.starts_with(&format!("{} ", view.pid)));
        println!("observed {view:?}, unchanged pane and dimensions, zero attached clients");
        view
    };
    assert!(measure(&socket).is_err());
    let first = one();
    let deadline = Instant::now() + Duration::from_secs(5);
    while birth(first.pid).ok() == Some(first.birth) {
        assert!(Instant::now() < deadline, "first server is still present");
        std::thread::sleep(Duration::from_millis(20));
    }
    let second = one();
    assert_ne!(first.pid, second.pid);
    assert_eq!(first.compare(&second), Continuity::Replaced);
    println!("same path, new server, invalidate the previous selection");
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
struct Panel {
    session: String,
    session_id: u32,
    window: u32,
    pane: u32,
    // Retained and empty panes have no live process to target.
    process: Option<std::num::NonZeroU32>,
}

fn pane_process(dead: u32, pid: u32) -> io::Result<Option<std::num::NonZeroU32>> {
    // tmux 3.4 can report the former PID of a retained pane. The dead
    // flag wins. A pane created with an empty command has no PID either.
    match dead {
        0 => Ok(std::num::NonZeroU32::new(pid)),
        1 => Ok(None),
        _ => Err(unexpected()),
    }
}

#[test]
fn retained_process_is_never_a_target() {
    assert_eq!(pane_process(0, 42).unwrap().unwrap().get(), 42);
    assert_eq!(pane_process(0, 0).unwrap(), None);
    assert_eq!(pane_process(1, 0).unwrap(), None);
    assert_eq!(pane_process(1, 42).unwrap(), None);
    assert!(pane_process(2, 42).is_err());
}

// This is the only site read. Never accept an optional grant or dispatch
// through ask(): a program fallback would open an unchecked second stream.
fn inventory(path: &Path) -> Result<(Instance, Vec<Panel>), RefreshError> {
    let requested = path
        .to_str()
        .ok_or_else(|| RefreshError::Unavailable(unexpected()))?;
    use crate::mux::machines::{Operator, SiteLabels};
    let grant = match Operator::site_labels(requested).map_err(RefreshError::Unavailable)? {
        SiteLabels::Granted(grant) => grant,
        SiteLabels::Denied(reason) => return Err(RefreshError::NoGrant(reason)),
    };
    read_granted(&grant).map_err(RefreshError::Unavailable)
}

fn read_granted(grant: &crate::mux::machines::Operator) -> io::Result<(Instance, Vec<Panel>)> {
    let requested = grant.site_socket();
    let path = Path::new(requested);
    let here = node(path)?;
    let timeout = Duration::from_secs(3);
    let end = Instant::now() + timeout;
    let stream = connect(path, timeout)?;
    let pid = peer(&stream)?;
    let started = birth(pid)?;
    // One row per pane, no titles, command lines or screen data. Quoted
    // session names outside the grant's simple alphabet cannot match.
    // list-panes -a still needs a current target. The -F condition is a
    // tmux format, never an OS shell command. Both arguments are constants.
    let list = "list-panes -a -F '#{pid} #{start_time} #{session_id} #{window_id} #{pane_id} #{pane_dead} #{?pane_pid,#{pane_pid},0}\t#{q:session_name}'";
    // One tmux protocol request on one peer-checked stream. The first line
    // identifies even a running server with no sessions (exit-empty off).
    let request = hello(&[
        "display-message",
        "-p",
        "#{pid} #{start_time} #{server_sessions}",
        ";",
        "if-shell",
        "-F",
        "#{server_sessions}",
        list,
    ])
    .ok_or_else(unexpected)?;
    let reply = Line { stream, end }
        .run(&request, None)?
        .ok_or_else(unexpected)?;
    if reply.code != 0 || !reply.err.is_empty() || birth(pid)? != started || node(path)? != here {
        return Err(unexpected());
    }
    let data = std::str::from_utf8(&reply.out).map_err(|_| unexpected())?;
    let mut lines = data.strip_suffix('\n').ok_or_else(unexpected)?.split('\n');
    let (reported, rest) = lines
        .next()
        .and_then(|s| s.split_once(' '))
        .ok_or_else(unexpected)?;
    let (time, count) = rest.split_once(' ').ok_or_else(unexpected)?;
    let expected = count.parse::<usize>().map_err(|_| unexpected())?;
    let tmux_start = time.parse::<u64>().map_err(|_| unexpected())?;
    if reported.parse::<u32>() != Ok(pid) || tmux_start == 0 {
        return Err(unexpected());
    }
    let mut allowed = Vec::new();
    let mut sessions = std::collections::HashSet::new();
    for line in lines {
        let (prefix, session) = line.split_once('\t').ok_or_else(unexpected)?;
        let mut fields = prefix.split(' ');
        if fields.next() != Some(reported) || fields.next() != Some(time) {
            return Err(unexpected());
        }
        let mut number = |symbol: &str| -> io::Result<u32> {
            fields
                .next()
                .and_then(|s| s.strip_prefix(symbol))
                .and_then(|s| s.parse().ok())
                .ok_or_else(unexpected)
        };
        let (session_id, window, pane) = (number("$")?, number("@")?, number("%")?);
        let process = pane_process(number("")?, number("")?)?;
        if fields.next().is_some() || session.is_empty() || session.chars().any(char::is_control) {
            return Err(unexpected());
        }
        sessions.insert(session_id);
        if grant.lists(requested, session) {
            allowed.push(Panel {
                session: session.into(),
                session_id,
                window,
                pane,
                process,
            });
        }
    }
    if sessions.len() != expected {
        return Err(unexpected());
    }
    let identity = Instance {
        pid,
        birth: started,
        tmux_start,
        node: here,
    };
    Ok((identity, allowed))
}

#[test]
#[ignore = "install only the test binary in an empty private trial root"]
fn granted_inventory() {
    use std::{
        env,
        io::Write,
        os::unix::fs::{DirBuilderExt, OpenOptionsExt},
        process::Command,
    };
    let root = given("TRIAL_INSTALL");
    assert!(root.is_absolute() && root.starts_with(env::temp_dir()));
    assert_eq!(env::current_exe().unwrap(), root.join("bin/probe"));
    let executable = given("TRIAL_TMUX");
    assert!(executable.is_absolute() && executable.is_file());
    let directory = root.join(format!("tmux-{}", rustix::process::geteuid().as_raw()));
    for d in [root.join("lib"), root.join("lib/kovan"), directory.clone()] {
        fs::DirBuilder::new().mode(0o700).create(d).unwrap();
    }
    let socket = directory.join("server");
    let grant = root.join("lib/kovan/machine-operator.toml");
    let issue = |path: &Path, label: &str, keyboard: bool| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&grant)
            .unwrap();
        writeln!(
            file,
            "socket = {:?}\nsessions = [{:?}]\nkeyboard = {}",
            path.to_str().unwrap(),
            label,
            keyboard
        )
        .unwrap();
    };
    let withdraw = |suffix: &str| fs::rename(&grant, root.join(suffix)).unwrap();
    let tmux = |args: &[&str]| {
        let result = Command::new(&executable)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &root)
            .env("SHELL", "/bin/sh")
            .env("TERM", "xterm-256color")
            .current_dir(&root)
            .arg("-S")
            .arg(&socket)
            .args(["-f", "/dev/null"])
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result.stderr);
        String::from_utf8(result.stdout).unwrap()
    };
    let start = |name: &str| {
        tmux(&[
            "new-session",
            "-d",
            "-s",
            name,
            "-x",
            "97",
            "-y",
            "33",
            "/bin/sleep",
            "90",
        ]);
    };
    start("visible");
    start("hidden");
    let query = [
        "list-panes",
        "-a",
        "-F",
        "#{pid} #{session_name} #{session_attached} #{pane_pid} #{window_width} #{window_height}",
    ];
    let before = tmux(&query);
    assert_eq!(before.lines().count(), 2);
    let none = inventory(&socket);
    issue(&directory.join("other"), "visible", true);
    let wrong = inventory(&socket);
    withdraw("wrong");
    issue(&socket, "absent", false);
    let empty = inventory(&socket);
    withdraw("absent");
    issue(&socket, "visible", false);
    let labels = inventory(&socket);
    withdraw("labels");
    let revoked = inventory(&socket);
    let denied = refresh(&socket, &labels.as_ref().unwrap().0);
    issue(&socket, "visible", true);
    let with_keys = inventory(&socket);
    // Make tmux recreate the socket. Retain the old node so the allocator
    // cannot give back its inode. Never signal a PID found by name.
    let original = with_keys.as_ref().unwrap().0;
    assert_eq!(
        refresh(&socket, &original).unwrap(),
        with_keys.as_ref().unwrap().1
    );
    assert!(before
        .lines()
        .all(|row| row.starts_with(&format!("{} ", original.pid))));
    assert_eq!(measure(&socket).unwrap(), original);
    assert!(original.pid > 1 && birth(original.pid).unwrap() == original.birth);
    fs::rename(&socket, directory.join("retained")).unwrap();
    rustix::process::kill_process(
        rustix::process::Pid::from_raw(original.pid.try_into().unwrap()).unwrap(),
        rustix::process::Signal::USR1,
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while !socket.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let recreated = inventory(&socket);
    let accepted_after_recreation = refresh(&socket, &original);
    let unchanged =
        before == tmux(&query) && tmux(&["list-clients", "-F", "#{client_pid}"]).is_empty();
    let finish = |target: &str| {
        tmux(&["set-option", "-w", "-t", target, "remain-on-exit", "on"]);
        tmux(&["respawn-pane", "-k", "-t", target, "/bin/true"]);
        let limit = Instant::now() + Duration::from_secs(4);
        while tmux(&["list-panes", "-t", target, "-F", "#{pane_dead}"]).trim() != "1" {
            assert!(Instant::now() < limit, "test pane did not end");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    finish("=hidden:");
    let hidden_ended = inventory(&socket);
    // A pane created with an empty command has no process, but is not dead.
    tmux(&["split-window", "-d", "-t", "=hidden:", ""]);
    let hidden_panes = tmux(&[
        "list-panes",
        "-t",
        "=hidden:",
        "-F",
        "#{pane_dead} #{?pane_pid,#{pane_pid},0}",
    ]);
    let hidden_empty = inventory(&socket);
    finish("=visible:");
    let visible_ended = inventory(&socket);
    tmux(&["kill-session", "-t", "=hidden"]);
    tmux(&["set-option", "-s", "exit-empty", "off"]);
    tmux(&["kill-session", "-t", "=visible"]);
    let idle_server = inventory(&socket);
    tmux(&["set-option", "-s", "exit-empty", "on"]);
    let limit = Instant::now() + Duration::from_secs(4);
    while birth(original.pid).ok() == Some(original.birth) {
        assert!(Instant::now() < limit, "empty server did not retire");
        std::thread::sleep(Duration::from_millis(20));
    }
    start("visible");
    let next = inventory(&socket);
    let accepted_after_restart = refresh(&socket, &original);
    tmux(&["kill-session", "-t", "=visible"]);
    println!("no grant refused {}, wrong path refused {}, revoked refused {}, listed {:?}, unchanged {unchanged}",
        none.is_err(),wrong.is_err(),revoked.is_err(),labels);
    assert!(none.is_err() && wrong.is_err() && revoked.is_err());
    assert!(matches!(denied, Err(RefreshError::NoGrant(_))));
    assert!(unchanged);
    assert!(empty.unwrap().1.is_empty());
    let (a, rows) = labels.unwrap();
    println!("hidden ended {hidden_ended:?}, visible ended {visible_ended:?}, empty server {idle_server:?}");
    assert_eq!(hidden_ended.unwrap().1, rows);
    assert_eq!(hidden_panes.lines().count(), 2);
    assert!(hidden_panes.lines().any(|line| line == "0 0"));
    assert_eq!(hidden_empty.unwrap().1, rows);
    let ended = visible_ended.unwrap().1;
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].session, "visible");
    assert!(ended[0].process.is_none());
    assert!(idle_server.unwrap().1.is_empty());
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].session, "visible");
    assert!(before.contains(&format!(
        "{} visible 0 {} 97 33",
        a.pid,
        rows[0].process.unwrap()
    )));
    assert_eq!(with_keys.unwrap(), (a, rows));
    assert_eq!(
        a.compare(&recreated.unwrap().0),
        Continuity::SocketRecreated
    );
    assert_eq!(a.compare(&next.unwrap().0), Continuity::Replaced);
    println!(
        "recreated refused {}, replaced refused {}",
        accepted_after_recreation.is_err(),
        accepted_after_restart.is_err()
    );
    assert!(matches!(
        accepted_after_recreation,
        Err(RefreshError::SocketRecreated)
    ));
    assert!(matches!(
        accepted_after_restart,
        Err(RefreshError::Replaced)
    ));
}

#[test]
fn first_directory_below_shared_tmp_is_private() {
    use std::os::unix::{
        fs::{DirBuilderExt, PermissionsExt},
        net::UnixListener,
    };
    #[cfg(target_os = "linux")]
    let shared = Path::new("/tmp");
    #[cfg(target_os = "macos")]
    let shared = Path::new("/private/tmp");
    let first = shared.join(format!("kv-dir-trial-{}", std::process::id()));
    let parent = first.join(format!("tmux-{}", rustix::process::geteuid().as_raw()));
    fs::DirBuilder::new().mode(0o700).create(&first).unwrap();
    fs::DirBuilder::new().mode(0o700).create(&parent).unwrap();
    let socket = parent.join("s");
    let listener = UnixListener::bind(&socket).unwrap();
    let allowed = node(&socket);
    fs::set_permissions(&first, fs::Permissions::from_mode(0o755)).unwrap();
    let rejected = node(&socket);
    fs::set_permissions(&first, fs::Permissions::from_mode(0o700)).unwrap();
    let restored = node(&socket);
    drop(listener);
    fs::remove_file(&socket).unwrap();
    fs::remove_dir(&parent).unwrap();
    fs::remove_dir(&first).unwrap();
    assert_eq!(restored.unwrap(), allowed.unwrap());
    assert!(rejected.is_err(), "0755 directly below shared tmp admitted");
}

#[derive(Debug)]
enum RefreshError {
    NoGrant(String),
    Unavailable(io::Error),
    SocketRecreated,
    Replaced,
}

fn refresh(path: &Path, previous: &Instance) -> Result<Vec<Panel>, RefreshError> {
    let (now, rows) = inventory(path)?;
    match previous.compare(&now) {
        Continuity::Same => Ok(rows),
        Continuity::SocketRecreated => Err(RefreshError::SocketRecreated),
        Continuity::Replaced => Err(RefreshError::Replaced),
    }
}

impl Instance {
    // Keep the kernel clocks and inode out of any JSON floating-point conversion.
    // This is a continuity check only. Every read independently loads the grant.
    fn token(&self) -> String {
        format!(
            "v1.{}.{}.{}.{}.{}",
            self.pid, self.birth, self.tmux_start, self.node.0, self.node.1
        )
    }

    fn parse(token: &str) -> io::Result<Self> {
        let invalid = || io::Error::other("invalid site instance");
        if token.len() > 100 {
            return Err(invalid());
        }
        let mut fields = token.strip_prefix("v1.").ok_or_else(invalid)?.split('.');
        let mut number = || {
            fields
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .ok_or_else(invalid)
        };
        let instance = Self {
            pid: u32::try_from(number()?).map_err(|_| invalid())?,
            birth: number()?,
            tmux_start: number()?,
            node: (number()?, number()?),
        };
        if instance.pid == 0
            || instance.birth == 0
            || instance.tmux_start == 0
            || instance.token() != token
        {
            return Err(invalid());
        }
        Ok(instance)
    }
}

pub(in crate::mux) fn list(path: &Path, args: &[&str]) -> io::Result<()> {
    let response = match args {
        [] => inventory(path),
        ["--expect", token] => {
            let previous = Instance::parse(token)?;
            refresh(path, &previous).map(|rows| (previous, rows))
        }
        _ => return Err(io::Error::other("expected --json [--expect INSTANCE]")),
    };
    let (instance, panels) = match response {
        Ok(value) => value,
        Err(RefreshError::Unavailable(e)) => {
            return Err(io::Error::other(format!("site unavailable: {e}")))
        }
        Err(RefreshError::NoGrant(reason)) => {
            eprintln!("kovan: no matching site grant: {reason}");
            std::process::exit(5);
        }
        Err(RefreshError::SocketRecreated) => {
            eprintln!("kovan: site socket recreated: select it again");
            std::process::exit(4);
        }
        Err(RefreshError::Replaced) => {
            eprintln!("kovan: site replaced: select it again");
            std::process::exit(3);
        }
    };
    #[derive(serde::Serialize)]
    struct List {
        schema: &'static str,
        instance: String,
        panels: Vec<Panel>,
    }
    serde_json::to_writer(
        io::stdout().lock(),
        &List {
            schema: "kovan.site-list.v1",
            instance: instance.token(),
            panels,
        },
    )?;
    Ok(())
}

#[test]
#[ignore = "install only the test binary in an empty private trial root"]
fn unavailable_endpoint() {
    use std::{
        env,
        io::Write,
        net::Shutdown,
        os::unix::{
            fs::{DirBuilderExt, OpenOptionsExt},
            net::UnixListener,
        },
    };
    let root = given("TRIAL_INSTALL");
    assert!(root.is_absolute() && root.starts_with(env::temp_dir()));
    assert_eq!(env::current_exe().unwrap(), root.join("bin/probe"));
    let directory = root.join(format!("tmux-{}", rustix::process::geteuid().as_raw()));
    for d in [root.join("lib"), root.join("lib/kovan"), directory.clone()] {
        fs::DirBuilder::new().mode(0o700).create(d).unwrap();
    }
    let socket = directory.join("server");
    let grant = root.join("lib/kovan/machine-operator.toml");
    let issue = |path: &Path| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&grant)
            .unwrap();
        writeln!(
            file,
            "socket = {:?}\nsessions = ['visible']\nkeyboard = false",
            path.to_str().unwrap()
        )
        .unwrap();
    };
    let listener = UnixListener::bind(&socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    for label in ["absent", "wrong"] {
        if label == "wrong" {
            issue(&directory.join("other"));
        }
        assert!(inventory(&socket).is_err());
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        println!("{label} grant, zero connections");
    }
    fs::rename(&grant, root.join("wrong")).unwrap();
    issue(&socket);
    let not_tmux = std::thread::spawn(move || {
        let limit = Instant::now() + Duration::from_secs(4);
        while Instant::now() < limit {
            if let Ok((stream, _)) = listener.accept() {
                stream.shutdown(Shutdown::Both).unwrap();
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no positive connection control");
    });
    assert!(inventory(&socket).is_err());
    not_tmux.join().unwrap();
    println!("non-tmux listener refused");
    let full = directory.join("full");
    fs::rename(&grant, root.join("first")).unwrap();
    issue(&full);
    use rustix::net::{socket as open, AddressFamily, SocketAddrUnix, SocketType};
    let waiting = open(AddressFamily::UNIX, SocketType::STREAM, None).unwrap();
    rustix::net::bind(&waiting, &SocketAddrUnix::new(&full).unwrap()).unwrap();
    // Darwin may use the system default when zero is requested.
    rustix::net::listen(&waiting, 1).unwrap();
    let mut held = Vec::new();
    for _ in 0..8 {
        match connect(&full, Duration::from_millis(100)) {
            Ok(stream) => held.push(stream),
            Err(_) => break,
        }
    }
    assert!(!held.is_empty() && held.len() < 8);
    let now = Instant::now();
    let result = inventory(&full);
    println!(
        "full queue, {} held, elapsed {:?}, result {:?}",
        held.len(),
        now.elapsed(),
        result
    );
    assert!(result.is_err() && now.elapsed() < Duration::from_secs(5));
}
