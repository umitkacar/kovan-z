//! Which worktrees are KOVAN's own, who still stands in one, and how one goes. Never by force, and never its branch.
use super::{links::Link, *};
use std::{
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
};

/// One small file in git's own folder for the worktree. It goes with that folder.
pub(crate) const MARK: &str = "kovan-worktree";

/// What the mark says.
#[derive(Debug, PartialEq)]
pub(crate) struct Mark {
    /// The commit that the branch began on.
    pub base: String,
    /// The links that KOVAN has put into the worktree, or was about to.
    pub links: Vec<Link>,
}

fn parse_mark(bytes: &[u8]) -> Option<Mark> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    if value["version"] != 1 {
        return None;
    }
    Some(Mark {
        base: value["base"]
            .as_str()
            .filter(|word| is_commit(word))?
            .into(),
        links: links::from_mark(&value["links"])?,
    })
}

#[derive(Debug, PartialEq)]
pub(crate) enum Own {
    Ready(Mark),
    /// The start was cut off. No agent has ever begun in it.
    Unfinished,
}

/// Whether a real folder of this account stands at `path`. A link there is an error, and so is a folder of somebody else.
pub(super) fn real(path: &Path) -> io::Result<bool> {
    let kind = match path.symlink_metadata() {
        Ok(kind) => kind,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if kind.is_dir() && kind.uid() == rustix::process::geteuid().as_raw() {
        return Ok(true);
    }
    Err(io::Error::other(format!(
        "{} is no folder of yours",
        path.display()
    )))
}

/// The folder in which KOVAN makes its worktrees. None while there is none. `.local/share` itself may be a link.
pub(crate) fn place(home: &Path) -> io::Result<Option<PathBuf>> {
    let mut at = match fs::canonicalize(home.join(".local/share")) {
        Ok(share) => share,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    for part in ["kovan", "worktrees"] {
        at.push(part);
        if !real(&at)? {
            return Ok(None);
        }
    }
    Ok(Some(at))
}

/// Whether KOVAN has made this worktree. The mark alone proves nothing, since an agent can write one: the place has to be
/// right as well, `place/REPOSITORY/NAME`, and git's folder and the worktree have to name each other.
pub(crate) fn own(place: &Path, tree: &Tree) -> io::Result<Option<Own>> {
    let Ok(rest) = tree.path.strip_prefix(place) else {
        return Ok(None);
    };
    if rest.components().count() != 2 {
        return Ok(None);
    }
    for step in [tree.path.parent().unwrap_or(place), &tree.path] {
        if !real(step)? {
            return Ok(None);
        }
    }
    let folder = folder(&tree.path)?;
    if tree.locked.as_deref() == Some(BEING_MADE.as_bytes()) {
        return Ok(Some(Own::Unfinished));
    }
    Ok(mark(&folder)?.map(Own::Ready))
}

/// The links of a worktree by its mark, also of one that was never finished. A mark that cannot be read names none: then
/// a link counts as any other file that git does not know.
pub(super) fn links(folder: &Path) -> io::Result<Vec<Link>> {
    Ok(mark(folder)?.map(|mark| mark.links).unwrap_or_default())
}

fn mark(folder: &Path) -> io::Result<Option<Mark>> {
    let mut bytes = vec![];
    // A pipe in its place must not hold us up.
    let flags = (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits();
    match fs::OpenOptions::new()
        .read(true)
        .custom_flags(flags as i32)
        .open(folder.join(MARK))
    {
        Ok(file) if file.metadata()?.is_file() => {
            file.take(64 * 1024).read_to_end(&mut bytes)?;
        }
        Ok(_) => return Ok(None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    }
    Ok(parse_mark(&bytes))
}

/// The worktrees below KOVAN's own folder, whatever repository they belong to.
pub(crate) fn everywhere(place: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = vec![];
    for repository in fs::read_dir(place)? {
        let repository = repository?;
        if !repository.file_type()?.is_dir() {
            continue;
        }
        for tree in fs::read_dir(repository.path())? {
            let tree = tree?;
            if tree.file_type()?.is_dir() {
                found.push(tree.path());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The processes of this account whose folder is `tree` or lies in it. The programs in all panes are among them.
#[cfg(target_os = "linux")]
pub(crate) fn inside(tree: &Path) -> io::Result<Vec<(u32, String)>> {
    let mut found = vec![];
    for entry in fs::read_dir("/proc")? {
        let entry = entry?;
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
            continue;
        };
        // One that has just ended, or that belongs to somebody else, has no folder to read.
        let Ok(at) = fs::read_link(entry.path().join("cwd")) else {
            continue;
        };
        if at.starts_with(tree) {
            let name = fs::read_to_string(entry.path().join("comm")).unwrap_or_default();
            found.push((pid, name.trim_end().to_owned()));
        }
    }
    Ok(found)
}

/// Every process of this account.
#[cfg(target_os = "macos")]
pub(crate) fn of_this_account() -> io::Result<Vec<i32>> {
    const PROC_UID_ONLY: u32 = 4; // sys/proc_info.h
    let me = rustix::process::geteuid().as_raw();
    let mut ids = vec![0i32; 1024];
    let count = loop {
        let size =
            i32::try_from(std::mem::size_of_val(ids.as_slice())).map_err(io::Error::other)?;
        // SAFETY: the buffer is writable for the call, and its size in bytes is passed exactly.
        let filled =
            unsafe { libc::proc_listpids(PROC_UID_ONLY, me, ids.as_mut_ptr().cast(), size) };
        if filled <= 0 {
            return Err(io::Error::last_os_error());
        }
        let count = usize::try_from(filled).map_err(io::Error::other)? / std::mem::size_of::<i32>();
        if count < ids.len() {
            break count;
        }
        // A list that fills the buffer may have been cut.
        ids = vec![0; ids.len() * 2];
    };
    ids.truncate(count);
    ids.retain(|pid| *pid > 0);
    Ok(ids)
}

/// The processes of this account whose folder is `tree` or lies in it. The programs in all panes are among them.
#[cfg(target_os = "macos")]
pub(crate) fn inside(tree: &Path) -> io::Result<Vec<(u32, String)>> {
    let mut found = vec![];
    for pid in of_this_account()? {
        // SAFETY: the record holds only numbers and letters; all zeros is a value of it.
        let mut info: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
        let size = i32::try_from(std::mem::size_of_val(&info)).map_err(io::Error::other)?;
        // SAFETY: the record is writable for the call, and its size is passed exactly.
        let read = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDVNODEPATHINFO,
                0,
                (&raw mut info).cast(),
                size,
            )
        };
        if read != size {
            continue;
        }
        let path: Vec<u8> = info
            .pvi_cdir
            .vip_path
            .iter()
            .flatten()
            .map(|c| *c as u8)
            .take_while(|b| *b != 0)
            .collect();
        if Path::new(OsStr::from_bytes(&path)).starts_with(tree) {
            found.push((u32::try_from(pid).unwrap_or(0), String::new()));
        }
    }
    Ok(found)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) fn inside(_: &Path) -> io::Result<Vec<(u32, String)>> {
    Err(io::Error::other(
        "KOVAN cannot see here who works in a folder",
    ))
}

/// What stands in the ignored files that the person has named.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Dropped {
    pub files: usize,
    /// What looks like a key or a password, with its path in the worktree.
    pub keys: Vec<PathBuf>,
    /// Repositories and worktrees of their own. Agents make some just there.
    pub repositories: Vec<PathBuf>,
    /// There are more than KOVAN has looked at.
    pub more: bool,
}

/// By its name alone, in any case of the letters.
pub(super) fn like_a_key(name: &[u8]) -> bool {
    let name = name.to_ascii_lowercase();
    let starts = [&b".env"[..], b"id_", b"credentials", b"secret", b".netrc"];
    let ends = [
        &b".pem"[..],
        b".key",
        b".p8",
        b".p12",
        b".pfx",
        b".kdbx",
        b".jks",
        b".keystore",
        b".ovpn",
        b".env",
    ];
    let whole = [&b".npmrc"[..], b".pypirc", b".git-credentials", b".pgpass"];
    starts.iter().any(|word| name.starts_with(word))
        || ends.iter().any(|word| name.ends_with(word))
        || whole.contains(&name.as_slice())
}

const LOOKED_AT: usize = 200_000;

/// Counts what would go, without a step through any link, and none into another file system.
pub(crate) fn dropped(tree: &Path, names: &[PathBuf]) -> io::Result<Dropped> {
    let mut found = Dropped::default();
    let mut open: Vec<PathBuf> = names.to_vec();
    let disk = tree.symlink_metadata()?.dev();
    while let Some(at) = open.pop() {
        if found.files >= LOOKED_AT {
            found.more = true;
            break;
        }
        let kind = tree.join(&at).symlink_metadata()?;
        if at.file_name().is_some_and(|n| like_a_key(n.as_bytes())) {
            found.keys.push(at.clone());
        }
        if kind.is_dir() {
            if kind.dev() != disk {
                return Err(io::Error::other(format!(
                    "{} is another file system; take it out first",
                    crate::mux::clean(&at.to_string_lossy())
                )));
            }
            let (mut head, mut objects) = (false, false);
            for entry in fs::read_dir(tree.join(&at))? {
                let name = entry?.file_name();
                head |= name == "HEAD";
                objects |= name == "objects";
                if name == ".git" {
                    // Its files are its own matter, and it is named as a whole.
                    found.repositories.push(at.clone());
                }
                open.push(at.join(name));
            }
            // A bare one, and not the inside of one that is named already.
            if head && objects && at.file_name().is_none_or(|name| name != ".git") {
                found.repositories.push(at);
            }
        } else {
            found.files += 1;
        }
    }
    found.keys.sort();
    found.repositories.sort();
    Ok(found)
}

/// Splits the ignored files by the names of the person: what no name covers, and names that cover nothing.
pub(crate) fn unnamed<'a>(
    ignored: &'a [PathBuf],
    names: &'a [PathBuf],
) -> (Vec<&'a Path>, Vec<&'a Path>) {
    let left = ignored
        .iter()
        .filter(|path| !names.iter().any(|name| path.starts_with(name)));
    let idle = names
        .iter()
        .filter(|name| !ignored.iter().any(|path| path.starts_with(name)));
    (
        left.map(PathBuf::as_path).collect(),
        idle.map(PathBuf::as_path).collect(),
    )
}

/// Whether git has an index for this worktree. Without one its start was cut off before the first file.
pub(crate) fn has_index(tree: &Tree) -> io::Result<bool> {
    Ok(folder(&tree.path)?.join("index").symlink_metadata().is_ok())
}

/// Whether nothing stands in the worktree but its `.git`.
pub(crate) fn empty(tree: &Tree) -> io::Result<bool> {
    for entry in fs::read_dir(&tree.path)? {
        if entry?.file_name() != ".git" {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Writes the files that a start which was cut off still owes. What stands there already stays as it is.
fn complete(tree: &Tree) -> io::Result<()> {
    if !has_index(tree)? {
        if !empty(tree)? {
            return Err(io::Error::other("files stand in it that git does not know"));
        }
        // A git that was killed while it wrote the first index leaves its lock. Nobody else has ever worked here.
        let lock = folder(&tree.path)?.join("index.lock");
        if lock.symlink_metadata().is_ok_and(|kind| kind.is_file()) {
            fs::remove_file(lock)?;
        }
        ask(
            quiet(&tree.path, &tree.path)?.args(["read-tree", "HEAD"]),
            None,
            "could not read the commit of the worktree",
        )?;
    }
    // It ends badly when a file is there already. The next look says whether that is the right one.
    run(
        quiet(&tree.path, &tree.path)?.args(["checkout-index", "--all"]),
        None,
        "could not write the files of the worktree",
    )?;
    Ok(())
}

/// Takes the worktree away. The caller holds the lock of the launch and has looked just before; `allows` looks at what a
/// start that was cut off has turned out to hold. git looks once more itself, and refuses what is not clean.
pub(crate) fn remove(
    main: &Path,
    tree: &Tree,
    unfinished: bool,
    links: &[Link],
    allows: impl Fn(&Findings) -> bool,
) -> io::Result<()> {
    if !unfinished {
        return go(main, tree, links);
    }
    let path = tree.path.as_os_str();
    ask(
        git(main)?.args(["worktree", "unlock"]).arg(path),
        None,
        "could not unlock the worktree",
    )?;
    let result = complete(tree).and_then(|()| look(tree)).and_then(|found| {
        if allows(&found) && found.missing.is_empty() {
            go(main, tree, &found.links)
        } else {
            Err(io::Error::other(
                "more stands in it than its start has written",
            ))
        }
    });
    if result.is_err() && tree.path.symlink_metadata().is_ok() {
        // It stays what it was: not finished.
        let _ = ask(
            git(main)?
                .args(["worktree", "lock", "--reason", BEING_MADE])
                .arg(path),
            None,
            "could not lock the worktree again",
        );
    }
    result
}

/// The links first, so that git meets none of them. When git says no, they stand there again.
fn go(main: &Path, tree: &Tree, links: &[Link]) -> io::Result<()> {
    links::take(&tree.path, links)?;
    let gone = ask(
        quiet(&tree.path, main)?
            .args(["worktree", "remove"])
            .arg(&tree.path),
        None,
        "git has not taken the worktree away",
    );
    if let Err(error) = gone {
        if folder(&tree.path).is_ok() {
            links::put(&tree.path, links)?;
        }
        return Err(error);
    }
    if tree.path.symlink_metadata().is_ok() {
        return Err(io::Error::other("something of the worktree is still there"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_whole_or_none() {
        let base = "1".repeat(40);
        let mark = |text: &str| parse_mark(text.as_bytes());
        let whole = format!(r#"{{"version":1,"base":"{base}","links":[]}}"#);
        assert_eq!(
            mark(&whole),
            Some(Mark {
                base,
                links: vec![]
            })
        );
        for bad in [
            "",
            "{}",
            "[]",
            r#"{"version":1,"base":"main","links":[]}"#,
            &whole.replace(":1,", ":2,"),
            &whole.replace(",\"links\":[]", ""),
            &whole.replace("[]", r#"[{"name":"../x","to":"/x"}]"#),
        ] {
            assert_eq!(mark(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_name_covers_whole_parts_of_a_path_alone() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        let ignored = paths(&["target/", "targets/", "app/node_modules/", ".env"]);
        let names = paths(&["target", "app", "nothing"]);
        let (left, idle) = unnamed(&ignored, &names);
        assert_eq!(left, [Path::new("targets/"), Path::new(".env")]);
        assert_eq!(idle, [Path::new("nothing")]);
    }

    #[test]
    fn keys_are_known_by_their_names() {
        for name in [".env", ".ENV.local", "id_ed25519", "server.PEM", ".npmrc"] {
            assert!(like_a_key(name.as_bytes()), "{name}");
        }
        for name in ["environment", "keys.rs", "main.o", "npmrc"] {
            assert!(!like_a_key(name.as_bytes()), "{name}");
        }
    }
}
