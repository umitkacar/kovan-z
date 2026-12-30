//! Making a worktree on a new branch. Everything that speaks against it is asked before the first change, and a start that
//! is cut off stays locked with the reason `BEING_MADE`, so that nobody takes it for a finished one.
use super::{away, links::Link, *};
use std::{
    io::Write,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
};

const NAME: usize = 40;

/// What would be made. Nothing has changed yet.
#[derive(Debug, PartialEq)]
pub(crate) struct Plan {
    pub name: String,
    /// Without `refs/heads/`.
    pub branch: String,
    /// The worktree in which the person stands.
    pub from: PathBuf,
    /// The commit that the branch begins on.
    pub base: String,
    /// KOVAN's folder for this repository, and the new worktree in it.
    pub shelf: PathBuf,
    pub path: PathBuf,
    /// Where the agent starts, below the worktree. Empty for the worktree itself.
    pub below: PathBuf,
    /// What git has to write, in bytes, and what is free there.
    pub size: u64,
    pub free: u64,
    /// Changed or new files of the person. They do not come along.
    pub left_behind: usize,
    /// Filters that KOVAN does not run, so that their files come as git keeps them.
    pub filters: Vec<String>,
    /// Heavy folders of the checkout that the worktree gets as links.
    pub links: Vec<Link>,
}

fn no(words: impl Into<String>) -> io::Error {
    io::Error::other(words.into())
}

/// a-z, 0-9 and `-`, not first.
pub(crate) fn good_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A name out of any words: those of a task, or of a folder.
pub(crate) fn name_of(words: &str) -> String {
    let mut name = String::new();
    for c in words.to_lowercase().chars() {
        let c = match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            // The dot that a capital İ leaves behind.
            '\u{307}' => continue,
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        };
        if c != '-' || !(name.is_empty() || name.ends_with('-')) {
            name.push(c);
        }
        if name.len() == NAME {
            break;
        }
    }
    let name = name.trim_end_matches('-');
    if name.is_empty() { "task" } else { name }.to_owned()
}

/// Eight signs that tell two repositories of one name apart (FNV-1a). No secret, and no proof of anything.
fn signs(path: &Path) -> String {
    let mut sum: u32 = 0x811c_9dc5;
    for byte in path.as_os_str().as_bytes() {
        sum = (sum ^ u32::from(*byte)).wrapping_mul(0x0100_0193);
    }
    format!("{sum:08x}")
}

/// One line of git without its end.
fn line(at: &Path, args: &[&str], failure: &'static str) -> io::Result<Vec<u8>> {
    let mut bytes = ask(git(at)?.args(args), None, failure)?;
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    Ok(bytes)
}

/// Settings under which KOVAN makes none, since it does not know what git would do. An extension is refused until it is known.
fn speaks_against(settings: &[u8]) -> Option<String> {
    for entry in paths(settings) {
        let end = entry.iter().position(|b| *b == b'\n');
        let (key, value) = match end {
            Some(end) => (&entry[..end], &entry[end + 1..]),
            // A key without a value means yes.
            None => (entry, &b"true"[..]),
        };
        let key = String::from_utf8_lossy(key).to_lowercase();
        let off = matches!(
            value.to_ascii_lowercase().as_slice(),
            b"false" | b"no" | b"off" | b"0" | b""
        );
        let known = match key.as_str() {
            "core.worktree" => false,
            "core.sparsecheckout" => off,
            "extensions.objectformat" => true,
            _ if key.starts_with("extensions.") => off,
            _ if key.starts_with("remote.") && key.ends_with(".promisor") => off,
            _ if key.starts_with("remote.") && key.ends_with(".partialclonefilter") => false,
            _ => true,
        };
        if !known {
            return Some(key);
        }
    }
    None
}

/// `git ls-tree -r -l -z`: MODE TYPE NAME SIZE<TAB>PATH. The sum of the sizes; None when a submodule is among them.
fn parse_tree(bytes: &[u8], below: &Path) -> Option<(Option<u64>, bool)> {
    let (mut sum, mut whole, mut tracked) = (0u64, true, below.as_os_str().is_empty());
    for entry in paths(bytes) {
        let tab = entry.iter().position(|b| *b == b'\t')?;
        let words = std::str::from_utf8(&entry[..tab]).ok()?;
        let mut words = words.split_ascii_whitespace();
        let (kind, size) = (words.nth(1)?, words.nth(1)?);
        if kind == "blob" {
            sum = sum.saturating_add(size.parse().ok()?);
        } else {
            whole = false;
        }
        let path = Path::new(OsStr::from_bytes(&entry[tab + 1..]));
        tracked |= path != below && path.starts_with(below);
    }
    Some((whole.then_some(sum), tracked))
}

/// Whether git knows a file at this path or below it, by `git ls-tree -r -l -z`. In any case of the letters, since the
/// worktree may lie where `Build` and `build` are one.
fn holds(files: &[u8], name: &Path) -> bool {
    let name = name.as_os_str().as_bytes().to_ascii_lowercase();
    paths(files).any(|entry| {
        let tab = entry.iter().position(|b| *b == b'\t').unwrap_or(0);
        let path = entry[tab + 1..].to_ascii_lowercase();
        path == name || (path.starts_with(&name) && path.get(name.len()) == Some(&b'/'))
    })
}

/// The rule by which git ignores the path at `at`. One that ends with a slash is for folders alone, and a link is no
/// folder for git. Where nothing stands under the name, git answers as for a file or a link.
fn rule(at: &Path, path: &Path) -> io::Result<Option<Vec<u8>>> {
    let failure = "could not ask git which files it ignores";
    let mut input = path.as_os_str().as_bytes().to_vec();
    input.push(0);
    let answer = run(
        git(at)?.args(["check-ignore", "--verbose", "-z", "--stdin"]),
        Some(input),
        failure,
    )?;
    // "None" is an end with 1 and without a word. A fault has words, and it must not be taken for "none".
    if !answer.good && !answer.words.is_empty() {
        let words = String::from_utf8_lossy(&answer.words);
        return Err(no(format!(
            "{failure}: {}",
            crate::mux::clean(words.trim())
        )));
    }
    // Its file, the line in it, the rule, the path.
    let rule = answer.out.split(|b| *b == 0).nth(2).map(<[u8]>::to_vec);
    Ok(rule.filter(|rule| !rule.is_empty() && !rule.starts_with(b"!")))
}

/// What git has to say of the folders that shall be linked, before anything is made.
fn ask_about(from: &Path, files: &[u8], links: &[Link]) -> io::Result<()> {
    for link in links {
        let shown = crate::mux::clean(&link.name.to_string_lossy());
        let staged = ask(
            git(from)?
                .args(["--literal-pathspecs", "ls-files", "-z", "--"])
                .arg(&link.name),
            None,
            "could not read the index of the repository",
        )?;
        if holds(files, &link.name) || !staged.is_empty() {
            return Err(no(format!("no link to {shown}: git knows files in it")));
        }
        // Below a folder that git ignores as a whole nothing can come into a commit.
        let mut above = link.name.parent();
        let mut covered = false;
        while let Some(path) = above.filter(|path| !path.as_os_str().is_empty()) {
            covered |= rule(from, path)?.is_some();
            above = path.parent();
        }
        if !covered && rule(from, &link.name)?.is_none_or(|rule| rule.ends_with(b"/")) {
            return Err(no(not_ignored(&shown)));
        }
    }
    Ok(())
}

fn not_ignored(name: &str) -> String {
    format!(
        "no link to {name}: git would take the link for a new file, and an agent could commit it. A line /{name} \
         without a slash at its end helps, in a .gitignore that is committed or in .git/info/exclude"
    )
}

/// Looks at everything that speaks against it. It changes nothing.
pub(crate) fn plan(home: &Path, dir: &Path, name: &str, links: &[PathBuf]) -> io::Result<Plan> {
    if !good_name(name) {
        return Err(no(format!(
            "a name has a-z, 0-9 and -, begins with no -, and is at most {NAME} long"
        )));
    }
    let dir = fs::canonicalize(dir)?;
    let trees = list(&dir)?;
    if trees.first().is_none_or(|main| main.bare) {
        return Err(no(
            "this repository is bare; KOVAN makes no worktree of one",
        ));
    }
    let failure = "could not find the root of the repository";
    let from = owned(&line(&dir, &["rev-parse", "--show-toplevel"], failure)?);
    let from = fs::canonicalize(from)?;
    let below = dir
        .strip_prefix(&from)
        .map_err(|_| no("this folder lies outside of the repository's files"))?
        .to_owned();
    let failure = "could not find git's own folder of the repository";
    let place = |word: &str| -> io::Result<PathBuf> {
        let args = ["rev-parse", "--path-format=absolute", word];
        fs::canonicalize(owned(&line(&dir, &args, failure)?))
    };
    let (own, common) = (place("--git-dir")?, place("--git-common-dir")?);
    let me = rustix::process::geteuid().as_raw();
    for path in [&from, &common] {
        if path.metadata()?.uid() != me {
            return Err(no(format!("{} belongs to somebody else", path.display())));
        }
    }
    let every = ask(
        git(&dir)?.args(["config", "--null", "--list"]),
        None,
        "could not read the settings of git",
    )?;
    if let Some(key) = speaks_against(&every) {
        return Err(no(format!(
            "the git config here sets {key}; KOVAN makes no worktree with that"
        )));
    }
    if let Some(what) = under_way(&own) {
        return Err(no(format!("a {what} is under way here; end it first")));
    }
    let base = line(
        &dir,
        &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"],
        "this repository has no commit yet",
    )?;
    let base = String::from_utf8(base).map_err(io::Error::other)?;
    if !is_commit(&base) {
        return Err(no("git printed words that KOVAN does not know"));
    }

    let files = ask(
        git(&from)?.args(["ls-tree", "-r", "-l", "-z", "--full-tree", &base]),
        None,
        "could not read the files of the commit",
    )?;
    let (size, tracked) = parse_tree(&files, &below)
        .ok_or_else(|| no("git printed words that KOVAN does not know"))?;
    let size =
        size.ok_or_else(|| no("this repository has submodules; KOVAN does not make them"))?;
    if !tracked {
        return Err(no(format!(
            "{} is not in the commit, so it would not be there in the worktree",
            below.display()
        )));
    }

    let branch = format!("kovan/{name}");
    for taken in ["kovan", &branch] {
        let whole = format!("refs/heads/{taken}");
        let args = ["for-each-ref", "--format=%(refname)", &whole];
        let found = line(&dir, &args, "could not read the branches")?;
        let mut names = found.split(|b| *b == b'\n');
        // git keeps a branch as a file, so kovan/one cannot stand beside kovan/one/two.
        let below = |name: &[u8]| taken == branch && name.starts_with(whole.as_bytes());
        if let Some(name) = names.find(|name| *name == whole.as_bytes() || below(name)) {
            let name = String::from_utf8_lossy(name.strip_prefix(b"refs/heads/").unwrap_or(name));
            return Err(no(format!(
                "there is a branch {} already",
                crate::mux::clean(&name)
            )));
        }
    }

    // The folder above the common one names the repository; git's own is mostly called .git.
    let named = if common.file_name().is_some_and(|name| name == ".git") {
        common.parent()
    } else {
        Some(common.as_path())
    };
    let named = named.and_then(Path::file_name).unwrap_or_default();
    let shelf = format!("{}-{}", name_of(&named.to_string_lossy()), signs(&common));
    let share = home.join(".local/share");
    let share = fs::canonicalize(&share).unwrap_or(share);
    let shelf = share.join("kovan/worktrees").join(shelf);
    let path = shelf.join(name);
    if path.starts_with(&from) || path.starts_with(&common) {
        return Err(no(
            "KOVAN's folder for worktrees lies inside this repository",
        ));
    }
    if path.symlink_metadata().is_ok() {
        return Err(no(format!("{} is there already", path.display())));
    }
    for path in [&path, &common, &from] {
        if path.as_os_str().as_bytes().contains(&b'\n') {
            return Err(no(
                "a path with a line end is more than git's files can hold",
            ));
        }
    }
    let links = links::check(&from, &shelf, links)?;
    ask_about(&from, &files, &links)?;
    let there = path.ancestors().find(|step| step.is_dir());
    let room = rustix::fs::statvfs(there.unwrap_or(home))?;
    let free = room.f_bavail.saturating_mul(room.f_frsize);
    // Whole blocks, git's index and a little more for whoever works there.
    let needed = size.saturating_add(size / 4).saturating_add(16 << 20);
    if free < needed {
        return Err(no(format!(
            "not enough room for the files: {} MiB needed, {} MiB free",
            needed >> 20,
            free >> 20
        )));
    }

    let status = ask(
        quiet(&dir, &from)?.args(["status", "--porcelain=v1", "-z", "--no-renames"]),
        None,
        "could not look at the files of the repository",
    )?;
    let keys = settings(&dir)?;
    let mut filters: Vec<String> = paths(&keys)
        .filter_map(|key| key.strip_prefix(b"filter."))
        .filter_map(|rest| rest.rsplitn(2, |b| *b == b'.').nth(1))
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect();
    filters.sort();
    filters.dedup();
    Ok(Plan {
        name: name.into(),
        branch,
        from,
        base,
        shelf,
        path,
        below,
        size,
        free,
        left_behind: paths(&status).count(),
        filters,
        links,
    })
}

/// KOVAN's own folders, one step after the other, for this account alone. A link on the way is an error.
fn make_shelf(home: &Path, shelf: &Path) -> io::Result<()> {
    let share = home.join(".local/share");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&share)?;
    let share = fs::canonicalize(share)?;
    let mut at = share.clone();
    for part in shelf
        .strip_prefix(&share)
        .map_err(|_| no("KOVAN's folder for worktrees has moved meanwhile"))?
    {
        at.push(part);
        if !away::real(&at)? {
            fs::DirBuilder::new().mode(0o700).create(&at)?;
            away::real(&at)?;
        }
    }
    Ok(())
}

/// Makes it, and gives the folder in which the agent starts. The caller holds the lock of the launch and has made the plan
/// anew under it. On an error nothing is taken back: what is there stands in the list as not finished.
pub(crate) fn make(home: &Path, plan: &Plan) -> io::Result<PathBuf> {
    make_shelf(home, &plan.shelf)?;
    ask(
        quiet(&plan.from, &plan.from)?
            .args(["worktree", "add", "--quiet", "--no-checkout"])
            .args(["--lock", "--reason", BEING_MADE, "-b", &plan.branch])
            .arg(&plan.path)
            .arg(&plan.base),
        None,
        "git has not made the worktree",
    )?;
    let folder = folder(&plan.path)?;
    let mark = serde_json::json!({ "version": 1, "base": plan.base, "links": links::to_mark(&plan.links) });
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(folder.join(away::MARK))?;
    file.write_all(format!("{mark}\n").as_bytes())?;
    file.sync_all()?;
    // From here on git is asked in the new worktree: what is set for its branch or its folder alone shows only there.
    let every = ask(
        git(&plan.path)?.args(["config", "--null", "--list"]),
        None,
        "could not read the settings of git",
    )?;
    if let Some(key) = speaks_against(&every) {
        return Err(no(format!(
            "the git config of the new worktree sets {key}; KOVAN does not go on with that"
        )));
    }
    for (args, failure) in [
        (["read-tree", "HEAD"], "could not read the commit"),
        (
            ["checkout-index", "--all"],
            "could not write the files of the worktree",
        ),
    ] {
        ask(quiet(&plan.path, &plan.path)?.args(args), None, failure)?;
    }
    // git remembers what it has written, so that the next look need not read every file. It ends badly where git keeps line
    // ends that it would write in another way: such a file is changed from its first moment, in every worktree of git.
    run(
        quiet(&plan.path, &plan.path)?.args(["update-index", "-q", "--refresh"]),
        None,
        "could not refresh the index of the worktree",
    )?;
    for link in &plan.links {
        // The rules of the commit count here, and nothing stands under the name yet.
        if rule(&plan.path, &link.name)?.is_none() {
            let shown = crate::mux::clean(&link.name.to_string_lossy());
            return Err(no(not_ignored(&shown)));
        }
    }
    links::put(&plan.path, &plan.links)?;
    let mut start = plan.path.clone();
    for part in &plan.below {
        start.push(part);
        if !start.symlink_metadata()?.is_dir() {
            return Err(no(format!("{} is no folder there", start.display())));
        }
    }
    ask(
        git(&plan.from)?
            .args(["worktree", "unlock"])
            .arg(&plan.path),
        None,
        "could not unlock the worktree",
    )?;
    Ok(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fault_of_git_is_not_taken_for_none() {
        let name = format!("kovan-rule-{}", std::process::id());
        let bare = std::env::temp_dir().join(name);
        fs::create_dir_all(&bare).unwrap();
        let said = rule(&bare, Path::new("x")).unwrap_err().to_string();
        fs::remove_dir(&bare).unwrap();
        assert!(said.contains("which files it ignores: "), "{said}");
    }

    #[test]
    fn names_are_small_and_safe() {
        for good in ["a", "fix-2", &"a".repeat(40)] {
            assert!(good_name(good), "{good}");
        }
        let long = "a".repeat(41);
        for bad in ["", "-x", "../x", "A", "a b", "a\nb", "a/b", "ş", &long] {
            assert!(!good_name(bad), "{bad:?}");
        }
        for (words, name) in [
            ("Fix the login page!", "fix-the-login-page"),
            ("Çalışma ağacını İNCELE", "calisma-agacini-incele"),
            ("  --  ", "task"),
            ("修复", "task"),
        ] {
            assert_eq!(name_of(words), name);
        }
        let cut = name_of(&"word ".repeat(20));
        assert!(good_name(&cut) && cut.len() >= 39, "{cut}");
        assert_ne!(signs(Path::new("/a/x")), signs(Path::new("/b/x")));
    }

    #[test]
    fn a_setting_that_is_not_known_speaks_against_it() {
        for good in [
            "extensions.objectformat\nsha256",
            "core.sparsecheckout\nfalse",
            "remote.origin.url\nx",
            "extensions.worktreeconfig\nfalse",
        ] {
            assert_eq!(speaks_against(good.as_bytes()), None, "{good}");
        }
        for bad in [
            "core.worktree\n/elsewhere",
            "core.sparsecheckout",
            "extensions.new\n1",
            "extensions.worktreeConfig\ntrue",
            "remote.origin.promisor\ntrue",
        ] {
            let both = format!("user.name\nx\0{bad}\0");
            assert!(speaks_against(both.as_bytes()).is_some(), "{bad}");
        }
    }

    #[test]
    fn the_files_of_a_commit_are_summed() {
        let list = b"100644 blob 1111 12\ta\x00100644 blob 1111       5\tsub/b c\0";
        let all = |below: &str| parse_tree(list, Path::new(below));
        assert_eq!(all(""), Some((Some(17), true)));
        assert_eq!(all("sub"), Some((Some(17), true)));
        assert_eq!(all("a"), Some((Some(17), false)), "a file is no folder");
        assert_eq!(all("su"), Some((Some(17), false)));
        let more = b"160000 commit 1111       -\tlib\0";
        assert_eq!(parse_tree(more, Path::new("")), Some((None, true)));
        assert_eq!(parse_tree(b"words\0", Path::new("")), None);
    }
}
