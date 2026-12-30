//! For the tests of a server with a name: one of their own, ended by its whole path and never by its name, and KOVAN asked beside it.
use super::common;
use std::{
    ffi::OsStr,
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

pub const KOVAN: &str = env!("CARGO_BIN_EXE_kovan");

/// A server of this test alone, with one session. It is ended by its whole path, never by its name.
pub struct Server {
    pub socket: PathBuf,
    session: &'static str,
}

impl Drop for Server {
    fn drop(&mut self) {
        let gone = format!("={}", self.session);
        let _ = tmux()
            .arg("-S")
            .arg(&self.socket)
            .args(["kill-session", "-t", &gone])
            .output();
        // tmux leaves this file behind, and one of them lies in the folder of every day.
        let _ = fs::remove_file(&self.socket);
    }
}

pub fn tmux() -> Command {
    let core = Path::new(KOVAN)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("core/tmux");
    let mut command = Command::new(core);
    command.env_remove("TMUX").env_remove("TMUX_PANE");
    command
}

pub fn with(command: &mut Command, folder: Option<&OsStr>) {
    match folder {
        Some(folder) => command.env("TMUX_TMPDIR", folder),
        None => command.env_remove("TMUX_TMPDIR"),
    };
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Everything that a test of this kind stands on: a name that nobody else has, and a folder of its own.
pub struct Place {
    pub name: String,
    pub root: common::Root,
}

impl Place {
    /// None: there is no core, and the test says so.
    pub fn new(what: &str) -> Option<Self> {
        let version = tmux().arg("-V").output();
        if !version.is_ok_and(|version| version.status.success()) {
            common::skip("named folder: no core, run make core");
            return None;
        }
        let name = format!("kv-{what}-{}", std::process::id());
        // The path of a socket may have 103 bytes on macOS.
        let mut base = std::env::temp_dir();
        if base.as_os_str().len() > 40 {
            base = "/tmp".into();
        }
        let root = common::Root(base.join(&name));
        fs::DirBuilder::new().mode(0o700).create(&root.0).unwrap();
        Some(Self { name, root })
    }

    pub fn start(&self, folder: Option<&OsStr>, session: &'static str) -> Server {
        let mut command = tmux();
        with(&mut command, folder);
        let made = command
            .args([
                "-L",
                &self.name,
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-P",
            ])
            .args(["-F", "#{socket_path}", "-s", session, "/bin/cat"])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        let socket = text(&made.stdout).trim_end().into();
        Server { socket, session }
    }

    pub fn kovan(&self, folder: Option<&OsStr>, words: &[&str], more: &[(&str, &str)]) -> Output {
        let mut command = Command::new(KOVAN);
        with(&mut command, folder);
        command
            .env_remove("TMUX")
            .env_remove("TMUX_PANE")
            .env("HOME", &self.root.0)
            .env("XDG_STATE_HOME", &self.root.0)
            .env("XDG_RUNTIME_DIR", &self.root.0)
            .env("SHELL", "/bin/sh")
            .envs(more.iter().copied())
            .args(words)
            .output()
            .unwrap()
    }
}
