//! Links from a new worktree to heavy folders of the checkout that git does not know, such as `node_modules`.
//!
//! A link is ONE folder with two names. So taking a worktree away takes the link and never what it points to: every way
//! goes down from an opened folder, step by step, and no step follows a link. `unlink` cannot take a folder.
use super::away::like_a_key;
use rustix::{
    fs::{self as at, AtFlags, FileType, Mode, OFlags},
    io::Errno,
};
use std::{
    ffi::{OsStr, OsString},
    fs, io,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::{Component, Path, PathBuf},
};

/// The folder `to` of the checkout stands in the worktree under `name`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    /// Relative to the root of the checkout and to that of the worktree alike.
    pub name: PathBuf,
    /// The whole path, without a link in it.
    pub to: PathBuf,
}

const MOST: usize = 16;
/// Entries of one folder that are looked at. More is a refusal and no silence.
const LOOKED_AT: usize = 200_000;
/// Files in which Python names other folders are small.
const SMALL: u64 = 1 << 20;

fn no(words: impl Into<String>) -> io::Error {
    io::Error::other(words.into())
}

/// The steps of a relative path. None when it is empty, whole, or goes up.
fn steps(name: &Path) -> Option<Vec<&OsStr>> {
    let mut steps = vec![];
    for (n, part) in name.components().enumerate() {
        match part {
            Component::Normal(step) => steps.push(step),
            Component::CurDir if n == 0 => {}
            _ => return None,
        }
    }
    (!steps.is_empty()).then_some(steps)
}

const FOLDER: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

enum Step {
    Folder(OwnedFd),
    Absent,
    Link,
    NoFolder,
}

/// One step down, never through a link.
fn step(dir: &OwnedFd, name: &OsStr) -> io::Result<Step> {
    match at::openat(dir, name, FOLDER, Mode::empty()) {
        Ok(fd) => Ok(Step::Folder(fd)),
        Err(Errno::NOENT) => Ok(Step::Absent),
        Err(e) => match kind(dir, name)? {
            None => Ok(Step::Absent),
            Some(FileType::Symlink) => Ok(Step::Link),
            Some(FileType::Directory) => Err(e.into()),
            Some(_) => Ok(Step::NoFolder),
        },
    }
}

/// What stands there under this name, a link as a link. None when nothing does.
fn kind(dir: &OwnedFd, name: &OsStr) -> io::Result<Option<FileType>> {
    match at::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => Ok(Some(FileType::from_raw_mode(stat.st_mode))),
        Err(Errno::NOENT) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Whether the folder holds this very name, byte for byte. Some file systems open `node_modules` as `Node_Modules` too, or
/// one letter in two forms, and a rule about names has to see the name that is really there.
fn holds(dir: &OwnedFd, name: &OsStr) -> io::Result<bool> {
    for entry in at::Dir::read_from(dir)? {
        if entry?.file_name().to_bytes() == name.as_bytes() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Checks every folder that the person has named, before anything is made. `from` is the root of the checkout, `shelf`
/// KOVAN's folder for this repository, in which the worktree will lie. Whether git knows a file there, and whether it
/// ignores the name as a link, is asked by the caller.
pub(crate) fn check(from: &Path, shelf: &Path, names: &[PathBuf]) -> io::Result<Vec<Link>> {
    if names.len() > MOST {
        return Err(no(format!("at most {MOST} links")));
    }
    let from = fs::canonicalize(from)?;
    let mut links: Vec<Link> = vec![];
    for name in names {
        let link = check_one(&from, shelf, name)?;
        if let Some(other) = links
            .iter()
            .find(|l| l.name.starts_with(&link.name) || link.name.starts_with(&l.name))
        {
            return Err(no(format!(
                "{} and {} lie in each other",
                other.name.display(),
                link.name.display()
            )));
        }
        links.push(link);
    }
    Ok(links)
}

fn check_one(from: &Path, shelf: &Path, name: &Path) -> io::Result<Link> {
    let shown = crate::mux::clean(&name.to_string_lossy());
    let refuse = |why: &str| no(format!("no link to {shown}: {why}"));
    let steps = steps(name).ok_or_else(|| refuse("name a folder below the repository's root"))?;
    let name: PathBuf = steps.iter().collect();
    if name
        .to_str()
        .is_none_or(|text| text.chars().any(char::is_control))
    {
        return Err(refuse("KOVAN cannot write this name down"));
    }
    for part in &steps {
        let part = part.as_bytes();
        if part.eq_ignore_ascii_case(b".git") {
            return Err(refuse("git's own folder"));
        }
        if like_a_key(part) {
            return Err(refuse("it looks like keys or passwords"));
        }
    }
    let mut dir = at::open(from, FOLDER, Mode::empty())?;
    for part in &steps {
        let next = match step(&dir, part)? {
            Step::Folder(next) => next,
            Step::Absent => {
                return Err(refuse(
                    "there is no such folder below the repository's root",
                ))
            }
            Step::Link => return Err(refuse("a link stands there already, or on the way to it")),
            Step::NoFolder => return Err(refuse("it is no folder")),
        };
        if !holds(&dir, part)? {
            return Err(refuse("the folder there is written in another way"));
        }
        dir = next;
    }
    let to = from.join(&name);
    if to.to_str().is_none() {
        return Err(refuse("KOVAN cannot write its path down"));
    }
    // The shelf lies in kovan/worktrees. It may not be there yet.
    let own = shelf.parent().unwrap_or(shelf);
    if own.starts_with(&to) || to.starts_with(own) {
        return Err(refuse("KOVAN's own folder for worktrees"));
    }
    if let Some(inner) = repository_in(&to)? {
        return Err(refuse(&format!(
            "a repository of its own stands in it ({}), and the agent could change that one",
            crate::mux::clean(&inner.to_string_lossy())
        )));
    }
    let written = |file: &str| {
        to.ancestors()
            .take_while(|at| *at != from)
            .any(|at| at.join(file).is_file())
    };
    if let Some((_, tool)) = BUILT_BY.iter().find(|(file, _)| written(file)) {
        return Err(refuse(&format!(
            "{tool} keeps there what it has built. It goes by times, so this checkout would run what the agent has built"
        )));
    }
    if let Some((entry, target)) = leads_back(from, &to)? {
        return Err(refuse(&format!(
            "{} in it leads back to {}. Through it the agent would run the code of this checkout and not its own",
            crate::mux::clean(&entry.to_string_lossy()),
            crate::mux::clean(&target.to_string_lossy()),
        )));
    }
    Ok(Link { name, to })
}

/// A file that a build tool writes into the folder of its results. There the two checkouts must not meet: what is newer than
/// the sources counts as built from them, whoever has built it.
const BUILT_BY: [(&str, &str); 2] = [(".rustc_info.json", "cargo"), ("CMakeCache.txt", "CMake")];

/// A repository, a clone or a worktree in the folder: its place in it. Looked for in the folder itself and two levels
/// below, where a package manager puts what it has cloned (`src/NAME`, `@SCOPE/NAME`).
fn repository_in(to: &Path) -> io::Result<Option<PathBuf>> {
    let mut left = LOOKED_AT;
    let mut open = vec![(to.to_owned(), 0)];
    while let Some((at, depth)) = open.pop() {
        let git = at.join(".git");
        if git.symlink_metadata().is_ok() {
            return Ok(Some(git.strip_prefix(to).unwrap_or(&git).to_owned()));
        }
        if depth == 2 {
            continue;
        }
        for entry in fs::read_dir(&at)? {
            let entry = entry?;
            left = left.checked_sub(1).ok_or_else(|| too_many(to))?;
            if entry.file_type()?.is_dir() {
                open.push((entry.path(), depth + 1));
            }
        }
    }
    Ok(None)
}

fn too_many(to: &Path) -> io::Error {
    no(format!(
        "no link to {}: more stands in it than KOVAN looks at",
        to.display()
    ))
}

/// Where a path leads in the end. One that leads nowhere is followed by its words alone.
fn leads_to(at: &Path, words: &Path) -> PathBuf {
    let whole = at.join(words);
    if let Ok(real) = fs::canonicalize(&whole) {
        return real;
    }
    let mut path = PathBuf::new();
    for part in whole.components() {
        match part {
            Component::ParentDir => {
                path.pop();
            }
            Component::CurDir => {}
            part => path.push(part),
        }
    }
    path
}

/// Something in the folder that leads into the checkout but not into the folder itself: its place in the folder, and where
/// it leads. Links in the first two levels, and what Python writes down in `site-packages`. Deeper it does not look.
fn leads_back(from: &Path, to: &Path) -> io::Result<Option<(PathBuf, PathBuf)>> {
    let mut left = LOOKED_AT;
    let mut take_one = || {
        left = left.checked_sub(1)?;
        Some(())
    };
    let many = || too_many(to);
    let back = |target: &Path| target.starts_with(from) && !target.starts_with(to);
    let place = |path: &Path| path.strip_prefix(to).unwrap_or(path).to_owned();
    let link = |path: &Path| -> io::Result<Option<(PathBuf, PathBuf)>> {
        let target = leads_to(path.parent().unwrap_or(to), &fs::read_link(path)?);
        Ok(back(&target).then(|| (place(path), target)))
    };
    // PHP's composer finds the project by the real place of this file, so every class of the project comes out of there.
    let composer = "composer/autoload_real.php";
    if to.join(composer).is_file() {
        return Ok(Some((composer.into(), from.to_owned())));
    }
    for entry in fs::read_dir(to)? {
        let entry = entry?;
        take_one().ok_or_else(many)?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            if let Some(found) = link(&entry.path())? {
                return Ok(Some(found));
            }
        } else if kind.is_dir() {
            for inner in fs::read_dir(entry.path())? {
                let inner = inner?;
                take_one().ok_or_else(many)?;
                if inner.file_type()?.is_symlink() {
                    if let Some(found) = link(&inner.path())? {
                        return Ok(Some(found));
                    }
                }
            }
        }
    }
    for lib in ["lib", "lib64"] {
        let lib = to.join(lib);
        if !real_folder(&lib) {
            continue;
        }
        for python in fs::read_dir(&lib)? {
            let site = python?.path().join("site-packages");
            if !real_folder(&site) {
                continue;
            }
            for entry in fs::read_dir(&site)? {
                let entry = entry?;
                take_one().ok_or_else(many)?;
                let path = entry.path();
                if entry.file_type()?.is_symlink() {
                    if let Some(found) = link(&path)? {
                        return Ok(Some(found));
                    }
                } else if let Some(target) = python_leads(from, to, &site, &path)? {
                    return Ok(Some((place(&path), target)));
                }
            }
        }
    }
    Ok(None)
}

fn real_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|kind| kind.is_dir())
}

/// A small regular file. None when it is something else.
fn small(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match path.symlink_metadata() {
        Ok(kind) if kind.is_file() && kind.len() <= SMALL => fs::read(path).map(Some),
        Ok(kind) if kind.is_file() => Err(no(format!("{} is too large to read", path.display()))),
        Ok(_) => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Where an entry of `site-packages` leads in the checkout: a package that was installed out of a folder ("editable").
fn python_leads(from: &Path, to: &Path, site: &Path, path: &Path) -> io::Result<Option<PathBuf>> {
    let name = path.file_name().unwrap_or_default().as_bytes();
    let back =
        |target: PathBuf| (target.starts_with(from) && !target.starts_with(to)).then_some(target);
    if name.ends_with(b".pth") || name.ends_with(b".egg-link") {
        let text = small(path)?.unwrap_or_default();
        for line in text.split(|b| *b == b'\n').map(<[u8]>::trim_ascii) {
            if line.is_empty() || line.starts_with(b"#") {
                continue;
            }
            // Such a line is a program. It is not run, only searched.
            let found = if line.starts_with(b"import ") || line.starts_with(b"import\t") {
                names(line, from, to)
            } else {
                back(leads_to(site, Path::new(OsStr::from_bytes(line))))
            };
            if found.is_some() {
                return Ok(found);
            }
        }
    } else if name.ends_with(b".py") && contains(name, b"editable") {
        return Ok(small(path)?.and_then(|text| names(&text, from, to)));
    } else if name.ends_with(b".dist-info") {
        let Some(text) = small(&path.join("direct_url.json"))? else {
            return Ok(None);
        };
        let url = serde_json::from_slice::<serde_json::Value>(&text)
            .ok()
            .and_then(|value| value["url"].as_str().map(str::to_owned));
        if let Some(path) = url.as_deref().and_then(file_of) {
            return Ok(back(leads_to(site, &path)));
        }
    }
    Ok(None)
}

fn contains(text: &[u8], word: &[u8]) -> bool {
    text.windows(word.len()).any(|part| part == word)
}

/// Whether a text names the checkout, or something in it that is not in the folder itself. `/a/repo2` is not `/a/repo`.
fn names(text: &[u8], from: &Path, to: &Path) -> Option<PathBuf> {
    let (from_bytes, to_bytes) = (from.as_os_str().as_bytes(), to.as_os_str().as_bytes());
    let ends = |text: &[u8], at: usize| {
        !text
            .get(at)
            .is_some_and(|b| b.is_ascii_alphanumeric() || b"-_.".contains(b) || !b.is_ascii())
    };
    text.windows(from_bytes.len())
        .enumerate()
        .filter(|(_, part)| *part == from_bytes)
        .map(|(at, _)| &text[at..])
        .any(|rest| {
            ends(rest, from_bytes.len())
                && !(rest.starts_with(to_bytes) && ends(rest, to_bytes.len()))
        })
        .then(|| from.to_owned())
}

/// The path of a `file:` address, with its %XX taken back.
fn file_of(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest).as_bytes();
    let mut path = vec![];
    let mut n = 0;
    while n < rest.len() {
        let code = (rest[n] == b'%')
            .then(|| rest.get(n + 1..n + 3))
            .flatten()
            .and_then(|two| std::str::from_utf8(two).ok())
            .and_then(|two| u8::from_str_radix(two, 16).ok());
        path.push(code.unwrap_or(rest[n]));
        n += if code.is_some() { 3 } else { 1 };
    }
    let path = PathBuf::from(OsString::from(OsStr::from_bytes(&path)));
    path.is_absolute().then_some(path)
}

/// Where a link stands in the worktree.
enum Stand {
    /// Nothing under its name, or no way to it.
    Absent,
    /// The opened folder above it, and the last step.
    There(OwnedFd, OsString),
    /// Something else, or something else on the way.
    Other,
}

/// Goes down to the link without following one.
fn look(tree: &Path, link: &Link) -> io::Result<Stand> {
    let Some(steps) = steps(&link.name) else {
        return Ok(Stand::Other);
    };
    let Some((last, above)) = steps.split_last() else {
        return Ok(Stand::Other);
    };
    let mut dir = at::open(tree, FOLDER, Mode::empty())?;
    for part in above {
        dir = match step(&dir, part)? {
            Step::Folder(next) => next,
            Step::Absent => return Ok(Stand::Absent),
            Step::Link | Step::NoFolder => return Ok(Stand::Other),
        };
    }
    match kind(&dir, last)? {
        None => Ok(Stand::Absent),
        Some(FileType::Symlink)
            if at::readlinkat(&dir, *last, vec![])?.to_bytes()
                == link.to.as_os_str().as_bytes() =>
        {
            Ok(Stand::There(dir, last.to_os_string()))
        }
        Some(_) => Ok(Stand::Other),
    }
}

/// What stands in the worktree where KOVAN has made a link: the link, something else, or nothing (None).
pub(crate) fn seen(tree: &Path, link: &Link) -> io::Result<Option<bool>> {
    Ok(match look(tree, link)? {
        Stand::Absent => None,
        Stand::There(..) => Some(true),
        Stand::Other => Some(false),
    })
}

/// Whether a folder of the worktree holds nothing but these links, and folders for them. No step goes through a link.
pub(crate) fn alone(tree: &Path, folder: &Path, links: &[Link]) -> io::Result<bool> {
    let mut open = vec![folder.to_owned()];
    while let Some(at) = open.pop() {
        for entry in fs::read_dir(tree.join(&at))? {
            let entry = entry?;
            let path = at.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                open.push(path);
            } else if !links.iter().any(|link| link.name == path) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Makes the links. They are written down already, so one that is not made is no loss: the taking away passes it over.
pub(crate) fn put(tree: &Path, links: &[Link]) -> io::Result<()> {
    for link in links {
        let refuse = |why: &str| no(format!("no link at {}: {why}", link.name.display()));
        let steps = steps(&link.name).ok_or_else(|| refuse("it leads out of the worktree"))?;
        let (last, above) = steps.split_last().ok_or_else(|| refuse("it has no name"))?;
        if !real_folder(&link.to) {
            return Err(refuse("the folder is not there any more"));
        }
        let mut dir = at::open(tree, FOLDER, Mode::empty())?;
        for part in above {
            let next = match step(&dir, part)? {
                Step::Absent => {
                    at::mkdirat(&dir, *part, Mode::RWXU | Mode::RWXG | Mode::RWXO)?;
                    step(&dir, part)?
                }
                next => next,
            };
            dir = match next {
                Step::Folder(next) => next,
                _ => return Err(refuse("something else stands on the way")),
            };
        }
        match at::symlinkat(&link.to, &dir, *last) {
            Ok(()) => {}
            Err(Errno::EXIST) => return Err(refuse("the commit has something there")),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

/// Takes the links away and nothing behind them. All are looked at first: when one is something else by now, none goes.
pub(crate) fn take(tree: &Path, links: &[Link]) -> io::Result<()> {
    for last_look in [false, true] {
        for link in links {
            match look(tree, link)? {
                Stand::Absent => {}
                // Without REMOVEDIR this cannot take a folder that somebody puts there in this moment.
                Stand::There(dir, name) if last_look => {
                    at::unlinkat(&dir, name.as_os_str(), AtFlags::empty())?;
                }
                Stand::There(..) => {}
                Stand::Other => {
                    return Err(no(format!(
                        "{} is not the link that KOVAN has made; look at it and move it away yourself",
                        link.name.display()
                    )));
                }
            }
        }
    }
    Ok(())
}

/// The links as the mark of a worktree holds them.
pub(crate) fn to_mark(links: &[Link]) -> serde_json::Value {
    links
        .iter()
        .map(
            |l| serde_json::json!({"name": l.name.to_string_lossy(), "to": l.to.to_string_lossy()}),
        )
        .collect()
}

/// Reads them back. An agent can write a mark, so none of it is believed: None when one name leads out of the worktree.
pub(crate) fn from_mark(value: &serde_json::Value) -> Option<Vec<Link>> {
    let links = value.as_array().filter(|links| links.len() <= MOST)?;
    links
        .iter()
        .map(|link| {
            let (name, to) = (
                PathBuf::from(link["name"].as_str()?),
                PathBuf::from(link["to"].as_str()?),
            );
            (steps(&name).is_some() && to.is_absolute()).then_some(Link { name, to })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn stands(tree: &Path, link: &Link) -> bool {
        matches!(seen(tree, link), Ok(Some(true)))
    }

    /// A checkout, a worktree and KOVAN's folder, with real folders and links inside a root of their own.
    struct Ground {
        root: PathBuf,
        from: PathBuf,
        shelf: PathBuf,
        tree: PathBuf,
    }
    fn ground(name: &str) -> Ground {
        let root = std::env::temp_dir().join(format!(
            "kovan-links-{}-{name}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let shelf = root.join("share/kovan/worktrees/repo-1");
        let ground = Ground {
            from: root.join("repo"),
            tree: shelf.join("one"),
            shelf,
            root,
        };
        fs::create_dir_all(&ground.tree).unwrap();
        fs::create_dir_all(ground.from.join("packages/my-lib")).unwrap();
        ground.lay("repo/node_modules/left-pad/index.js", "precious");
        ground
    }
    impl Ground {
        fn lay(&self, path: &str, text: &str) {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        fn check(&self, name: &str) -> io::Result<Vec<Link>> {
            check(&self.from, &self.shelf, &[name.into()])
        }
        fn why(&self, name: &str) -> String {
            self.check(name).expect_err(name).to_string()
        }
        /// Every path in the checkout, with what stands in each file and where each link leads.
        fn all(&self, below: &Path) -> Vec<(PathBuf, String)> {
            let (mut open, mut found) = (vec![below.to_owned()], vec![]);
            while let Some(at) = open.pop() {
                for entry in fs::read_dir(at).unwrap() {
                    let path = entry.unwrap().path();
                    let kind = path.symlink_metadata().unwrap();
                    let text = if kind.is_symlink() {
                        fs::read_link(&path).unwrap().display().to_string()
                    } else if kind.is_dir() {
                        open.push(path.clone());
                        String::new()
                    } else {
                        fs::read_to_string(&path).unwrap()
                    };
                    found.push((path, text));
                }
            }
            found.sort();
            found
        }
    }
    impl Drop for Ground {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn the_link_goes_and_never_what_it_points_to() {
        let g = ground("target");
        g.lay("repo/app/web/node_modules/x/a.js", "also precious");
        let names = ["node_modules".into(), "./app/web/node_modules/".into()];
        let links = check(&g.from, &g.shelf, &names).unwrap();
        assert_eq!(links[1].name, Path::new("app/web/node_modules"));
        let before = g.all(&g.from);
        put(&g.tree, &links).unwrap();
        for link in &links {
            assert!(stands(&g.tree, link));
            assert_eq!(fs::canonicalize(g.tree.join(&link.name)).unwrap(), link.to);
        }
        assert_eq!(
            fs::read_to_string(g.tree.join("node_modules/left-pad/index.js")).unwrap(),
            "precious"
        );
        take(&g.tree, &links).unwrap();
        assert!(links.iter().all(|link| !stands(&g.tree, link)));
        assert!(g.tree.join("node_modules").symlink_metadata().is_err());
        assert_eq!(g.all(&g.from), before);
        // Once more, as after a removal that was cut off.
        take(&g.tree, &links).unwrap();
        // One of the two is gone already.
        put(&g.tree, &links[..1]).unwrap();
        take(&g.tree, &links).unwrap();
        assert_eq!(g.all(&g.from), before);
    }

    #[test]
    fn what_is_not_our_link_by_now_stops_everything() {
        type Swap = fn(&Ground, &Path);
        let swaps: [Swap; 5] = [
            |_, at| fs::create_dir(at).unwrap(),
            |_, at| fs::write(at, "mine").unwrap(),
            |g, at| symlink(g.from.join("packages"), at).unwrap(),
            |_, at| symlink("../repo/node_modules", at).unwrap(),
            |g, at| {
                // The folder above is a link now, and through it stands the very same link.
                let above = at.parent().unwrap();
                fs::rename(above, g.root.join("moved")).unwrap();
                symlink(
                    g.from.join("node_modules"),
                    g.root.join("moved/node_modules"),
                )
                .unwrap();
                symlink(g.root.join("moved"), above).unwrap();
            },
        ];
        for (n, swap) in swaps.into_iter().enumerate() {
            let g = ground("swap");
            g.lay("repo/app/node_modules/x", "x");
            let names = ["node_modules".into(), "app/node_modules".into()];
            let links = check(&g.from, &g.shelf, &names).unwrap();
            put(&g.tree, &links).unwrap();
            let second = g.tree.join("app/node_modules");
            fs::remove_file(&second).unwrap();
            swap(&g, &second);
            let before = (g.all(&g.root), g.all(&g.from));
            assert!(!stands(&g.tree, &links[1]), "{n}");
            let words = take(&g.tree, &links).unwrap_err().to_string();
            assert!(words.starts_with("app/node_modules is not"), "{n}: {words}");
            // The first one is as it was, too.
            assert_eq!((g.all(&g.root), g.all(&g.from)), before, "{n}");
        }
    }

    #[test]
    fn a_name_out_of_the_mark_never_leads_out_of_the_worktree() {
        let g = ground("mark");
        let to = g.from.join("node_modules");
        symlink(&to, g.shelf.join("node_modules")).unwrap();
        for name in [
            "../node_modules",
            "/node_modules",
            "a/../../node_modules",
            "",
            ".",
        ] {
            let link = Link {
                name: name.into(),
                to: to.clone(),
            };
            assert!(!stands(&g.tree, &link), "{name}");
            assert!(
                take(&g.tree, std::slice::from_ref(&link)).is_err(),
                "{name}"
            );
            assert!(put(&g.tree, std::slice::from_ref(&link)).is_err(), "{name}");
            assert_eq!(from_mark(&to_mark(&[link])), None, "{name}");
        }
        assert!(g.shelf.join("node_modules").symlink_metadata().is_ok());
        let good = vec![Link {
            name: "node_modules".into(),
            to,
        }];
        assert_eq!(from_mark(&to_mark(&good)), Some(good));
        for bad in [
            r#"{}"#,
            r#"[1]"#,
            r#"[{"name":"a"}]"#,
            r#"[{"name":"a","to":"b"}]"#,
        ] {
            assert_eq!(
                from_mark(&serde_json::from_str(bad).unwrap()),
                None,
                "{bad}"
            );
        }
    }

    #[test]
    fn refused_by_name_and_by_kind() {
        let g = ground("names");
        for folder in [
            ".git/x",
            ".GIT/x",
            ".env.d/x",
            ".ENV/x",
            "secrets/x",
            "a/.env/x",
            "a/Credentials/x",
        ] {
            fs::create_dir_all(g.from.join(folder)).unwrap();
            let folder = folder.trim_end_matches("/x");
            let words = g.why(folder);
            assert!(
                words.contains("git's own") || words.contains("looks like keys"),
                "{words}"
            );
        }
        g.lay("repo/file", "x");
        for inner in ["other", "clones/one", "venv/src/one"] {
            fs::create_dir_all(g.from.join(inner)).unwrap();
            // A worktree and a submodule have a file there and no folder.
            fs::write(g.from.join(inner).join(".git"), "gitdir: x").unwrap();
        }
        symlink("node_modules", g.from.join("linked")).unwrap();
        for (name, part) in [
            ("", "below the repository's root"),
            (".", "below the repository's root"),
            ("..", "below the repository's root"),
            ("../repo/node_modules", "below the repository's root"),
            ("a/../node_modules", "below the repository's root"),
            ("/etc", "below the repository's root"),
            ("absent", "no such folder"),
            ("file", "no folder"),
            ("file/x", "no folder"),
            ("linked", "a link stands"),
            ("linked/left-pad", "a link stands"),
            ("other", "a repository of its own"),
            ("clones", "(one/.git)"),
            ("venv", "(src/one/.git)"),
            ("node_\nmodules", "write this name down"),
        ] {
            let words = g.why(name);
            assert!(words.contains(part), "{name:?}: {words}");
        }
        // Where the file system takes both ways of writing for one, only the one that is there counts.
        let words = g.why("Node_Modules");
        assert!(
            words.contains("no such") || words.contains("another way"),
            "{words}"
        );
        let two = |a: &str, b: &str| check(&g.from, &g.shelf, &[a.into(), b.into()]);
        assert!(two("node_modules", "node_modules/left-pad").is_err());
        assert!(two("node_modules/left-pad", "node_modules").is_err());
        assert!(two("node_modules", "node_modules").is_err());
        assert!(two("node_modules", "packages").is_ok());
        let many = vec![PathBuf::from("packages"); MOST + 1];
        assert!(check(&g.from, &g.shelf, &many).is_err());
    }

    /// Tried with cargo and make: built in the worktree through such a folder, and the program of the checkout is the agent's.
    #[test]
    fn a_folder_of_build_results_is_no_target() {
        for (file, tool) in BUILT_BY {
            let g = ground("built");
            assert!(g.check("node_modules").is_ok());
            g.lay(&format!("repo/node_modules/{file}"), "{}");
            for name in ["node_modules", "node_modules/left-pad"] {
                let words = g.why(name);
                assert!(
                    words.contains(tool) && words.contains("the agent has built"),
                    "{words}"
                );
            }
        }
    }

    #[test]
    fn a_folder_that_holds_the_worktrees_is_no_target() {
        let g = ground("holds");
        // The repository is the whole root here, so that KOVAN's folder lies below it.
        for name in [
            "share",
            "share/kovan",
            "share/kovan/worktrees",
            "share/kovan/worktrees/repo-1",
        ] {
            let words = check(&g.root, &g.shelf, &[name.into()])
                .unwrap_err()
                .to_string();
            assert!(words.contains("KOVAN's own"), "{name}: {words}");
        }
        assert!(check(&g.root, &g.shelf, &["repo".into()]).is_ok());
    }

    #[test]
    fn a_folder_that_leads_back_into_the_checkout_is_refused() {
        type Lay = fn(&Ground);
        const SITE: &str = "repo/node_modules/lib/python3.12/site-packages";
        let inside: [(&str, Lay); 12] = [
            ("composer/autoload_real.php", |g| {
                g.lay("repo/node_modules/composer/autoload_real.php", "<?php")
            }),
            ("my-lib", |g| {
                symlink("../packages/my-lib", g.from.join("node_modules/my-lib")).unwrap()
            }),
            ("@me/my-lib", |g| {
                fs::create_dir(g.from.join("node_modules/@me")).unwrap();
                symlink(
                    "../../packages/my-lib",
                    g.from.join("node_modules/@me/my-lib"),
                )
                .unwrap();
            }),
            // It leads nowhere today, and back as soon as somebody makes the folder.
            ("later", |g| {
                symlink("../packages/later", g.from.join("node_modules/later")).unwrap()
            }),
            // Out of the checkout and back into it.
            ("around", |g| {
                symlink(g.from.join("packages"), g.root.join("outside")).unwrap();
                symlink(
                    g.root.join("outside/my-lib"),
                    g.from.join("node_modules/around"),
                )
                .unwrap();
            }),
            ("whole", |g| {
                symlink("..", g.from.join("node_modules/whole")).unwrap()
            }),
            ("a.pth", |g| {
                g.lay(
                    &format!("{SITE}/a.pth"),
                    &format!("# x\n\n{}\n", g.from.join("packages").display()),
                )
            }),
            ("rel.pth", |g| {
                g.lay(&format!("{SITE}/rel.pth"), "../../../../packages\n")
            }),
            ("run.pth", |g| {
                g.lay(
                    &format!("{SITE}/run.pth"),
                    &format!("import x; x.add('{}/src')\n", g.from.display()),
                )
            }),
            ("__editable___me_finder.py", |g| {
                g.lay(
                    &format!("{SITE}/__editable___me_finder.py"),
                    &format!("MAPPING = {{'me': '{}'}}\n", g.from.display()),
                )
            }),
            ("me-1.dist-info", |g| {
                let url = format!("file://{}", g.from.display()).replace("repo", "%72epo");
                g.lay(
                    &format!("{SITE}/me-1.dist-info/direct_url.json"),
                    &format!(r#"{{"url":"{url}","dir_info":{{"editable":true}}}}"#),
                )
            }),
            ("linked", |g| {
                fs::create_dir_all(g.root.join(SITE)).unwrap();
                symlink(g.from.join("packages"), g.root.join(SITE).join("linked")).unwrap()
            }),
        ];
        for (name, lay) in inside {
            let g = ground("back");
            assert!(g.check("node_modules").is_ok());
            lay(&g);
            let words = g.why("node_modules");
            assert!(
                words.contains(name) && words.contains("leads back"),
                "{name}: {words}"
            );
        }
        // What stays in the folder, or leaves the checkout for good, is no harm.
        let g = ground("fine");
        let site = g.root.join(SITE);
        fs::create_dir_all(g.from.join("node_modules/.bin")).unwrap();
        fs::create_dir_all(g.root.join("repo2")).unwrap();
        symlink("../left-pad/index.js", g.from.join("node_modules/.bin/pad")).unwrap();
        symlink("/usr", g.from.join("node_modules/usr")).unwrap();
        symlink("../../repo2", g.from.join("node_modules/beside")).unwrap();
        symlink("itself", g.from.join("node_modules/itself")).unwrap();
        g.lay(
            &format!("{SITE}/a.pth"),
            &format!("{}\n../here\n", site.display()),
        );
        g.lay(
            &format!("{SITE}/b.pth"),
            &format!(
                "import x; x.add('{}2', '{}/y')\n",
                g.from.display(),
                site.display()
            ),
        );
        g.lay(
            &format!("{SITE}/x-1.dist-info/direct_url.json"),
            r#"{"url":"https://example.org/x.whl"}"#,
        );
        g.lay(&format!("{SITE}/y-1.dist-info/direct_url.json"), "no json");
        g.check("node_modules").unwrap();
    }

    #[test]
    fn a_link_is_made_only_where_nothing_stands() {
        let g = ground("put");
        let link = g.check("node_modules").unwrap();
        g.lay("share/kovan/worktrees/repo-1/one/node_modules/tracked", "x");
        assert!(put(&g.tree, &link).is_err());
        assert_eq!(
            fs::read_to_string(g.tree.join("node_modules/tracked")).unwrap(),
            "x"
        );
        // A step on the way that is a link in the commit leads out of the worktree.
        g.lay("repo/app/node_modules/x", "x");
        let link = g.check("app/node_modules").unwrap();
        symlink(g.from.join("packages"), g.tree.join("app")).unwrap();
        let before = g.all(&g.from);
        assert!(put(&g.tree, &link).is_err());
        assert_eq!(g.all(&g.from), before);
        // The folder has gone since it was checked.
        let gone = Link {
            name: "later".into(),
            to: g.from.join("later"),
        };
        assert!(put(&g.tree, &[gone]).is_err());
        assert!(g.tree.join("later").symlink_metadata().is_err());
    }
}
