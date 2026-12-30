//! `kovan worktrees` with real git. Worktrees and links are made only inside the test's own root.
#![cfg(unix)]

mod common;

use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::{Duration, Instant},
};

const BEING_MADE: &str = "kovan: being made";

struct Place {
    root: PathBuf,
    repo: PathBuf,
    trees: PathBuf,
    /// Every hook of the repository leaves this file.
    mark: PathBuf,
    _teardown: common::Root,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end().to_owned()
}

impl Place {
    /// A home of its own, and in it a repository with one commit.
    fn new() -> Self {
        // Short, since the socket of a tmux server lies below it.
        let name = format!("kv-t-{}-{}", std::process::id(), common::next_id());
        let root = fs::canonicalize(env::temp_dir()).unwrap().join(name);
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let place = Self {
            repo: root.join("home/repo"),
            trees: root.join("home/.local/share/kovan/worktrees/repo-12345678"),
            mark: root.join("it-ran"),
            _teardown: common::Root(root.clone()),
            root,
        };
        fs::create_dir_all(&place.repo).unwrap();
        fs::create_dir_all(&place.trees).unwrap();
        fs::create_dir(place.root.join("run")).unwrap();
        place.git(&place.repo, &["init", "--quiet", "--template="]);
        fs::write(place.repo.join("file"), "one\n").unwrap();
        fs::write(place.repo.join("other"), "two\n").unwrap();
        fs::write(place.repo.join(".gitignore"), "/target/\n.env\n").unwrap();
        place.git(&place.repo, &["add", "--all"]);
        place.git(&place.repo, &["commit", "--quiet", "-m", "one"]);
        place
    }

    fn git(&self, at: &Path, args: &[&str]) -> String {
        assert!(at.starts_with(&self.root));
        let done = Command::new("/usr/bin/git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .args(["-c", "init.defaultBranch=main"])
            .args(args)
            .current_dir(at)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.root.join("home"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(done.status.success(), "{args:?}: {}", text(&done.stderr));
        text(&done.stdout)
    }

    /// Leaves a mark for every hook that git could call from here on.
    fn hooks(&self) {
        let hooks = self.repo.join(".git/hooks");
        fs::create_dir_all(&hooks).unwrap();
        for name in [
            "post-checkout",
            "post-index-change",
            "reference-transaction",
        ] {
            let hook = hooks.join(name);
            let words = format!("#!/bin/sh\necho {name} >> '{}'\n", self.mark.display());
            fs::write(&hook, words).unwrap();
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    fn add(&self, name: &str, more: &[&str]) -> PathBuf {
        let (tree, branch) = (self.trees.join(name), format!("kovan/{name}"));
        let mut args = vec!["worktree", "add", "--quiet", "-b", &branch];
        args.extend(more);
        let path = tree.display().to_string();
        args.push(&path);
        self.git(&self.repo, &args);
        tree
    }

    /// One that KOVAN has finished.
    fn made(&self, name: &str) -> PathBuf {
        self.allow();
        self.finished(&[name])
    }

    /// Leave KOVAN's branch, checkout and mark in place, but no live shell in it.
    fn finished(&self, args: &[&str]) -> PathBuf {
        let done = self.launch(&self.repo, args).output().unwrap();
        assert!(done.status.success(), "{}", text(&done.stderr));
        let page: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
        assert_eq!(page["outcome"], "begun", "{page}");
        let tree = PathBuf::from(page["worktree"]["path"].as_str().unwrap());
        assert!(tree.starts_with(&self.root));
        let pid = self.tmux(&[
            "display-message",
            "-pt",
            page["id"].as_str().unwrap(),
            "#{pane_pid}",
        ]);
        let pid = rustix::process::Pid::from_raw(pid.parse().unwrap()).unwrap();
        self.tmux(&[
            "kill-session",
            "-t",
            &format!("={}", page["session"].as_str().unwrap()),
        ]);
        let end = Instant::now() + Duration::from_secs(10);
        while rustix::process::test_kill_process(pid) != Err(rustix::io::Errno::SRCH) {
            assert!(Instant::now() < end, "the shell is still running");
            thread::sleep(Duration::from_millis(20));
        }
        tree
    }

    fn command(&self, program: &str, at: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(at)
            .env_clear()
            // The tmux of the test run comes first there.
            .env("PATH", env::var_os("PATH").unwrap())
            .env("SHELL", "/bin/sh")
            .env("TERM", "xterm-256color")
            .env("LC_ALL", "C.UTF-8")
            .env("KOVAN_LANGUAGE", "en")
            .env("KOVAN_TEST_HOME", self.root.join("home"))
            .env("KOVAN_TEST_ETC", self.root.join("etc"))
            .env("HOME", self.root.join("home"))
            .env("TMUX_TMPDIR", &self.root)
            .env("XDG_STATE_HOME", self.root.join("state"))
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdin(std::process::Stdio::null());
        command
    }

    fn kovan(&self, at: &Path, args: &[&str]) -> Output {
        let mut command = self.command(env!("CARGO_BIN_EXE_kovan"), at);
        command.arg("worktrees").args(args).output().unwrap()
    }

    /// A shell in a worktree of its own, started from `at`, without a person.
    fn launch(&self, at: &Path, more: &[&str]) -> Command {
        let mut command = self.command(env!("CARGO_BIN_EXE_kovan"), at);
        command.args(["launch", "shell"]).arg(at).arg("Look around");
        command.arg("--worktree").args(more);
        command.args(["--yes", "--wait", "--json"]);
        command
    }

    fn tmux(&self, args: &[&str]) -> String {
        let mut command = self.command("tmux", &self.root);
        let done = command
            .arg("-NS")
            .arg(common::own_socket(&self.root, "kovan"))
            .args(args)
            .output();
        let done = done.unwrap();
        assert!(done.status.success(), "{args:?}: {}", text(&done.stderr));
        text(&done.stdout)
    }

    /// What `kovan settings worktrees use` would write.
    fn allow(&self) {
        self.set("worktrees = \"use\"\n");
    }

    fn set(&self, words: &str) {
        let folder = self.root.join("home/.config/kovan");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)
            .unwrap();
        let file = folder.join("settings.toml");
        fs::write(&file, words).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    }

    /// The exit code, and everything that was said.
    fn says(&self, args: &[&str]) -> (i32, String) {
        let done = self.kovan(&self.repo, args);
        let said = format!("{}\n{}", text(&done.stdout), text(&done.stderr));
        (done.status.code().unwrap_or(-1), said)
    }

    /// It stays, with every file, and the words name the reason.
    fn refuses(&self, tree: &Path, args: &[&str], words: &[&str]) {
        let before = self.everything(tree);
        let (code, said) = self.says(args);
        assert_eq!(code, 1, "{args:?}: {said}");
        for word in words {
            assert!(said.contains(word), "{args:?}: no {word:?} in {said}");
        }
        assert_eq!(self.everything(tree), before, "{args:?}");
    }

    /// Every path in a folder, with what stands in the files.
    fn everything(&self, at: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = vec![];
        for entry in fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.extend(self.everything(&path));
            } else {
                let bytes = fs::read(&path).unwrap();
                found.push((path, bytes));
            }
        }
        found.sort();
        found
    }

    fn json(&self, args: &[&str]) -> serde_json::Value {
        let done = self.kovan(&self.repo, args);
        assert!(done.status.success(), "{}", text(&done.stderr));
        serde_json::from_slice(&done.stdout).unwrap()
    }

    fn reason(&self, tree: &Path) -> String {
        let list = self.git(&self.repo, &["worktree", "list", "--porcelain"]);
        let own = format!("worktree {}", tree.display());
        let entry = list.split("\n\n").find(|e| e.starts_with(&own)).unwrap();
        let line = entry.lines().find_map(|l| l.strip_prefix("locked "));
        line.unwrap_or_default().to_owned()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        // Its own sessions, one by one. The server ends with the last of them.
        let ask = |args: &[&str]| {
            let mut command = self.command("tmux", &self.root);
            command
                .arg("-NS")
                .arg(common::own_socket(&self.root, "kovan"))
                .args(args)
                .output()
        };
        let Ok(list) = ask(&["list-sessions", "-F", "#{session_id}"]) else {
            return;
        };
        for session in text(&list.stdout).lines() {
            let _ = ask(&["kill-session", "-t", session]);
        }
    }
}

#[test]
fn a_launch_makes_one_only_where_it_is_allowed() {
    let place = Place::new();
    let before = place.everything(&place.root);
    let done = place.launch(&place.repo, &["one"]).output().unwrap();
    let said = text(&done.stderr);
    assert!(!done.status.success(), "{said}");
    assert!(said.contains("Worktrees are forbidden"), "{said}");
    let mut after = place.everything(&place.root);
    after.retain(|(path, _)| !path.starts_with(place.root.join("run")));
    assert_eq!(after, before, "something was made");

    // A project cannot allow it, by none of the ways that lead into a shell.
    let mut asked = place.launch(&place.repo, &["one"]);
    asked.env("KOVAN_WORKTREES", "use");
    asked.env("XDG_CONFIG_HOME", &place.repo);
    assert!(!asked.output().unwrap().status.success());

    // In the folder below, with a name out of the task.
    place.allow();
    let sub = place.repo.join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join("in"), "in\n").unwrap();
    place.git(&place.repo, &["add", "sub"]);
    place.git(&place.repo, &["commit", "--quiet", "-m", "two"]);
    fs::write(place.repo.join("file"), "not committed\n").unwrap();
    place.hooks();
    let done = place.launch(&sub, &[]).output().unwrap();
    let said = text(&done.stderr);
    assert!(done.status.success(), "{said}");
    assert!(said.contains("1 changed or new files"), "{said}");
    let page: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
    assert_eq!(page["outcome"], "begun", "{page}");
    assert_eq!(page["worktree"]["name"], "look-around");
    assert_eq!(page["worktree"]["branch"], "kovan/look-around");
    let tree = PathBuf::from(page["worktree"]["path"].as_str().unwrap());
    let pane = page["id"].as_str().unwrap();
    let at = place.tmux(&["display-message", "-p", "-t", pane, "#{pane_current_path}"]);
    assert_eq!(Path::new(&at), tree.join("sub"));
    assert_eq!(fs::read(tree.join("file")).unwrap(), b"one\n");
    assert_eq!(
        fs::read(place.repo.join("file")).unwrap(),
        b"not committed\n"
    );
    assert!(!place.mark.exists(), "a hook has run");
    assert_eq!(place.json(&["--json"])["worktrees"][0]["state"], "ready");

    // The same name again, and the way out while the shell stands in it.
    let done = place.launch(&sub, &[]).output().unwrap();
    let said = text(&done.stderr);
    assert!(!done.status.success() && said.contains("already"), "{said}");
    place.refuses(&tree, &["remove", "look-around", "--yes"], &["works in it"]);
    let session = format!("={}", page["session"].as_str().unwrap());
    place.tmux(&["kill-session", "-t", &session]);
    let start = Instant::now();
    loop {
        let (code, said) = place.says(&["remove", "look-around", "--yes"]);
        if code == 0 {
            break;
        }
        // The shell may need a moment to end.
        assert!(start.elapsed() < Duration::from_secs(10), "{said}");
        thread::sleep(Duration::from_millis(50));
    }
    assert!(!tree.exists());
    let branches = place.git(&place.repo, &["branch", "--list", "kovan/*"]);
    assert_eq!(branches.trim(), "kovan/look-around");
}

/// Without a task its name comes from the session, and without both from the agent. A session that is there already is said before
/// anything is made: a worktree without its agent would be left behind.
#[test]
fn without_a_task_the_session_names_it_and_a_taken_one_makes_nothing() {
    let place = Place::new();
    place.allow();
    let repo = place.repo.to_str().unwrap();
    let start = |more: &[&str]| {
        let args = [
            &["launch", "shell", repo][..],
            more,
            &["--yes", "--wait", "--json"],
        ];
        let mut command = place.command(env!("CARGO_BIN_EXE_kovan"), &place.repo);
        command.args(args.concat()).output().unwrap()
    };
    let named = |done: &std::process::Output| {
        assert!(done.status.success(), "{}", text(&done.stderr));
        let page: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
        page["worktree"]["name"].as_str().unwrap().to_owned()
    };
    let shop = start(&["--session", "Shop_1", "--worktree"]);
    assert_eq!(named(&shop), "shop-1");
    assert_eq!(named(&start(&["--worktree"])), "shell");

    let before = place.json(&["--json"]);
    let done = start(&["--session", "Shop_1", "--worktree", "two"]);
    let said = text(&done.stderr);
    assert!(!done.status.success(), "{said}");
    assert!(said.contains("There is a session Shop_1 already"), "{said}");
    assert_eq!(place.json(&["--json"]), before, "something was made");
    let branches = place.git(&place.repo, &["branch", "--list", "kovan/two"]);
    assert_eq!(branches.trim(), "");
}

/// Whoever begins it stands in a shell that turns git to the checkout, and so does the server that it begins.
#[test]
fn git_of_the_agent_stays_in_its_own_worktree() {
    let place = Place::new();
    place.allow();
    let mut asked = place.launch(&place.repo, &["one"]);
    asked.env("GIT_DIR", place.repo.join(".git"));
    asked.env("GIT_WORK_TREE", &place.repo);
    asked.env("GIT_INDEX_FILE", place.repo.join(".git/index"));
    let done = asked.output().unwrap();
    assert!(done.status.success(), "{}", text(&done.stderr));
    let page: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
    let tree = PathBuf::from(page["worktree"]["path"].as_str().unwrap());
    let pane = page["id"].as_str().unwrap().to_owned();
    let start = ["split-window", "-d", "-t", &pane, "-P", "-F", "#{pane_id}"];
    let folder = tree.display().to_string();
    let beside = place.tmux(&[&start[..], &["-c", &folder, "/bin/sh"]].concat());
    for pane in [pane, beside] {
        let answer = place.root.join(format!("answer{}", &pane[1..]));
        let ask = format!(
            "git rev-parse --show-toplevel > '{0}.new'; mv '{0}.new' '{0}'",
            answer.display()
        );
        place.tmux(&["send-keys", "-t", &pane, &ask, "Enter"]);
        let start = Instant::now();
        while !answer.exists() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{pane} is silent"
            );
            thread::sleep(Duration::from_millis(50));
        }
        let said = fs::read_to_string(&answer).unwrap();
        assert_eq!(Path::new(said.trim_end()), tree, "{pane}");
    }
}

#[test]
fn two_launches_of_one_name_make_one() {
    let place = Place::new();
    place.allow();
    let start = || {
        let mut command = place.launch(&place.repo, &["same"]);
        command.stdout(std::process::Stdio::piped());
        command.stderr(std::process::Stdio::piped());
        command.spawn().unwrap()
    };
    let both = [start(), start()].map(|child| child.wait_with_output().unwrap());
    let good = both.iter().filter(|done| done.status.success()).count();
    assert_eq!(good, 1, "{both:?}");
    let list = place.json(&["--json"]);
    assert_eq!(list["worktrees"].as_array().unwrap().len(), 1, "{list}");
    assert_eq!(list["worktrees"][0]["state"], "ready", "{list}");
}

#[test]
fn a_clean_one_goes_and_its_branch_stays() {
    let place = Place::new();
    let tree = place.made("one");
    let stamp = place.repo.join(".git/worktrees/one/kovan-worktree");
    assert!(
        fs::read(&stamp).unwrap().ends_with(b"\n"),
        "not a complete KOVAN mark"
    );
    assert_eq!(
        fs::metadata(stamp).unwrap().permissions().mode() & 0o777,
        0o600
    );
    place.git(&tree, &["commit", "--quiet", "--allow-empty", "-m", "work"]);
    let work = place.git(&tree, &["rev-parse", "HEAD"]);
    let main = place.everything(&place.repo.join(".git/refs"));
    place.hooks();

    // Nobody at a terminal, and no word: nothing goes.
    let (code, said) = place.says(&["remove", "one"]);
    assert_eq!(code, 4, "{said}");
    assert!(
        tree.join("file").is_file() && said.contains(&work),
        "{said}"
    );

    let (code, said) = place.says(&["remove", "one", "--yes"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("The branch kovan/one stays."), "{said}");
    assert!(!tree.exists() && !tree.parent().unwrap().exists());
    assert!(!place.repo.join(".git/worktrees/one").exists());
    assert_eq!(place.everything(&place.repo.join(".git/refs")), main);
    assert_eq!(fs::read(place.repo.join("file")).unwrap(), b"one\n");
    assert!(!place.mark.exists(), "a hook has run");
    assert!(place.says(&[]).1.contains("No worktrees here."));
}

#[test]
fn what_would_be_lost_keeps_it() {
    let place = Place::new();
    let tree = place.made("one");
    let away = ["remove", "one", "--yes"];
    fs::write(tree.join("file"), "changed\n").unwrap();
    place.refuses(&tree, &away, &["not committed", "file"]);
    fs::write(tree.join("file"), "one\n").unwrap();

    fs::write(tree.join("notes"), "mine\n").unwrap();
    place.git(&place.repo, &["config", "status.showUntrackedFiles", "no"]);
    place.refuses(&tree, &away, &["not known to git", "notes"]);
    fs::remove_file(tree.join("notes")).unwrap();

    // A commit that no branch holds.
    place.git(&tree, &["checkout", "--quiet", "--detach"]);
    place.git(
        &tree,
        &["commit", "--quiet", "--allow-empty", "-m", "alone"],
    );
    let alone = place.git(&tree, &["rev-parse", "HEAD"]);
    place.git(&tree, &["checkout", "--quiet", "kovan/one"]);
    place.refuses(&tree, &away, &["--drop-commits", &alone]);

    // Somebody else has locked it, or works in it.
    let path = tree.display().to_string();
    place.git(
        &place.repo,
        &["worktree", "lock", "--reason", "mine", &path],
    );
    let all = ["remove", "one", "--yes", "--drop-commits"];
    place.refuses(&tree, &all, &["locked (mine)"]);
    place.git(&place.repo, &["worktree", "unlock", &path]);
    let mut worker = Command::new("/bin/sleep")
        .arg("60")
        .current_dir(&tree)
        .spawn()
        .unwrap();
    let pid = worker.id().to_string();
    place.refuses(&tree, &all, &["works in it", &pid]);
    worker.kill().unwrap();
    worker.wait().unwrap();

    let (code, said) = place.says(&all);
    assert!(code == 0 && said.contains(&alone), "{said}");
    assert!(!tree.exists());
}

#[test]
fn ignored_files_go_only_by_their_name() {
    let place = Place::new();
    let tree = place.made("one");
    fs::create_dir(tree.join("target")).unwrap();
    fs::write(tree.join("target/result"), "hours of work\n").unwrap();
    fs::write(tree.join(".env"), "a word\n").unwrap();
    place.refuses(
        &tree,
        &["remove", "one", "--yes"],
        &["--drop", "target", ".env"],
    );
    let one = ["remove", "one", "--yes", "--drop", "target"];
    place.refuses(&tree, &one, &[".env"]);
    let wrong = ["remove", "one", "--yes", "--drop", "targe"];
    place.refuses(&tree, &wrong, &["no ignored file is there", "targe"]);

    // A key needs a yes from a person, whatever flag is given.
    let before = place.everything(&tree);
    let (code, said) = place.says(&[&one[..], &["--drop", ".env"]].concat());
    assert!(code == 4 && said.contains("keys or passwords"), "{said}");
    assert_eq!(place.everything(&tree), before);

    fs::remove_file(tree.join(".env")).unwrap();
    let (code, said) = place.says(&one);
    assert_eq!(code, 0, "{said}");
    assert!(!tree.exists());
}

/// Agents make worktrees and clones just there.
#[test]
fn a_repository_in_an_ignored_folder_needs_a_person() {
    let place = Place::new();
    let tree = place.made("one");
    let inner = tree.join("target/trees/two");
    fs::create_dir_all(tree.join("target/trees")).unwrap();
    let path = inner.display().to_string();
    let add = ["worktree", "add", "--quiet", "-b", "two", &path];
    place.git(&place.repo, &add);
    fs::write(inner.join("work"), "not committed\n").unwrap();
    let bare = tree.join("target/copy.git").display().to_string();
    place.git(&place.repo, &["init", "--quiet", "--bare", &bare]);
    let before = place.everything(&tree);
    let away = ["remove", "one", "--yes", "--drop", "target"];
    let (code, said) = place.says(&away);
    assert_eq!(code, 4, "{said}");
    for word in ["repositories", "target/trees/two", "target/copy.git"] {
        assert!(said.contains(word), "no {word:?} in {said}");
    }
    assert_eq!(place.everything(&tree), before);
}

/// Go keeps its modules in folders that nobody may write.
#[test]
fn a_removal_that_stops_half_way_says_what_is_left() {
    let place = Place::new();
    let tree = place.made("one");
    let folder = tree.join("target/mod");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("file"), "").unwrap();
    let rights = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    rights(0o555);
    let (code, said) = place.says(&["remove", "one", "--yes", "--drop", "target"]);
    let left = folder.join("file").exists();
    if folder.exists() {
        rights(0o755);
    }
    // Root may delete everything.
    if left {
        assert!(code == 1 && said.contains("They are left in"), "{said}");
        assert!(!place
            .git(&place.repo, &["branch", "--list", "kovan/one"])
            .is_empty());
    } else {
        assert_eq!(code, 0, "{said}");
    }
}

#[test]
fn only_its_own_go() {
    let place = Place::new();
    // In the right place, and without a mark.
    let bare = place.add("bare", &[]);
    place.refuses(&bare, &["remove", "bare", "--yes"], &["not made by KOVAN"]);
    // With a mark, and in another place.
    let outside = place.root.join("home/outside");
    let path = outside.display().to_string();
    let add = ["worktree", "add", "--quiet", "-b", "outside", &path];
    place.git(&place.repo, &add);
    let linked = place.made("linked");
    let mark = place.repo.join(".git/worktrees/linked/kovan-worktree");
    fs::copy(
        &mark,
        place.repo.join(".git/worktrees/outside/kovan-worktree"),
    )
    .unwrap();
    let away = ["remove", "outside", "--yes"];
    place.refuses(&outside, &away, &["not made by KOVAN"]);
    // A mark that KOVAN cannot read whole is none.
    let mut broken: serde_json::Value = serde_json::from_slice(&fs::read(&mark).unwrap()).unwrap();
    broken["links"] = serde_json::json!([{}]);
    fs::write(mark, broken.to_string()).unwrap();
    place.refuses(
        &linked,
        &["remove", "linked", "--yes"],
        &["not made by KOVAN"],
    );
    let (code, said) = place.says(&["remove", "nothing", "--yes"]);
    assert!(code == 1 && said.contains("no worktree nothing"), "{said}");
}

#[test]
fn a_start_that_was_cut_off_can_go() {
    let place = Place::new();
    let cut = ["--no-checkout", "--lock", "--reason", BEING_MADE];
    place.hooks();
    // Before the first file.
    let tree = place.add("early", &cut);
    let _ = fs::remove_file(&place.mark);
    let (code, said) = place.says(&["remove", "early", "--yes"]);
    assert!(code == 0 && !tree.exists(), "{said}");
    assert!(!place.mark.exists(), "a hook has run");

    // While git wrote its first index: the lock is there, and no index.
    let tree = place.add("lock", &cut);
    fs::write(place.repo.join(".git/worktrees/lock/index.lock"), "").unwrap();
    let (code, said) = place.says(&["remove", "lock", "--yes"]);
    assert!(code == 0 && !tree.exists(), "{said}");

    // In the middle of the files.
    let tree = place.add("half", &cut);
    place.git(&tree, &["read-tree", "HEAD"]);
    place.git(&tree, &["checkout-index", "file"]);
    let _ = fs::remove_file(&place.mark);
    let list = place.json(&["--json"]);
    assert_eq!(list["worktrees"][0]["state"], "not_finished", "{list}");
    let (code, said) = place.says(&["remove", "half", "--yes"]);
    assert!(code == 0 && !tree.exists(), "{said}");
    assert!(!place.mark.exists(), "a hook has run");

    // Somebody has written into one, with its files there and before the first of them.
    let tree = place.add("used", &cut);
    fs::write(tree.join("notes"), "mine\n").unwrap();
    place.refuses(&tree, &["remove", "used", "--yes"], &["notes"]);
    place.git(&tree, &["read-tree", "HEAD"]);
    fs::write(tree.join("file"), "mine\n").unwrap();
    fs::remove_file(tree.join("notes")).unwrap();
    place.refuses(&tree, &["remove", "used", "--yes"], &["file"]);
    assert_eq!(place.reason(&tree), BEING_MADE);
}

#[test]
fn moved_folder_without_matching_registration_stays_visible() {
    let place = Place::new();
    let tree = place.made("one");
    let moved = tree.with_file_name("moved");
    fs::rename(tree, &moved).unwrap();
    let list = place.json(&["--all", "--json"]);
    assert_eq!(list["without_repository"], serde_json::json!([moved]));
}

#[test]
fn the_list_names_all_and_leaves_the_lost_alone() {
    let place = Place::new();
    let tree = place.made("one");
    place.add("bare", &[]);
    let list = place.json(&["--json"]);
    let row = |name: &str| {
        let rows = list["worktrees"].as_array().unwrap();
        rows.iter().find(|row| row["name"] == name).unwrap().clone()
    };
    assert_eq!(row("one")["state"], "ready");
    assert_eq!(row("one")["branch"], "kovan/one");
    assert_eq!(row("one")["by_kovan"], true);
    assert_eq!(row("bare")["state"], "not_kovan");

    // From a folder without a repository, KOVAN's own place answers.
    let away = place.root.join("home");
    let done = place.kovan(&away, &["--all", "--json"]);
    let all: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
    assert_eq!(all["worktrees"].as_array().unwrap().len(), 2, "{all}");

    fs::rename(&place.repo, place.root.join("home/moved")).unwrap();
    let before = place.everything(&tree);
    let done = place.kovan(&away, &["--all", "--json"]);
    let all: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
    assert_eq!(all["worktrees"].as_array().unwrap().len(), 0, "{all}");
    assert_eq!(all["without_repository"].as_array().unwrap().len(), 2);
    assert_eq!(place.everything(&tree), before);
}

impl Place {
    /// A heavy folder that git ignores by `rule`, and both switches at "use".
    fn heavy(&self, rule: &str) -> PathBuf {
        self.set("worktrees = \"use\"\nlinks = \"use\"\n");
        fs::write(self.repo.join(".gitignore"), format!("{rule}\n")).unwrap();
        self.git(&self.repo, &["commit", "--quiet", "-am", "rules"]);
        let heavy = self.repo.join("node_modules");
        fs::create_dir_all(heavy.join("pad/lib")).unwrap();
        fs::write(heavy.join("pad/lib/index.js"), "precious").unwrap();
        heavy
    }

    fn is_link(path: &Path) -> bool {
        path.symlink_metadata().is_ok_and(|kind| kind.is_symlink())
    }
}

#[test]
fn a_link_goes_with_its_worktree_and_the_folder_stays() {
    let place = Place::new();
    let heavy = place.heavy("/node_modules");
    let before = place.everything(&heavy);
    // One switch is not enough.
    place.allow();
    let done = place
        .launch(&place.repo, &["one", "--link", "node_modules"])
        .output()
        .unwrap();
    let said = text(&done.stderr);
    assert!(
        !done.status.success() && said.contains("Links are forbidden"),
        "{said}"
    );
    assert!(place
        .git(&place.repo, &["branch", "--list", "kovan/*"])
        .is_empty());

    place.set("worktrees = \"use\"\nlinks = \"use\"\n");
    let done = place
        .launch(&place.repo, &["one", "--link", "./node_modules/"])
        .output()
        .unwrap();
    let said = text(&done.stderr);
    assert!(done.status.success(), "{said}");
    assert!(said.contains("ONE folder with two names"), "{said}");
    let page: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
    assert_eq!(
        page["worktree"]["links"][0]["name"], "node_modules",
        "{page}"
    );
    let tree = PathBuf::from(page["worktree"]["path"].as_str().unwrap());
    let link = tree.join("node_modules");
    assert!(Place::is_link(&link));
    assert_eq!(
        fs::read(link.join("pad/lib/index.js")).unwrap(),
        b"precious"
    );
    assert_eq!(
        place.git(&tree, &["status", "--porcelain", "--untracked-files=all"]),
        ""
    );
    let session = format!("={}", page["session"].as_str().unwrap());
    place.tmux(&["kill-session", "-t", &session]);
    let start = Instant::now();
    loop {
        // No --drop: a link of KOVAN's own is no file that somebody has to give up.
        let (code, said) = place.says(&["remove", "one", "--yes"]);
        if code == 0 {
            assert!(
                said.contains("Links that go") && said.contains("node_modules -> "),
                "{said}"
            );
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{said}");
        thread::sleep(Duration::from_millis(50));
    }
    assert!(link.symlink_metadata().is_err() && !tree.exists());
    assert_eq!(place.everything(&heavy), before);
}

#[test]
fn a_folder_that_git_would_not_ignore_as_a_link_is_refused() {
    let refuses = |place: &Place, words: &str| {
        let done = place
            .launch(&place.repo, &["one", "--link", "node_modules"])
            .output()
            .unwrap();
        let said = text(&done.stderr);
        assert!(
            !done.status.success() && said.contains(words),
            "{words}: {said}"
        );
        assert!(place
            .git(&place.repo, &["branch", "--list", "kovan/*"])
            .is_empty());
        assert!(!place.repo.join(".git/worktrees").exists());
    };
    for rule in ["node_modules/", "other", "/node_modules\n!/node_modules"] {
        let place = Place::new();
        place.heavy(rule);
        refuses(&place, "without a slash at its end");
    }
    let place = Place::new();
    place.heavy("/node_modules");
    place.git(
        &place.repo,
        &["add", "--force", "node_modules/pad/lib/index.js"],
    );
    refuses(&place, "git knows files in it");
    place.git(&place.repo, &["commit", "--quiet", "-m", "known"]);
    refuses(&place, "git knows files in it");
    // Out of the person's index, and still in the commit that the worktree begins on.
    let known = "node_modules/pad/lib/index.js";
    place.git(&place.repo, &["update-index", "--force-remove", known]);
    refuses(&place, "git knows files in it");
    // The rule stands in a file that is not committed, so the new worktree does not have it.
    let place = Place::new();
    place.heavy("other");
    fs::write(place.repo.join(".gitignore"), "/node_modules\n").unwrap();
    let done = place
        .launch(&place.repo, &["one", "--link", "node_modules"])
        .output()
        .unwrap();
    let said = text(&done.stderr);
    assert!(
        !done.status.success() && said.contains("without a slash"),
        "{said}"
    );
    let (code, said) = place.says(&["remove", "one", "--yes"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        fs::read(place.repo.join("node_modules/pad/lib/index.js")).unwrap(),
        b"precious"
    );
}

#[test]
fn a_link_that_was_cut_off_swapped_or_committed_never_costs_the_folder() {
    use std::os::unix::fs::symlink;
    let place = Place::new();
    let heavy = place.heavy("/node_modules");
    let before = place.everything(&heavy);
    // Cut off before the link, and behind it.
    for made in [false, true] {
        let tree = place.finished(&["cut", "--link", "node_modules"]);
        place.git(
            &place.repo,
            &[
                "worktree",
                "lock",
                "--reason",
                BEING_MADE,
                tree.to_str().unwrap(),
            ],
        );
        if !made {
            fs::rename(tree.join("node_modules"), place.root.join("before-link")).unwrap();
        }
        let (code, said) = place.says(&["remove", "cut", "--yes"]);
        assert_eq!(code, 0, "{made}: {said}");
        assert!(!tree.exists());
        assert_eq!(place.everything(&heavy), before);
        place.git(&place.repo, &["branch", "--quiet", "-D", "kovan/cut"]);
    }
    // A folder, and a link to somewhere else, where ours was.
    let tree = place.finished(&["swap", "--link", "node_modules"]);
    let link = tree.join("node_modules");
    fs::rename(&link, place.root.join("original")).unwrap();
    fs::create_dir(&link).unwrap();
    fs::write(link.join("new"), "work of an agent").unwrap();
    place.refuses(
        &tree,
        &["remove", "swap", "--yes"],
        &["stands something else by now"],
    );
    fs::rename(&link, place.root.join("aside")).unwrap();
    symlink(place.root.join("aside"), &link).unwrap();
    place.refuses(
        &tree,
        &["remove", "swap", "--yes"],
        &["stands something else by now"],
    );
    fs::remove_file(&link).unwrap();
    // An agent has given the link to git.
    symlink(&heavy, &link).unwrap();
    place.git(&tree, &["add", "--force", "node_modules"]);
    place.git(&tree, &["commit", "--quiet", "-m", "link"]);
    let (code, said) = place.says(&["remove", "swap", "--yes"]);
    assert_eq!(code, 0, "{said}");
    assert!(!tree.exists());
    assert_eq!(place.everything(&heavy), before);
    // A mark that leads out of the worktree is no mark of KOVAN.
    let tree = place.finished(&["mark", "--link", "node_modules"]);
    let mark = place.repo.join(".git/worktrees/mark/kovan-worktree");
    let mut broken: serde_json::Value = serde_json::from_slice(&fs::read(&mark).unwrap()).unwrap();
    broken["links"][0]["name"] = "../../../../../../repo/node_modules".into();
    fs::write(mark, broken.to_string()).unwrap();
    place.refuses(&tree, &["remove", "mark", "--yes"], &["not made by KOVAN"]);
    assert_eq!(place.everything(&heavy), before);
}

#[test]
fn a_folder_that_holds_only_a_link_needs_no_word() {
    let place = Place::new();
    let original = place.heavy("/out\n/node_modules");
    let heavy = place.repo.join("out/deep/cache");
    fs::create_dir_all(heavy.parent().unwrap()).unwrap();
    fs::rename(original, &heavy).unwrap();
    let before = place.everything(&heavy);
    let tree = place.finished(&["deep", "--link", "out/deep/cache"]);
    assert!(Place::is_link(&tree.join("out/deep/cache")));
    // A file beside it is a file that would go.
    fs::write(tree.join("out/result"), "work").unwrap();
    place.refuses(&tree, &["remove", "deep", "--yes"], &["--drop", "out"]);
    fs::rename(tree.join("out/result"), place.root.join("result")).unwrap();
    let (code, said) = place.says(&["remove", "deep", "--yes"]);
    assert_eq!(code, 0, "{said}");
    assert!(!tree.exists());
    assert_eq!(place.everything(&heavy), before);
}

impl Place {
    /// A PATH with a git that needs so many seconds to write the files of a worktree. It leaves the file `writes`.
    fn slow_git(&self, seconds: u32) -> std::ffi::OsString {
        let (bin, writes) = (self.root.join("bin"), self.writes());
        fs::create_dir(&bin).unwrap();
        let git = bin.join("git");
        let words = format!(
            "#!/bin/sh\ncase \" $* \" in *' checkout-index '*) : > '{}'; sleep {seconds};; esac\nexec /usr/bin/git \"$@\"\n",
            writes.display()
        );
        fs::write(&git, words).unwrap();
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
        let mut path = bin.into_os_string();
        path.push(":");
        path.push(env::var_os("PATH").unwrap());
        path
    }
    fn writes(&self) -> PathBuf {
        self.root.join("writes")
    }
}

/// The files of a large repository take their time. Nobody else has to wait for them: another agent begins meanwhile, and a
/// second worktree is made behind the first. Nobody takes the first one away before its agent stands in it.
#[test]
fn others_begin_while_the_files_are_written() {
    for seconds in [0, 14] {
        let place = Place::new();
        place.allow();
        let path = place.slow_git(seconds);
        let begin = |name: &str| {
            let mut command = place.launch(&place.repo, &[name]);
            command.env("PATH", &path);
            command.stdout(std::process::Stdio::piped());
            command.stderr(std::process::Stdio::piped());
            command.spawn().unwrap()
        };
        let first = begin("one");
        let start = Instant::now();
        while !place.writes().exists() {
            assert!(start.elapsed() < Duration::from_secs(10), "no file");
            thread::sleep(Duration::from_millis(20));
        }
        let start = Instant::now();
        let second = begin("two");
        let mut other = place.command(env!("CARGO_BIN_EXE_kovan"), &place.root);
        other.args(["launch", "shell"]).arg(place.root.join("home"));
        other.args(["Another task", "--yes", "--wait", "--json"]);
        let other = other.output().unwrap();
        let took = start.elapsed();
        let (code, said) = place.says(&["remove", "one", "--yes"]);
        assert!(code == 1 && said.contains("works in it"), "{code}: {said}");
        let [first, second] = [first, second].map(|child| child.wait_with_output().unwrap());
        for (name, done) in [("other", &other), ("one", &first), ("two", &second)] {
            assert!(
                done.status.success(),
                "git writes for {seconds} s, the other one took {took:?}, and {name} said: {}",
                text(&done.stderr)
            );
        }
        assert!(took < Duration::from_secs(9), "{took:?}");
        let waited = text(&second.stderr).contains("Another worktree is being made");
        // Where git is quick the second one can still meet the first at work, on a computer that has much to do. It says so then, and is right.
        assert!(waited || seconds == 0, "{}", text(&second.stderr));
        let list = place.json(&["--json"]);
        let trees = list["worktrees"].as_array().unwrap();
        assert_eq!(trees.len(), 2, "{list}");
        assert!(trees.iter().all(|tree| tree["state"] == "ready"), "{list}");
    }
}

/// git cannot keep kovan/one beside kovan/one/two, and says it only when the worktree is begun.
#[test]
fn a_branch_below_the_name_is_said_before_anything_is_made() {
    let place = Place::new();
    place.allow();
    place.git(&place.repo, &["branch", "kovan/one/two"]);
    place.git(&place.repo, &["branch", "kovan/once"]);
    let done = place.launch(&place.repo, &["one"]).output().unwrap();
    let said = text(&done.stderr);
    assert!(!done.status.success(), "{said}");
    assert!(
        said.contains("there is a branch kovan/one/two already"),
        "{said}"
    );
    assert_eq!(
        place.json(&["--json"])["worktrees"],
        serde_json::json!([]),
        "{said}"
    );
    let done = place.launch(&place.repo, &["on"]).output().unwrap();
    assert!(done.status.success(), "{}", text(&done.stderr));
}
