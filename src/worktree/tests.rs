//! With real git, in a root of the test's own. Worktrees are made only there.
use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

struct Root(PathBuf);

impl Root {
    fn new() -> Self {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("kovan-tree-{}-{number}", std::process::id());
        let root = fs::canonicalize(std::env::temp_dir()).unwrap().join(name);
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    /// What a person would type, in the surroundings of a person who has set nothing.
    fn git(&self, at: &Path, args: &[&str]) -> String {
        assert!(at.starts_with(&self.0));
        let done = Command::new("/usr/bin/git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .args(["-c", "init.defaultBranch=main"])
            .args(args)
            .current_dir(at)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_EDITOR", "true")
            .output()
            .unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim_end().to_owned();
        assert!(done.status.success(), "{args:?}: {}", text(&done.stderr));
        text(&done.stdout)
    }

    /// A repository with two commits, and a worktree of it on the branch kovan/one.
    fn pair(&self) -> (PathBuf, PathBuf) {
        let (repo, tree) = (self.0.join("repo"), self.0.join("tree"));
        fs::create_dir(&repo).unwrap();
        self.git(&repo, &["init", "--quiet", "--template="]);
        for words in ["one\n", "two\n"] {
            fs::write(repo.join("file"), words).unwrap();
            fs::write(repo.join(".gitignore"), "/build/\n.env\n").unwrap();
            self.git(&repo, &["add", "--all"]);
            self.git(&repo, &["commit", "--quiet", "-m", words.trim()]);
        }
        let name = tree.display().to_string();
        let add = ["worktree", "add", "--quiet", "-b", "kovan/one", &name];
        self.git(&repo, &add);
        (repo, tree)
    }

    fn look(&self, at: &Path) -> Findings {
        let trees = list(at).unwrap();
        let tree = trees.iter().find(|tree| tree.path == at).unwrap();
        look(tree).unwrap()
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn the_list_of_git_is_read_whole() {
    let list = b"worktree /a b\0HEAD 1111111111111111111111111111111111111111\0branch refs/heads/main\0\0\
        worktree /c\nd\0HEAD 2222222222222222222222222222222222222222\0detached\0locked kovan: being made\0\0\
        worktree /e\0bare\0\0worktree /f\0HEAD 3333333333333333333333333333333333333333\0branch refs/heads/x\0locked\0prunable gone\0new word\0\0";
    let trees = parse_list(list).unwrap();
    assert_eq!(trees.len(), 4);
    assert_eq!(trees[0].path, Path::new("/a b"));
    assert_eq!(trees[0].branch.as_deref(), Some(&b"refs/heads/main"[..]));
    assert_eq!(trees[1].path, Path::new("/c\nd"));
    assert_eq!(trees[1].locked.as_deref(), Some(BEING_MADE.as_bytes()));
    assert!(trees[1].branch.is_none() && trees[2].bare && trees[2].head.is_none());
    assert_eq!(trees[3].locked.as_deref(), Some(&b""[..]));
    assert!(trees[3].prunable && !trees[0].prunable && trees[0].locked.is_none());
    // An attribute that belongs to nothing is no list.
    assert!(parse_list(b"HEAD 1\0").is_none());
    assert_eq!(parse_list(b""), Some(vec![]));
}

#[test]
fn a_clean_worktree_has_nothing_to_lose() {
    let root = Root::new();
    let (repo, tree) = root.pair();
    let found = root.look(&tree);
    assert_eq!(found, Findings::default());
    assert!(!found.refuses());
    // Both sides give the same list, and only the linked one has a folder of its own.
    assert_eq!(list(&repo).unwrap(), list(&tree).unwrap());
    assert!(folder(&tree)
        .unwrap()
        .starts_with(repo.join(".git/worktrees")));
    assert!(folder(&repo).is_err());
}

#[test]
fn something_else_where_a_link_was_keeps_it() {
    let found = Findings {
        swapped: vec!["node_modules".into()],
        ..Findings::default()
    };
    assert!(found.refuses() && !Findings::default().refuses());
}

#[test]
fn what_git_shows_is_found() {
    let root = Root::new();
    let (_, tree) = root.pair();
    fs::write(tree.join("file"), "changed\n").unwrap();
    fs::write(tree.join("new one"), "").unwrap();
    fs::write(tree.join("staged"), "").unwrap();
    root.git(&tree, &["add", "staged"]);
    fs::create_dir(tree.join("build")).unwrap();
    fs::write(tree.join("build/out"), "").unwrap();
    fs::write(tree.join(".env"), "").unwrap();
    let mut found = root.look(&tree);
    found.changed.sort();
    found.ignored.sort();
    assert_eq!(found.changed, [Path::new("file"), Path::new("staged")]);
    assert_eq!(found.untracked, [Path::new("new one")]);
    assert_eq!(found.ignored, [Path::new(".env"), Path::new("build/")]);
    assert!(found.refuses());

    // Ignored files alone do not refuse by themselves: the person names them.
    for name in ["new one", "staged"] {
        fs::remove_file(tree.join(name)).unwrap();
    }
    root.git(&tree, &["reset", "--quiet", "--hard"]);
    let found = root.look(&tree);
    assert!(!found.refuses() && found.ignored.len() == 2, "{found:?}");

    fs::remove_file(tree.join("file")).unwrap();
    let found = root.look(&tree);
    assert!(found.refuses() && found.changed == [Path::new("file")]);
}

/// Four ways in which `git status` is empty, `git worktree remove` goes through, and the only copy is gone.
#[test]
fn what_git_does_not_say_is_found() {
    // 1. A setting that hides untracked files.
    let root = Root::new();
    let (repo, tree) = root.pair();
    root.git(&repo, &["config", "status.showUntrackedFiles", "no"]);
    fs::write(tree.join("notes"), "").unwrap();
    assert_eq!(root.git(&tree, &["status", "--porcelain"]), "");
    let found = root.look(&tree);
    assert!(found.refuses() && found.untracked == [Path::new("notes")]);
    fs::remove_file(tree.join("notes")).unwrap();

    // 2. A mark in the index.
    for mark in ["skip-worktree", "assume-unchanged"] {
        root.git(&tree, &["update-index", &format!("--{mark}"), "file"]);
        fs::write(tree.join("file"), "my own settings\n").unwrap();
        assert_eq!(root.git(&tree, &["status", "--porcelain"]), "", "{mark}");
        let found = root.look(&tree);
        assert!(
            found.refuses() && found.hidden == [Path::new("file")],
            "{mark}: {found:?}"
        );
        root.git(&tree, &["update-index", &format!("--no-{mark}"), "file"]);
        root.git(&tree, &["checkout", "--quiet", "--", "file"]);
    }
    assert_eq!(root.look(&tree), Findings::default());

    // 3. A rebase that has stopped, with work that was not committed.
    fs::write(tree.join("file"), "not committed\n").unwrap();
    let own = folder(&tree).unwrap();
    let base = root.git(&tree, &["rev-parse", "HEAD~1"]);
    let todo = "--exec=false";
    let stopped = Command::new("/usr/bin/git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
        .args(["rebase", "--quiet", "--autostash", todo, &base])
        .current_dir(&tree)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &root.0)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(!stopped.status.success() && own.join("rebase-merge/autostash").is_file());
    assert_eq!(root.git(&tree, &["status", "--porcelain"]), "");
    let found = root.look(&tree);
    assert!(
        found.refuses() && found.under_way == Some("rebase"),
        "{found:?}"
    );
    root.git(&tree, &["rebase", "--abort"]);
    root.git(&tree, &["checkout", "--quiet", "--", "file"]);

    // 4. A commit on a detached HEAD, and back to the branch.
    root.git(&tree, &["checkout", "--quiet", "--detach"]);
    root.git(
        &tree,
        &["commit", "--quiet", "--allow-empty", "-m", "alone"],
    );
    let alone = root.git(&tree, &["rev-parse", "HEAD"]);
    let found = root.look(&tree);
    assert_eq!(found.only_here, [alone.as_str()], "still on it");
    root.git(&tree, &["checkout", "--quiet", "kovan/one"]);
    assert_eq!(root.git(&tree, &["status", "--porcelain"]), "");
    assert_eq!(root.look(&tree).only_here, [alone.as_str()], "gone back");
    // A branch that holds it makes it safe.
    root.git(&tree, &["branch", "keep", &alone]);
    assert!(root.look(&tree).only_here.is_empty());
}

#[test]
fn commits_on_the_branch_alone_are_told_apart() {
    let root = Root::new();
    let (_, tree) = root.pair();
    root.git(&tree, &["commit", "--quiet", "--allow-empty", "-m", "work"]);
    let work = root.git(&tree, &["rev-parse", "HEAD"]);
    let found = root.look(&tree);
    assert_eq!(found.only_branch, [work]);
    assert!(found.only_here.is_empty() && !found.refuses());
}

/// The settings of the repository, and variables of whoever calls, run nothing here.
#[test]
fn looking_runs_no_program_of_the_repository() {
    let root = Root::new();
    let (repo, tree) = root.pair();
    let mark = root.0.join("it-ran");
    let touch = format!("touch '{}'; cat", mark.display());
    fs::create_dir_all(repo.join(".git/info")).unwrap();
    fs::write(repo.join(".git/info/attributes"), "file filter=own\n").unwrap();
    for (name, value) in [
        ("filter.own.clean", touch.as_str()),
        ("filter.own.required", "true"),
        ("core.fsmonitor", &touch),
    ] {
        root.git(&repo, &["config", name, value]);
    }
    // One that shows itself only on the branches of KOVAN.
    let more = root.0.join("more");
    fs::write(
        &more,
        format!("[filter \"own\"]\n\tsmudge = {touch}\n\tprocess = {touch}\n"),
    )
    .unwrap();
    root.git(
        &repo,
        &[
            "config",
            "includeIf.onbranch:kovan/**.path",
            &more.display().to_string(),
        ],
    );
    fs::write(tree.join("file"), "changed\n").unwrap();
    let _ = fs::remove_file(&mark);
    let found = root.look(&tree);
    let filtered = [(PathBuf::from("file"), "own".to_owned())];
    assert!(!mark.exists() && found.changed.is_empty(), "{found:?}");
    assert!(found.filtered == filtered && found.refuses(), "{found:?}");

    // A hook that stands in the config is named, and nothing goes on.
    root.git(&repo, &["config", "hook.mine.command", "true"]);
    let trees = list(&tree).unwrap();
    let said = look(trees.iter().find(|t| t.path == tree).unwrap()).unwrap_err();
    assert!(said.to_string().contains("hook.mine"), "{said}");
}

/// From the first look to the last: made, looked at, and gone again.
#[test]
fn one_is_made_and_nothing_of_the_person_moves() {
    let root = Root::new();
    let (repo, _) = root.pair();
    let home = root.0.join("home");
    fs::create_dir(&home).unwrap();
    fs::create_dir(repo.join("sub")).unwrap();
    fs::write(repo.join("sub/in"), "in\n").unwrap();
    root.git(&repo, &["add", "sub"]);
    root.git(&repo, &["commit", "--quiet", "-m", "three"]);
    fs::write(repo.join("file"), "not committed\n").unwrap();
    fs::write(repo.join("staged"), "").unwrap();
    root.git(&repo, &["add", "staged"]);
    // No hook and no filter runs, also none that shows itself only on the new branch.
    let mark = root.0.join("it-ran");
    let hook = repo.join(".git/hooks/post-checkout");
    fs::create_dir_all(repo.join(".git/hooks")).unwrap();
    fs::create_dir_all(repo.join(".git/info")).unwrap();
    fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", mark.display())).unwrap();
    let run = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(&hook, run).unwrap();
    fs::write(repo.join(".git/info/attributes"), "file filter=own\n").unwrap();
    let more = root.0.join("more");
    let smudge = format!("touch '{}'; cat", mark.display());
    let words = format!("[filter \"own\"]\n\tsmudge = {smudge}\n\trequired = true\n");
    fs::write(&more, words).unwrap();
    let key = "includeIf.onbranch:kovan/**.path";
    root.git(&repo, &["config", key, &more.display().to_string()]);

    let index = fs::read(repo.join(".git/index")).unwrap();
    let plan = make::plan(&home, &repo.join("sub"), "new", &[]).unwrap();
    assert!(!home.join(".local").exists(), "a look has made a folder");
    assert_eq!(
        (plan.left_behind, plan.below.as_path()),
        (2, Path::new("sub"))
    );
    let start = make::make(&home, &plan).unwrap();
    assert_eq!(start, plan.path.join("sub"));
    assert_eq!(fs::read(start.join("in")).unwrap(), b"in\n");
    assert_eq!(fs::read(plan.path.join("file")).unwrap(), b"two\n");
    assert!(!plan.path.join("staged").exists() && !mark.exists());
    assert_eq!(fs::read(repo.join(".git/index")).unwrap(), index);
    assert_eq!(fs::read(repo.join("file")).unwrap(), b"not committed\n");

    let place = away::place(&home).unwrap().unwrap();
    let trees = list(&repo).unwrap();
    let tree = trees.iter().find(|tree| tree.path == plan.path).unwrap();
    assert_eq!(tree.branch.as_deref(), Some(&b"refs/heads/kovan/new"[..]));
    let own = away::own(&place, tree).unwrap();
    assert!(matches!(own, Some(away::Own::Ready(_))), "{own:?}");
    assert_eq!(look(tree).unwrap(), Findings::default());
    // The same name once more, and its branch without the folder.
    assert!(make::plan(&home, &repo, "new", &[]).is_err());
    away::remove(&repo, tree, false, &[], |_| false).unwrap();
    let said = make::plan(&home, &repo, "new", &[])
        .unwrap_err()
        .to_string();
    assert!(said.contains("branch kovan/new"), "{said}");
    assert!(!mark.exists());
}

#[test]
fn what_speaks_against_one_is_said_before_a_change() {
    let root = Root::new();
    let (repo, tree) = root.pair();
    let home = root.0.join("home");
    fs::create_dir(&home).unwrap();
    let says = |dir: &Path, word: &str| {
        let said = make::plan(&home, dir, "new", &[]).unwrap_err().to_string();
        assert!(said.contains(word), "{word}: {said}");
        assert!(!home.join(".local").exists(), "{word}");
    };
    fs::create_dir(repo.join("build")).unwrap();
    says(&repo.join("build"), "not in the commit");
    for (key, value) in [
        ("core.sparseCheckout", "true"),
        ("remote.origin.promisor", "true"),
        ("hook.mine.command", "true"),
    ] {
        root.git(&repo, &["config", key, value]);
        says(&repo, key.to_lowercase().split('.').next().unwrap());
        root.git(&repo, &["config", "--unset", key]);
    }
    fs::write(repo.join(".git/MERGE_HEAD"), "").unwrap();
    says(&repo, "merge");
    // The merge of one worktree is none of the other.
    assert!(make::plan(&home, &tree, "new", &[]).is_ok());
    fs::remove_file(repo.join(".git/MERGE_HEAD")).unwrap();
    // A home that is a repository.
    let inside = make::plan(&repo, &repo, "new", &[])
        .unwrap_err()
        .to_string();
    assert!(inside.contains("inside this repository"), "{inside}");
    // Where a branch `kovan` stands, git has no room for kovan/new.
    root.git(&tree, &["checkout", "--quiet", "--detach"]);
    root.git(&repo, &["branch", "--quiet", "-D", "kovan/one"]);
    root.git(&repo, &["branch", "kovan"]);
    says(&repo, "branch kovan already");
    // No commit yet, and no files at all.
    let young = root.0.join("young");
    fs::create_dir(&young).unwrap();
    root.git(&young, &["init", "--quiet", "--template="]);
    says(&young, "no commit yet");
    let bare = root.0.join("bare");
    fs::create_dir(&bare).unwrap();
    root.git(&bare, &["init", "--quiet", "--bare", "--template="]);
    says(&bare, "bare");
}

/// Settings under which `git status` is empty, `git worktree remove` goes through, and the only copy is gone.
#[test]
fn no_setting_hides_a_file() {
    // 1. A name that differs from a known one in its capitals alone, on a disk that tells them apart.
    let root = Root::new();
    let (repo, tree) = root.pair();
    root.git(&repo, &["config", "core.ignoreCase", "true"]);
    if !tree.join("FILE").exists() {
        fs::write(tree.join("FILE"), "mine\n").unwrap();
        assert_eq!(root.git(&tree, &["status", "--porcelain"]), "");
        let found = root.look(&tree);
        assert!(found.refuses() && found.untracked == [Path::new("FILE")]);
        fs::remove_file(tree.join("FILE")).unwrap();
    }
    root.git(&repo, &["config", "--unset", "core.ignoreCase"]);

    // 2. A change of the same size, with the old time put back.
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(1000);
    let write = |words: &str| {
        fs::write(tree.join("file"), words).unwrap();
        let file = fs::File::options().write(true).open(tree.join("file"));
        file.unwrap().set_modified(old).unwrap();
    };
    for (key, value) in [("core.trustctime", "false"), ("core.checkStat", "minimal")] {
        root.git(&repo, &["config", key, value]);
        write("two\n");
        root.git(&tree, &["update-index", "--refresh"]);
        write("TWO\n");
        assert_eq!(root.git(&tree, &["status", "--porcelain"]), "", "{key}");
        let found = root.look(&tree);
        assert!(
            found.refuses() && found.changed == [Path::new("file")],
            "{key}: {found:?}"
        );
        write("two\n");
        root.git(&repo, &["config", "--unset", key]);
    }
    assert_eq!(root.look(&tree), Findings::default());

    // 3. The worktree's own config sends the look to another folder.
    root.git(&repo, &["config", "extensions.worktreeConfig", "true"]);
    let other = repo.display().to_string();
    root.git(&tree, &["config", "--worktree", "core.worktree", &other]);
    let trees = list(&repo).unwrap();
    let own = trees.iter().find(|t| t.path == tree).unwrap();
    let said = look(own).unwrap_err().to_string();
    assert!(said.contains("core.worktree"), "{said}");
}

/// What a filter takes away on the way into git stands on the disk alone.
#[test]
fn a_filter_hides_nothing() {
    let root = Root::new();
    let (repo, tree) = root.pair();
    root.git(&repo, &["config", "filter.strip.clean", "grep -v result"]);
    fs::write(tree.join(".gitattributes"), "*.book filter=strip\n").unwrap();
    fs::write(tree.join("a.book"), "words\nresult 1\n").unwrap();
    fs::write(tree.join("b.book"), "words\n").unwrap();
    root.git(&tree, &["add", "--all"]);
    root.git(&tree, &["commit", "--quiet", "-m", "books"]);
    assert_eq!(root.git(&tree, &["status", "--porcelain"]), "");
    let found = root.look(&tree);
    let filtered = [(PathBuf::from("a.book"), "strip".to_owned())];
    assert!(found.refuses() && found.filtered == filtered, "{found:?}");
    assert!(found.changed.is_empty());
}

/// git would start a git inside a submodule, by the settings that stand there.
#[test]
fn a_submodule_is_refused_before_a_look_into_it() {
    let root = Root::new();
    let (_, tree) = root.pair();
    let head = root.git(&tree, &["rev-parse", "HEAD"]);
    let entry = format!("160000,{head},lib");
    root.git(&tree, &["update-index", "--add", "--cacheinfo", &entry]);
    let trees = list(&tree).unwrap();
    let own = trees.iter().find(|t| t.path == tree).unwrap();
    let said = look(own).unwrap_err().to_string();
    assert!(said.contains("lib is a submodule"), "{said}");
}

/// git keeps CRLF where its attributes ask for LF: such a file is changed in every new worktree.
#[test]
fn one_is_made_where_git_would_write_other_line_ends() {
    let root = Root::new();
    let (repo, _) = root.pair();
    let home = root.0.join("home");
    fs::create_dir(&home).unwrap();
    fs::write(repo.join("crlf"), "one\r\n").unwrap();
    root.git(&repo, &["add", "crlf"]);
    fs::write(repo.join(".gitattributes"), "crlf text\n").unwrap();
    root.git(&repo, &["add", ".gitattributes"]);
    root.git(&repo, &["commit", "--quiet", "-m", "crlf"]);
    let plan = make::plan(&home, &repo, "new", &[]).unwrap();
    let start = make::make(&home, &plan).unwrap();
    assert_eq!(fs::read(start.join("crlf")).unwrap(), b"one\r\n");
    let trees = list(&repo).unwrap();
    let tree = trees.iter().find(|tree| tree.path == plan.path).unwrap();
    assert!(tree.locked.is_none());
}

/// `git init` in a folder whose files the outer repository knows: the outer one never says a word of it.
#[test]
fn a_repository_in_a_known_folder_is_found() {
    let root = Root::new();
    let (_, tree) = root.pair();
    let inner = tree.join("a/b");
    fs::create_dir_all(&inner).unwrap();
    fs::write(inner.join("in"), "").unwrap();
    root.git(&tree, &["add", "a"]);
    root.git(&tree, &["commit", "--quiet", "-m", "in"]);
    assert!(root.look(&tree).repositories.is_empty());
    root.git(&inner, &["init", "--quiet", "--template="]);
    root.git(&inner, &["add", "in"]);
    root.git(&inner, &["commit", "--quiet", "-m", "inner"]);
    assert_eq!(root.git(&tree, &["status", "--porcelain"]), "");
    let found = root.look(&tree);
    assert!(
        found.refuses() && found.repositories == [Path::new("a/b")],
        "{found:?}"
    );
}

#[test]
fn a_folder_that_nobody_may_read_is_not_clean() {
    use std::os::unix::fs::PermissionsExt;
    let root = Root::new();
    let (_, tree) = root.pair();
    let shut = tree.join("shut");
    fs::create_dir(&shut).unwrap();
    fs::write(shut.join("notes"), "").unwrap();
    let rights = |mode| fs::set_permissions(&shut, fs::Permissions::from_mode(mode)).unwrap();
    rights(0o000);
    // Root reads everything.
    let hidden = fs::read_dir(&shut).is_err();
    let trees = list(&tree).unwrap();
    let said = look(trees.iter().find(|t| t.path == tree).unwrap());
    rights(0o755);
    if hidden {
        let said = said.unwrap_err().to_string();
        assert!(said.contains("could not look at all files"), "{said}");
        assert!(said.contains("shut"), "{said}");
    }
}

/// The look leaves the index of the worktree as it is, and nothing of its own behind.
#[test]
fn a_look_changes_nothing() {
    let root = Root::new();
    let (repo, tree) = root.pair();
    root.git(&repo, &["config", "core.splitIndex", "true"]);
    root.git(&repo, &["config", "core.untrackedCache", "true"]);
    fs::write(tree.join("file"), "changed\n").unwrap();
    fn all(at: &Path, found: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                all(&path, found);
            } else {
                found.push((path.clone(), fs::read(&path).unwrap()));
            }
        }
        found.sort();
    }
    let (mut before, mut after) = (vec![], vec![]);
    all(&root.0, &mut before);
    assert_eq!(root.look(&tree).changed, [Path::new("file")]);
    all(&root.0, &mut after);
    assert!(before == after);
    let known = b"";
    let fresh = Fresh::new(&tree, known.to_vec()).unwrap();
    let folder = fresh.0.clone();
    assert!(folder.is_dir());
    drop(fresh);
    assert!(!folder.exists());
}

#[test]
fn links_come_back_when_git_says_no() {
    let root = Root::new();
    let (repo, tree) = root.pair();
    fs::create_dir(repo.join("build")).unwrap();
    fs::write(repo.join("build/heavy"), "precious").unwrap();
    let link = links::Link {
        name: "build".into(),
        to: repo.join("build"),
    };
    let link = std::slice::from_ref(&link);
    links::put(&tree, link).unwrap();
    // git does not take one away that has a new file.
    fs::write(tree.join("new"), "work").unwrap();
    let trees = list(&repo).unwrap();
    let seen = trees.iter().find(|seen| seen.path == tree).unwrap();
    assert!(away::remove(&repo, seen, false, link, |_| true).is_err());
    assert_eq!(links::seen(&tree, &link[0]).unwrap(), Some(true));
    assert!(tree.join("new").is_file());
    assert_eq!(fs::read(repo.join("build/heavy")).unwrap(), b"precious");
}
