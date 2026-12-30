//! Git worktrees that KOVAN has made: what stands in one, before anybody takes it away.
//!
//! Git keeps the list, and KOVAN none of its own. What git calls clean is not enough: it says nothing of ignored files, of
//! files that a mark in the index hides, of a rebase that has stopped, and of commits that only the worktree's own log
//! names. All of them go with the folder, so all of them are looked for here.
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs,
    io::{self, Read, Write},
    os::unix::{ffi::OsStrExt, fs::DirBuilderExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

/// The reason of the lock while KOVAN makes a worktree. One that still bears it was never finished.
pub(crate) const BEING_MADE: &str = "kovan: being made";

/// One entry of `git worktree list --porcelain -z`.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Tree {
    pub path: PathBuf,
    pub head: Option<String>,
    /// The whole name, `refs/heads/...`. None on a detached HEAD.
    pub branch: Option<Vec<u8>>,
    pub bare: bool,
    /// The reason may be empty.
    pub locked: Option<Vec<u8>>,
    pub prunable: bool,
}

/// The main worktree comes first, as git prints it. An attribute that is new here is left out.
fn parse_list(bytes: &[u8]) -> Option<Vec<Tree>> {
    let mut trees: Vec<Tree> = vec![];
    for line in bytes.split(|b| *b == 0).filter(|line| !line.is_empty()) {
        let space = line.iter().position(|b| *b == b' ');
        let (word, value) = match space {
            Some(at) => (&line[..at], &line[at + 1..]),
            None => (line, &[][..]),
        };
        if word == b"worktree" {
            trees.push(Tree {
                path: OsStr::from_bytes(value).into(),
                ..Tree::default()
            });
            continue;
        }
        let tree = trees.last_mut()?;
        match word {
            b"HEAD" => tree.head = Some(String::from_utf8(value.to_vec()).ok()?),
            b"branch" => tree.branch = Some(value.to_vec()),
            b"bare" => tree.bare = true,
            b"locked" => tree.locked = Some(value.to_vec()),
            b"prunable" => tree.prunable = true,
            _ => {}
        }
    }
    Some(trees)
}

/// git for work at `at`. Nothing of the surroundings chooses the repository, the config or a program: every `GIT_*` goes,
/// the home is that of the account, and no hook, monitor or filter runs.
fn git(at: &Path) -> io::Result<Command> {
    let home = crate::account::home()
        .ok_or_else(|| io::Error::other("this computer names no home for the account"))?;
    let mut cmd = crate::tools::command_at("git", at)?;
    for (name, _) in std::env::vars_os() {
        if name.as_bytes().starts_with(b"GIT_") {
            cmd.env_remove(name);
        }
    }
    cmd.current_dir(at)
        .env("HOME", home)
        .env_remove("XDG_CONFIG_HOME")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("LC_ALL", "C")
        .arg("--no-pager");
    for setting in [
        "core.hooksPath=/dev/null",
        "core.fsmonitor=false",
        "core.quotePath=false",
        "status.showUntrackedFiles=all",
        "worktree.useRelativePaths=false",
        // Three settings under which git does not see a file that is new or changed.
        "core.ignoreCase=false",
        "core.trustctime=true",
        "core.checkStat=default",
        // An index of our own writes nothing into the repository.
        "core.splitIndex=false",
        "core.untrackedCache=false",
    ] {
        cmd.args(["-c", setting]);
    }
    Ok(cmd)
}

/// The list of the files of a very large repository, and the time to write them all.
const LIMIT: u64 = 256 << 20;
const PATIENCE: Duration = Duration::from_secs(900);

struct Answer {
    good: bool,
    out: Vec<u8>,
    /// What git had to say beside its answer.
    words: Vec<u8>,
}

fn run(cmd: &mut Command, input: Option<Vec<u8>>, failure: &'static str) -> io::Result<Answer> {
    let mut child = cmd
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| io::Error::other(failure))?;
    if let (Some(input), Some(mut pipe)) = (input, child.stdin.take()) {
        // One that ends without reading all of it says so by its end.
        thread::spawn(move || pipe.write_all(&input));
    }
    // Both at once, so that neither pipe can fill and hold git up.
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut data = vec![];
            let read = match pipe {
                Some(pipe) => pipe.take(LIMIT + 1).read_to_end(&mut data),
                None => Ok(0),
            };
            let _ = tx.send(read.map(|_| data));
        });
        rx
    };
    let out = read(child.stdout.take().map(|pipe| Box::new(pipe) as _));
    let words = read(child.stderr.take().map(|pipe| Box::new(pipe) as _));
    let Some(status) = child.wait_timeout(PATIENCE)? else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::new(io::ErrorKind::TimedOut, failure));
    };
    let whole = |from: mpsc::Receiver<io::Result<Vec<u8>>>| {
        from.recv_timeout(Duration::from_secs(5))
            .map_err(|_| io::Error::other(failure))?
    };
    let (out, words) = (whole(out)?, whole(words)?);
    if out.len() as u64 > LIMIT {
        return Err(io::Error::other("git has more to say than KOVAN reads"));
    }
    Ok(Answer {
        good: status.success(),
        out,
        words,
    })
}

fn ask(cmd: &mut Command, input: Option<Vec<u8>>, failure: &'static str) -> io::Result<Vec<u8>> {
    match run(cmd, input, failure)? {
        Answer {
            good: true, out, ..
        } => Ok(out),
        _ => Err(io::Error::other(failure)),
    }
}

/// The names of all settings that count at `at`. Includes for a branch or a folder show only in the worktree itself.
fn settings(at: &Path) -> io::Result<Vec<u8>> {
    ask(
        git(at)?.args(["config", "--null", "--name-only", "--list"]),
        None,
        "could not read the settings of git",
    )
}

/// git for work at `at` with every filter switched off that is configured for `tree`. A hook out of the config is a
/// refusal by name.
fn quiet(tree: &Path, at: &Path) -> io::Result<Command> {
    let keys = settings(tree)?;
    if let Some(hook) = keys
        .split(|b| *b == 0)
        .find(|key| key.to_ascii_lowercase().starts_with(b"hook."))
    {
        return Err(io::Error::other(format!(
            "the git config here names a hook ({}); KOVAN runs none and does not go on",
            String::from_utf8_lossy(hook)
        )));
    }
    if paths(&keys).any(|key| key.eq_ignore_ascii_case(b"core.worktree")) {
        // Then git looks at the files of another folder.
        return Err(io::Error::other(
            "the git config here sets core.worktree; KOVAN does not go on with that",
        ));
    }
    let mut cmd = git(at)?;
    crate::review::disable_filters(&mut cmd, &keys)?;
    Ok(cmd)
}

pub(crate) fn list(at: &Path) -> io::Result<Vec<Tree>> {
    let bytes = ask(
        git(at)?.args(["worktree", "list", "--porcelain", "-z"]),
        None,
        "could not read the worktrees; this needs a git repository and git 2.36 or later",
    )?;
    parse_list(&bytes)
        .ok_or_else(|| io::Error::other("git printed a list that KOVAN does not know"))
}

/// What would go with a worktree.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Findings {
    /// Changed, staged, or missing although git knows it.
    pub changed: Vec<PathBuf>,
    /// Files of a filter that are not on the disk what git keeps, with its name. KOVAN runs no filter, so it cannot say
    /// whether something would be lost.
    pub filtered: Vec<(PathBuf, String)>,
    /// Only for one that was never finished: missing files are no loss there.
    pub missing: Vec<PathBuf>,
    pub untracked: Vec<PathBuf>,
    /// Git deletes these without a word. A folder ends with a slash.
    pub ignored: Vec<PathBuf>,
    /// Files that a mark in the index hides from every look (skip-worktree, assume-unchanged).
    pub hidden: Vec<PathBuf>,
    /// Folders with files that git knows and with a repository of their own. git never names the inner one, and takes it.
    pub repositories: Vec<PathBuf>,
    /// A rebase, a merge and the like that has stopped half way.
    pub under_way: Option<&'static str>,
    /// Commits that only this worktree names. They go with it.
    pub only_here: Vec<String>,
    /// Commits that stand on the branch of this worktree alone. The branch stays.
    pub only_branch: Vec<String>,
    /// Links that KOVAN has made and that stand as they were made. They go, and what they point to stays.
    pub links: Vec<links::Link>,
    /// Where such a link was and something else stands by now.
    pub swapped: Vec<PathBuf>,
}

impl Findings {
    /// Whether something would be lost that no word of the person has named yet.
    pub(crate) fn refuses(&self) -> bool {
        !(self.changed.is_empty()
            && self.filtered.is_empty()
            && self.untracked.is_empty()
            && self.hidden.is_empty()
            && self.repositories.is_empty()
            && self.swapped.is_empty()
            && self.under_way.is_none())
    }
}

fn paths(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split(|b| *b == 0).filter(|part| !part.is_empty())
}

fn owned(bytes: &[u8]) -> PathBuf {
    OsStr::from_bytes(bytes).into()
}

/// `git status --porcelain=v1 -z --no-renames`: two letters, a space, a path.
fn parse_status(bytes: &[u8], found: &mut Findings) -> Option<()> {
    for entry in paths(bytes) {
        let (state, path) = (entry.get(..2)?, owned(entry.get(3..)?));
        match state {
            b"??" => found.untracked.push(path),
            b"!!" => found.ignored.push(path),
            b" D" => found.missing.push(path),
            _ => found.changed.push(path),
        }
    }
    Some(())
}

/// `git ls-files -v -z`: a letter, a space, a path. A small letter stands for assume-unchanged, S for skip-worktree.
fn parse_marks(bytes: &[u8]) -> Option<Vec<PathBuf>> {
    let mut hidden = vec![];
    for entry in paths(bytes) {
        let (letter, path) = (*entry.first()?, entry.get(2..)?);
        if letter.is_ascii_lowercase() || letter == b'S' {
            hidden.push(owned(path));
        }
    }
    Some(hidden)
}

/// One known file, out of `git ls-files -s -z`: MODE NAME STAGE<TAB>PATH.
struct Known<'a> {
    mode: &'a [u8],
    name: &'a [u8],
    path: &'a [u8],
}

fn parse_index(bytes: &[u8]) -> Option<Vec<Known<'_>>> {
    paths(bytes)
        .map(|entry| {
            let tab = entry.iter().position(|b| *b == b'\t')?;
            let mut words = entry[..tab].split(|b| *b == b' ');
            Some(Known {
                mode: words.next()?,
                name: words.next()?,
                path: &entry[tab + 1..],
            })
        })
        .collect()
}

/// The filter of each of these paths that has one.
fn filters_of(at: &Path, paths: &BTreeSet<&[u8]>) -> io::Result<Vec<(PathBuf, String)>> {
    if paths.is_empty() {
        return Ok(vec![]);
    }
    let input = paths.iter().flat_map(|path| [path, &b"\0"[..]].concat());
    // It answers with three parts for each path: the path, the word, its value.
    let bytes = ask(
        git(at)?.args(["check-attr", "-z", "--stdin", "filter"]),
        Some(input.collect()),
        "could not read the attributes of the worktree",
    )?;
    let parts: Vec<&[u8]> = bytes.split(|b| *b == 0).collect();
    Ok(parts
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|[_, _, value]| !matches!(*value, b"unspecified" | b"unset" | b"set"))
        .map(|[path, _, value]| (owned(path), String::from_utf8_lossy(value).into_owned()))
        .collect())
}

/// Finds the files behind a filter that are not on the disk what git keeps, and sets them apart from the changed ones. A
/// filter can take something away on the way into git, the results of a notebook for one: then git calls the file
/// unchanged, and what was taken away stands on the disk alone.
fn set_filtered_apart(at: &Path, known: &[Known<'_>], found: &mut Findings) -> io::Result<()> {
    let mut all: BTreeSet<&[u8]> = known.iter().map(|file| file.path).collect();
    let changed = std::mem::take(&mut found.changed);
    all.extend(changed.iter().map(|path| path.as_os_str().as_bytes()));
    let filters = filters_of(at, &all)?;
    drop(all);
    let mut looked_at = vec![];
    for (path, filter) in filters {
        if changed.contains(&path) {
            found.filtered.push((path, filter));
            continue;
        }
        // One that is not there is no loss, or git has named it already. No filter runs on a link.
        let there = at.join(&path).symlink_metadata();
        if !there.is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let bytes = path.as_os_str().as_bytes();
        if bytes.contains(&b'\n') || bytes.starts_with(b"\"") {
            // The question below has one path on each line, and git takes a quote at its beginning for its own.
            found.filtered.push((path, filter));
            continue;
        }
        looked_at.push((path, filter));
    }
    if !looked_at.is_empty() {
        let input = looked_at
            .iter()
            .flat_map(|(path, _)| [path.as_os_str().as_bytes(), b"\n"].concat());
        let bytes = ask(
            git(at)?.args(["hash-object", "--no-filters", "--stdin-paths"]),
            Some(input.collect()),
            "could not read the files that go through a filter",
        )?;
        let names: Vec<&[u8]> = bytes
            .strip_suffix(b"\n")
            .unwrap_or(&bytes)
            .split(|b| *b == b'\n')
            .collect();
        if names.len() != looked_at.len() {
            return Err(io::Error::other(
                "git printed words that KOVAN does not know",
            ));
        }
        let kept: BTreeMap<&[u8], &[u8]> = known.iter().map(|f| (f.path, f.name)).collect();
        for ((path, filter), name) in looked_at.into_iter().zip(names) {
            let own = path.as_os_str().as_bytes();
            if kept.get(own) != Some(&name) {
                found.filtered.push((path, filter));
            }
        }
    }
    found.changed = changed;
    let filtered = &found.filtered;
    found
        .changed
        .retain(|path| !filtered.iter().any(|(other, _)| other == path));
    Ok(())
}

const UNDER_WAY: [(&str, &str); 7] = [
    ("rebase-merge", "rebase"),
    ("rebase-apply", "rebase or am"),
    ("MERGE_HEAD", "merge"),
    ("CHERRY_PICK_HEAD", "cherry-pick"),
    ("REVERT_HEAD", "revert"),
    ("BISECT_LOG", "bisect"),
    ("sequencer", "cherry-pick or revert"),
];

/// What has stopped half way, by git's own folder for a worktree.
fn under_way(folder: &Path) -> Option<&'static str> {
    UNDER_WAY
        .iter()
        .find(|(name, _)| folder.join(name).symlink_metadata().is_ok())
        .map(|(_, word)| *word)
}

/// Every commit that the worktree's own HEAD log names. A line is `OLD NEW WHO TIME ZONE<TAB>WORDS`.
fn logged(folder: &Path) -> io::Result<BTreeSet<String>> {
    let text = match fs::read(folder.join("logs/HEAD")) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(e),
    };
    Ok(text
        .split(|b| *b == b'\n')
        .flat_map(|line| line.split(|b| *b == b' ').take(2))
        .filter_map(|word| std::str::from_utf8(word).ok())
        .filter(|word| is_commit(word))
        .map(str::to_owned)
        .collect())
}

/// Whole and not the zeros that stand for "none".
fn is_commit(word: &str) -> bool {
    matches!(word.len(), 40 | 64)
        && word.bytes().all(|b| b.is_ascii_hexdigit())
        && word.bytes().any(|b| b != b'0')
}

/// Refs that belong to one worktree and go with it.
const OWN_REFS: [&str; 3] = ["refs/bisect/*", "refs/worktree/*", "refs/rewritten/*"];

/// The commits that can be reached from `from` and from no ref that stays. `but` is one more ref that does not count.
fn only_from(at: &Path, from: &BTreeSet<String>, but: Option<&[u8]>) -> io::Result<Vec<String>> {
    if from.is_empty() {
        return Ok(vec![]);
    }
    let mut cmd = git(at)?;
    // A commit that the log names and git has thrown away already is no loss of today.
    cmd.args(["rev-list", "--ignore-missing", "--stdin", "--not"]);
    for own in OWN_REFS {
        cmd.arg(format!("--exclude={own}"));
    }
    if let Some(but) = but {
        let mut word = b"--exclude=".to_vec();
        word.extend(but);
        cmd.arg(OsStr::from_bytes(&word));
    }
    cmd.arg("--glob=refs/*");
    let input = from.iter().flat_map(|c| [c.as_bytes(), b"\n"].concat());
    let bytes = ask(
        &mut cmd,
        Some(input.collect()),
        "could not compare the commits of the worktree",
    )?;
    let text = String::from_utf8(bytes).map_err(io::Error::other)?;
    Ok(text.lines().map(str::to_owned).collect())
}

/// Git's own folder for the worktree at `tree`, by its `.git` file, and only when that folder names the same worktree.
pub(crate) fn folder(tree: &Path) -> io::Result<PathBuf> {
    let odd = || io::Error::other(format!("{} is no linked worktree", tree.display()));
    let small = |path: &Path| -> io::Result<Vec<u8>> {
        let kind = path.symlink_metadata()?;
        if !kind.is_file() || kind.len() > 8192 {
            return Err(odd());
        }
        fs::read(path)
    };
    let line = |bytes: Vec<u8>| owned(bytes.strip_suffix(b"\n").unwrap_or(&bytes));
    let file = small(&tree.join(".git"))?;
    let to = line(file.strip_prefix(b"gitdir: ").ok_or_else(odd)?.to_vec());
    let folder = fs::canonicalize(tree.join(to))?;
    let back = fs::canonicalize(folder.join(line(small(&folder.join("gitdir"))?)))?;
    if back != fs::canonicalize(tree.join(".git"))? {
        return Err(odd());
    }
    Ok(folder)
}

/// An index beside the real one, for one look. The real one says by size and time that a file is unchanged, and git compares
/// whole seconds: a file that changes in the second of the last look, and gets its old time back, stays unseen. This one has
/// names and contents alone, so git reads every file.
struct Fresh(PathBuf);

impl Fresh {
    /// `known` is what `git ls-files -s -z` has said.
    fn new(at: &Path, known: Vec<u8>) -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        // With the time in it, so that one which a kill has left behind stands in nobody's way.
        let time = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let name = format!("kovan-look-{}-{number}-{time:x}", std::process::id());
        let folder = fs::canonicalize(std::env::temp_dir())?.join(name);
        fs::DirBuilder::new().mode(0o700).create(&folder)?;
        let fresh = Self(folder);
        let failure = "could not prepare the look at the worktree";
        ask(
            quiet(at, at)?.env("GIT_INDEX_FILE", fresh.index()).args([
                "update-index",
                "-z",
                "--index-info",
            ]),
            Some(known),
            failure,
        )?;
        // It reads each file and writes down the times of those that are what git keeps. It ends badly when one is not.
        run(
            quiet(at, at)?.env("GIT_INDEX_FILE", fresh.index()).args([
                "update-index",
                "-q",
                "--refresh",
            ]),
            None,
            failure,
        )?;
        Ok(fresh)
    }

    fn index(&self) -> PathBuf {
        self.0.join("index")
    }
}

impl Drop for Fresh {
    /// Its own two files, by name, and the folder when nothing else stands in it.
    fn drop(&mut self) {
        let _ = fs::remove_file(self.index());
        let _ = fs::remove_file(self.0.join("index.lock"));
        let _ = fs::remove_dir(&self.0);
    }
}

/// Looks at everything that would go with the worktree. It changes nothing there.
pub(crate) fn look(tree: &Tree) -> io::Result<Findings> {
    let at = &tree.path;
    let folder = folder(at)?;
    let mut found = Findings::default();
    let strange = || io::Error::other("git printed words that KOVAN does not know");
    let index = ask(
        git(at)?.args(["ls-files", "-s", "-z"]),
        None,
        "could not read the index of the worktree",
    )?;
    let known = parse_index(&index).ok_or_else(strange)?;
    // Before the status: that one would start a git inside the submodule, by the settings that stand there.
    if let Some(module) = known.iter().find(|file| file.mode == b"160000") {
        return Err(io::Error::other(format!(
            "{} is a submodule; git takes no worktree away that has one",
            crate::mux::clean(&String::from_utf8_lossy(module.path))
        )));
    }
    let folders: BTreeSet<&Path> = known
        .iter()
        .flat_map(|file| Path::new(OsStr::from_bytes(file.path)).ancestors().skip(1))
        .filter(|folder| !folder.as_os_str().is_empty())
        .collect();
    for inner in folders {
        if at.join(inner).join(".git").symlink_metadata().is_ok() {
            found.repositories.push(inner.to_owned());
        }
    }
    let fresh = Fresh::new(at, index.clone())?;
    let status = run(
        quiet(at, at)?.env("GIT_INDEX_FILE", fresh.index()).args([
            "status",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignored=matching",
            "--ignore-submodules=none",
        ]),
        None,
        "could not look at the files of the worktree",
    )?;
    // A folder that nobody may read is only a word beside the answer, and what stands in it is not in the answer.
    if !status.good || !status.words.is_empty() {
        let words = String::from_utf8_lossy(&status.words);
        let first = words.lines().next().unwrap_or_default();
        return Err(io::Error::other(format!(
            "git could not look at all files of the worktree: {}",
            crate::mux::clean(first)
        )));
    }
    parse_status(&status.out, &mut found).ok_or_else(strange)?;
    for link in away::links(&folder)? {
        let name = link.name.as_os_str().as_bytes();
        // One that somebody has given to git is a file of git by now. git takes it as the link that it is.
        if known.iter().any(|file| file.path == name) {
            continue;
        }
        match links::seen(at, &link)? {
            None => {}
            Some(true) => {
                found.ignored.retain(|path| *path != link.name);
                found.untracked.retain(|path| *path != link.name);
                found.links.push(link);
            }
            Some(false) => found.swapped.push(link.name),
        }
    }
    if !found.links.is_empty() {
        // git names an ignored folder as one, also when nothing stands in it but a link of ours.
        let mut left = vec![];
        for path in std::mem::take(&mut found.ignored) {
            let whole = path.as_os_str().as_bytes().ends_with(b"/");
            if !whole || !links::alone(at, &path, &found.links)? {
                left.push(path);
            }
        }
        found.ignored = left;
    }
    if tree.locked.as_deref() != Some(BEING_MADE.as_bytes()) {
        found.changed.append(&mut found.missing);
    }
    set_filtered_apart(at, &known, &mut found)?;
    let marks = ask(
        git(at)?.args(["ls-files", "-v", "-z"]),
        None,
        "could not read the index of the worktree",
    )?;
    found.hidden = parse_marks(&marks).ok_or_else(strange)?;
    found.under_way = under_way(&folder);

    let mut named = logged(&folder)?;
    named.extend(tree.head.iter().filter(|head| is_commit(head)).cloned());
    let own = ask(
        git(at)?
            .args(["for-each-ref", "--format=%(objectname)"])
            .args(OWN_REFS.map(|name| name.trim_end_matches("/*"))),
        None,
        "could not read the refs of the worktree",
    )?;
    named.extend(
        String::from_utf8_lossy(&own)
            .lines()
            .filter(|word| is_commit(word))
            .map(str::to_owned),
    );
    found.only_here = only_from(at, &named, None)?;
    if let (Some(branch), Some(head)) = (&tree.branch, &tree.head) {
        let head = BTreeSet::from([head.clone()]);
        found.only_branch = only_from(at, &head, Some(branch))?;
    }
    Ok(found)
}

pub(crate) mod away;
pub(crate) mod links;
pub(crate) mod make;
#[cfg(test)]
mod tests;
