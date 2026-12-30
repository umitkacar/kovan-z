//! The site protocol runs in a separate installed CLI. Never use a real grant.
#![cfg(any(target_os = "linux", target_os = "macos"))]
mod common;

use std::{
    fs,
    io::{self, Write},
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
        net::UnixListener,
    },
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};
use wait_timeout::ChildExt;

struct Site {
    root: common::Root,
    socket: PathBuf,
}

impl Site {
    fn new() -> Self {
        let ground = std::env::temp_dir().canonicalize().unwrap();
        // KOVAN refuses a socket below a folder that others may write, and every row would be red for that alone.
        for folder in ground.ancestors() {
            let mode = fs::metadata(folder).unwrap().permissions().mode();
            assert!(
                mode & 0o022 == 0 || mode & 0o1000 != 0,
                "others may write {}: set TMPDIR to a folder without such a parent",
                folder.display()
            );
        }
        let root = ground.join(format!("ks-{}-{}", std::process::id(), common::next_id()));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let root = common::Root(root);
        for child in ["bin", "lib", "lib/kovan"] {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(root.0.join(child))
                .unwrap();
        }
        // Keep the writable descriptor in the copier alone. A concurrent
        // fork in this process must not inherit it and cause ETXTBSY.
        let copy = Command::new("/bin/cp")
            .arg(env!("CARGO_BIN_EXE_kovan"))
            .arg(root.0.join("bin/kovan"))
            .status()
            .unwrap();
        assert!(copy.success(), "copy test executable: {copy}");
        // macOS looks at a new program at its first start, one after the other; no clock runs here.
        let first = Command::new(root.0.join("bin/kovan"))
            .arg("--version")
            .output()
            .unwrap();
        assert!(first.status.success(), "{first:?}");
        let socket = common::own_socket(&root.0, "server");
        Self { root, socket }
    }

    fn grant(&self, path: &Path, session: &str) {
        let mut file = fs::OpenOptions::new()
            .mode(0o600)
            .create(true)
            .truncate(true)
            .write(true)
            .open(self.root.0.join("lib/kovan/machine-operator.toml"))
            .unwrap();
        writeln!(
            file,
            "socket = {:?}\nsessions = [{session:?}]\nkeyboard = false",
            path.to_str().unwrap()
        )
        .unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut child = Command::new(self.root.0.join("bin/kovan"))
            .env_clear()
            .env("HOME", &self.root.0)
            .env("PATH", "/usr/bin:/bin")
            .current_dir(&self.root.0)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if child
            .wait_timeout(Duration::from_secs(6))
            .unwrap()
            .is_none()
        {
            let _ = child.kill();
            child.wait().unwrap();
            panic!("site list did not return");
        }
        child.wait_with_output().unwrap()
    }

    fn list(&self) -> Output {
        self.run(&[
            "-S",
            self.socket.to_str().unwrap(),
            "operator-site-list",
            "--json",
        ])
    }
}

fn unavailable(out: Output) {
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let text = String::from_utf8(out.stderr).unwrap();
    assert!(text.starts_with("kovan: site unavailable: "), "{text:.100}");
}

fn no_grant(site: &Site, out: Output, why: &str) {
    assert_eq!(out.status.code(), Some(5), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let grant = site.root.0.join("lib/kovan/machine-operator.toml");
    let expected = format!(
        "kovan: no matching site grant: {why}: {}\n",
        grant.display()
    );
    assert_eq!(String::from_utf8(out.stderr).unwrap(), expected);
}

#[test]
fn no_grant_is_distinct_from_an_unavailable_socket() {
    let site = Site::new();
    no_grant(&site, site.list(), "file missing");
    site.grant(&site.socket, "visible");
    unavailable(site.list());
    let file = site.root.0.join("lib/kovan/machine-operator.toml");
    fs::write(&file, b"not a grant").unwrap();
    unavailable(site.list());
}

fn rejected_before_connect(mode: u32, empty: bool) {
    let site = Site::new();
    let listener = UnixListener::bind(&site.socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    site.grant(&site.socket, "visible");
    let file = site.root.0.join("lib/kovan/machine-operator.toml");
    if empty {
        fs::write(
            &file,
            format!(
                "socket = {:?}\nsessions = []\nkeyboard = false\n",
                site.socket.to_str().unwrap()
            ),
        )
        .unwrap();
    }
    fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
    let first = site.list();
    let refresh = site.run(&[
        "-S",
        site.socket.to_str().unwrap(),
        "operator-site-list",
        "--json",
        "--expect",
        "v1.1.1.1.1.1",
    ]);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    println!(
        "mode {mode:o}, empty {empty}, initial {:?}, refresh {:?}, zero connections",
        first.status.code(),
        refresh.status.code()
    );
    let reason = match (mode, empty) {
        (0, false) => "cannot read file",
        (0o644, false) => "expected a private operator file",
        (0o600, true) => "no sessions configured",
        _ => panic!("unrecognized test case"),
    };
    no_grant(&site, first, reason);
    no_grant(&site, refresh, reason);
}

#[test]
fn unreadable_grant_makes_no_connection() {
    rejected_before_connect(0o000, false);
}

#[test]
fn non_private_grant_makes_no_connection() {
    rejected_before_connect(0o644, false);
}

#[test]
fn empty_grant_makes_no_connection() {
    rejected_before_connect(0o600, true);
}

#[test]
fn grant_refusal_precedes_socket_validation() {
    let site = Site::new();
    fs::write(&site.socket, b"not a socket").unwrap();
    no_grant(&site, site.list(), "file missing");
    site.grant(&site.socket, "visible");
    unavailable(site.list());
}

fn answer(out: Output) -> serde_json::Value {
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn granted_list_and_refresh() {
    let site = Site::new();
    let socket = site.socket.to_str().unwrap();
    // A failed assertion must not leave either disposable session behind.
    struct Sessions<'a>(&'a str);
    impl Drop for Sessions<'_> {
        fn drop(&mut self) {
            if Path::new(self.0).exists() {
                for name in ["=hidden", "=visible"] {
                    let _ = Command::new("tmux")
                        .env_clear()
                        .env("PATH", std::env::var_os("PATH").unwrap())
                        .args([
                            "-N",
                            "-S",
                            self.0,
                            "-f",
                            "/dev/null",
                            "kill-session",
                            "-t",
                            name,
                        ])
                        .output();
                }
            }
        }
    }
    let _sessions = Sessions(socket);
    let tmux = |args: &[&str]| {
        let result = Command::new("tmux")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &site.root.0)
            .env("SHELL", "/bin/sh")
            .env("TERM", "xterm-256color")
            .current_dir(&site.root.0)
            .args(["-S", socket, "-f", "/dev/null"])
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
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
            "30",
        ]);
    };
    start("visible");
    start("hidden");
    let query = [
        "list-panes",
        "-a",
        "-F",
        "#{pid} #{session_name} #{pane_pid} #{session_attached} #{window_width} #{window_height}",
    ];
    let before = tmux(&query);
    assert_eq!(before.lines().count(), 2);
    let server = before
        .split_whitespace()
        .next()
        .unwrap()
        .parse::<i32>()
        .unwrap();
    assert!(server > 1);
    let pid = rustix::process::Pid::from_raw(server).unwrap();
    site.grant(&site.socket, "visible");
    let first = answer(site.list());
    let id = first["instance"].as_str().unwrap();
    let refresh = |value: &str| {
        site.run(&[
            "-S",
            socket,
            "operator-site-list",
            "--json",
            "--expect",
            value,
        ])
    };
    assert_eq!(first["schema"], "kovan.site-list.v1");
    assert_eq!(first["panels"].as_array().unwrap().len(), 1);
    let panel = &first["panels"][0];
    assert_eq!(panel["session"], "visible");
    assert!(before.contains(&format!(" visible {} 0 97 33", panel["process"])));
    assert!(!first.to_string().contains("hidden"));
    assert_eq!(answer(refresh(id)), first);
    // Simulate a stale saved inode, not a server restart. The module test
    // granted_inventory also exercises actual socket recreation via SIGUSR1.
    let (prefix, inode) = id.rsplit_once('.').unwrap();
    let stale = refresh(&format!("{prefix}.{}", inode.parse::<u64>().unwrap() ^ 1));
    assert_eq!(stale.status.code(), Some(4));
    assert!(stale.stdout.is_empty());
    assert!(String::from_utf8(stale.stderr)
        .unwrap()
        .starts_with("kovan: site socket recreated:"));
    for bad in [
        refresh("bogus"),
        site.run(&["operator-site-list", "--json"]),
        site.run(&["-L", "server", "operator-site-list", "--json"]),
        site.run(&[
            "-S",
            socket,
            "operator-site-list",
            "--json",
            "--interactive",
        ]),
    ] {
        assert!(!bad.status.success() && bad.stdout.is_empty(), "{bad:?}");
    }
    site.grant(&site.socket, "absent");
    assert_eq!(answer(refresh(id))["panels"], serde_json::json!([]));
    site.grant(&site.socket.with_file_name("different"), "visible");
    no_grant(&site, refresh(id), "different socket");
    let grant = site.root.0.join("lib/kovan/machine-operator.toml");
    fs::rename(grant, site.root.0.join("withdrawn")).unwrap();
    no_grant(&site, refresh(id), "file missing");
    site.grant(&site.socket, "visible");
    assert_eq!(tmux(&query), before);
    assert!(tmux(&["list-clients", "-F", "#{client_pid}"]).is_empty());
    // tmux 3.4 retains the exited PID, while newer versions clear it.
    // Neither shape can make a hidden session break the visible list.
    tmux(&["set-option", "-w", "-t", "=hidden:", "remain-on-exit", "on"]);
    tmux(&["respawn-pane", "-k", "-t", "=hidden:", "/bin/true"]);
    let limit = Instant::now() + Duration::from_secs(4);
    loop {
        let state = tmux(&[
            "list-panes",
            "-t",
            "=hidden:",
            "-F",
            "#{pane_dead} [#{pane_pid}]",
        ]);
        if state.starts_with("1 ") {
            println!("retained panel: {}", state.trim_end());
            break;
        }
        assert!(Instant::now() < limit, "disposable pane did not end");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(answer(refresh(id)), first);
    site.grant(&site.socket, "hidden");
    let ended = answer(refresh(id));
    assert_eq!(ended["panels"].as_array().unwrap().len(), 1);
    assert_eq!(ended["panels"][0]["session"], "hidden");
    assert!(ended["panels"][0].get("process").unwrap().is_null());
    site.grant(&site.socket, "visible");
    tmux(&["kill-session", "-t", "=hidden"]);
    tmux(&["kill-session", "-t", "=visible"]);
    // Closing the last session can return while the server still accepts
    // new sessions. Require an actual process exit before testing replacement.
    let deadline = Instant::now() + Duration::from_secs(5);
    while rustix::process::test_kill_process(pid) != Err(rustix::io::Errno::SRCH) {
        assert!(Instant::now() < deadline, "first server is still present");
        std::thread::sleep(Duration::from_millis(20));
    }
    start("visible");
    let replacement = refresh(id);
    let next = answer(site.list());
    tmux(&["kill-session", "-t", "=visible"]);
    assert_ne!(next["instance"], id);
    assert_eq!(replacement.status.code(), Some(3));
    assert!(replacement.stdout.is_empty());
    assert!(String::from_utf8(replacement.stderr)
        .unwrap()
        .starts_with("kovan: site replaced:"));
}

#[test]
fn wrong_listener() {
    let site = Site::new();
    let listener = UnixListener::bind(&site.socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    let missing = site.list();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    site.grant(&site.socket.with_file_name("different"), "visible");
    let wrong = site.list();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    site.grant(&site.socket, "visible");
    let observer = std::thread::spawn(move || {
        let mut count = 0;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(1) {
            match listener.accept() {
                Ok((stream, _)) => {
                    count += 1;
                    drop(stream);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                Err(e) => panic!("{e}"),
            }
        }
        (listener, count)
    });
    let refused = site.list();
    let (listener, count) = observer.join().unwrap();
    assert_eq!(
        count, 1,
        "expected exactly one attempt after a matching grant"
    );
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    no_grant(&site, missing, "file missing");
    no_grant(&site, wrong, "different socket");
    unavailable(refused);
}

#[test]
fn full_queue() {
    use rustix::net::{self, AddressFamily, SocketAddrUnix, SocketType};
    let site = Site::new();
    site.grant(&site.socket, "visible");
    let address = SocketAddrUnix::new(&site.socket).unwrap();
    let waiting = net::socket(AddressFamily::UNIX, SocketType::STREAM, None).unwrap();
    net::bind(&waiting, &address).unwrap();
    net::listen(&waiting, 1).unwrap();
    let mut held = Vec::new();
    for _ in 0..8 {
        let client = net::socket(AddressFamily::UNIX, SocketType::STREAM, None).unwrap();
        net::sockopt::set_socket_timeout(
            &client,
            net::sockopt::Timeout::Send,
            Some(Duration::from_millis(100)),
        )
        .unwrap();
        if net::connect(&client, &address).is_err() {
            break;
        }
        held.push(client);
    }
    assert!(!held.is_empty() && held.len() < 8);
    let start = Instant::now();
    let refused = site.list();
    println!(
        "{} pending, list returned in {:?}",
        held.len(),
        start.elapsed()
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    unavailable(refused);
}
