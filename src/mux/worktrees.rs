//! `kovan worktrees`: the worktrees of a repository, and taking away one that KOVAN has made. Both work while worktrees
//! are forbidden, else whoever forbids them could not clean up.
use super::{inbox::clean, Mux};
use crate::{
    i18n::{fill, Lang, Msg},
    worktree::{
        self,
        away::{self, Dropped, Own},
        Findings, Tree,
    },
};
use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

const USAGE: &str =
    "worktrees [--all] [--json] | worktrees remove NAME [--drop PATH]... [--drop-commits] [--yes]";
/// Nothing was taken away, since nobody said yes.
const NOTHING: u8 = 4;
/// So many names of a list are printed, and the rest is counted.
const SHOWN: usize = 20;

fn text(path: &Path) -> String {
    clean(&path.to_string_lossy())
}

fn place() -> io::Result<Option<PathBuf>> {
    let home = crate::account::home()
        .ok_or_else(|| io::Error::other("this computer names no home for the account"))?;
    away::place(&home)
}

struct Seen {
    main: PathBuf,
    tree: Tree,
}
impl Seen {
    fn name(&self) -> String {
        let name = self.tree.path.file_name().unwrap_or_default();
        clean(&name.to_string_lossy())
    }
    fn branch(&self) -> Option<String> {
        let whole = self.tree.branch.as_deref()?;
        let short = whole.strip_prefix(b"refs/heads/").unwrap_or(whole);
        Some(clean(&String::from_utf8_lossy(short)))
    }
}

/// The worktrees of the repository at `at`, without its main one.
fn of(at: &Path) -> io::Result<Vec<Seen>> {
    let mut trees = worktree::list(at)?.into_iter();
    let Some(main) = trees.next().map(|tree| tree.path) else {
        return Ok(vec![]);
    };
    let main = |tree| Seen {
        main: main.clone(),
        tree,
    };
    Ok(trees.map(main).collect())
}

/// What the list says about one. The JSON has the code and the page the words.
fn state(seen: &Seen, own: Option<&Own>) -> (&'static str, Msg) {
    match own {
        Some(Own::Unfinished) => ("not_finished", Msg::TreeNotFinished),
        _ if seen.tree.prunable => ("gone", Msg::TreeGone),
        Some(Own::Ready(_)) if seen.tree.locked.is_some() => ("locked", Msg::TreeIsLocked),
        Some(Own::Ready(_)) => ("ready", Msg::TreeReady),
        None => ("not_kovan", Msg::TreeNotOurs),
    }
}

fn print_list(all: bool, json: bool, lang: Lang) -> io::Result<()> {
    let place = place()?;
    let (mut list, mut lost) = (vec![], vec![]);
    if all {
        let folders = match &place {
            Some(place) => away::everywhere(place)?,
            None => vec![],
        };
        for folder in folders {
            // One whose repository has moved or gone answers nothing. It is named and left alone.
            match of(&folder)
                .ok()
                .and_then(|seen| seen.into_iter().find(|s| s.tree.path == folder))
            {
                Some(seen) => list.push(seen),
                None => lost.push(folder),
            }
        }
    } else {
        list = of(&env::current_dir()?)?;
    }
    let own = |seen: &Seen| {
        let place = place.as_deref()?;
        away::own(place, &seen.tree).ok().flatten()
    };
    if json {
        let rows: Vec<_> = list
            .iter()
            .map(|seen| {
                let own = own(seen);
                serde_json::json!({
                    "name": seen.name(),
                    "path": seen.tree.path.to_string_lossy(),
                    "repository": seen.main.to_string_lossy(),
                    "branch": seen.branch(),
                    "state": state(seen, own.as_ref()).0,
                    "by_kovan": own.is_some(),
                })
            })
            .collect();
        let lost: Vec<_> = lost.iter().map(|path| path.to_string_lossy()).collect();
        let page =
            serde_json::json!({ "version": 1, "worktrees": rows, "without_repository": lost });
        println!("{page}");
        return Ok(());
    }
    if list.is_empty() && lost.is_empty() {
        println!("{}", Msg::TreeNone.text(lang));
    }
    for seen in &list {
        let own = own(seen);
        let branch = seen.branch().unwrap_or_else(|| "-".into());
        let words = state(seen, own.as_ref()).1.text(lang);
        println!("{}  {branch}  {words}", seen.name());
        println!("    {}", text(&seen.tree.path));
    }
    for path in &lost {
        println!("{}", fill(Msg::TreeLost.text(lang), &[&text(path)]));
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq)]
struct Asked {
    name: String,
    drop: Vec<PathBuf>,
    commits: bool,
    yes: bool,
}

fn parse(name: &str, flags: &[&str]) -> Option<Asked> {
    let mut asked = Asked {
        name: name.into(),
        ..Asked::default()
    };
    let mut rest = flags;
    while !rest.is_empty() {
        rest = match rest {
            ["--drop", path, more @ ..] if !path.is_empty() && !path.starts_with("--") => {
                let path = Path::new(path);
                let path = path.strip_prefix(".").unwrap_or(path);
                if path.as_os_str().is_empty() {
                    return None;
                }
                asked.drop.push(path.to_owned());
                more
            }
            ["--drop-commits", more @ ..] if !asked.commits => {
                asked.commits = true;
                more
            }
            ["--yes", more @ ..] if !asked.yes => {
                asked.yes = true;
                more
            }
            _ => return None,
        };
    }
    (!name.is_empty() && !name.starts_with('-')).then_some(asked)
}

/// Everything that decides about one removal. Two looks that say the same are equal.
#[derive(Debug, PartialEq)]
struct Look {
    own: Own,
    found: Findings,
    dropped: Dropped,
    head: Option<String>,
    branch: Option<Vec<u8>>,
}

/// The names of a list, one on each line, and how many more there are.
fn names<T>(list: &[T], lang: Lang, words: impl Fn(&T) -> String) -> String {
    let mut lines = String::new();
    for item in list.iter().take(SHOWN) {
        lines += &format!("\n    {}", words(item));
    }
    if list.len() > SHOWN {
        let more = (list.len() - SHOWN).to_string();
        lines += &format!("\n    {}", fill(Msg::TreeMore.text(lang), &[&more]));
    }
    lines
}

impl Look {
    fn at(place: &Path, seen: &Seen, asked: &Asked) -> io::Result<Option<Self>> {
        let Some(own) = away::own(place, &seen.tree)? else {
            return Ok(None);
        };
        // Cut off before its first file: git would call every file deleted.
        let bare = own == Own::Unfinished && !away::has_index(&seen.tree)?;
        let found = if bare && away::empty(&seen.tree)? {
            Findings::default()
        } else {
            worktree::look(&seen.tree)?
        };
        let (left, idle) = away::unnamed(&found.ignored, &asked.drop);
        let dropped = if left.is_empty() && idle.is_empty() {
            away::dropped(&seen.tree.path, &found.ignored)?
        } else {
            Dropped::default()
        };
        Ok(Some(Self::capture(&seen.tree, own, found, dropped)))
    }

    fn capture(tree: &Tree, own: Own, found: Findings, dropped: Dropped) -> Self {
        Self {
            own,
            found,
            dropped,
            head: tree.head.clone(),
            branch: tree.branch.clone(),
        }
    }

    /// Why it stays. Every reason at once, each with its names.
    fn reasons(&self, seen: &Seen, asked: &Asked, lang: Lang) -> io::Result<Vec<String>> {
        let mut reasons = vec![];
        let mut say = |msg: Msg, values: &[&str], rest: String| {
            reasons.push(fill(msg.text(lang), values) + &rest);
        };
        let found = &self.found;
        let by_path = |path: &PathBuf| text(path);
        let by_ref = |path: &&Path| text(path);
        let place = text(&seen.tree.path);
        if let (Own::Ready(_), Some(reason)) = (&self.own, &seen.tree.locked) {
            let reason = clean(&String::from_utf8_lossy(reason));
            say(Msg::TreeLocked, &[&reason, &place], String::new());
        }
        if !found.swapped.is_empty() {
            say(Msg::TreeSwapped, &[], names(&found.swapped, lang, by_path));
        }
        let inside = away::inside(&seen.tree.path)?;
        if !inside.is_empty() {
            let list = names(&inside, lang, |(pid, name)| {
                format!("{pid} {}", clean(name))
            });
            say(Msg::TreeInside, &[], list);
        }
        if !found.changed.is_empty() {
            say(Msg::TreeChanged, &[], names(&found.changed, lang, by_path));
        }
        if !found.filtered.is_empty() {
            let list = names(&found.filtered, lang, |(path, filter)| {
                format!("{} ({})", text(path), clean(filter))
            });
            say(Msg::TreeFiltered, &[&place], list);
        }
        if !found.untracked.is_empty() {
            say(
                Msg::TreeUntracked,
                &[],
                names(&found.untracked, lang, by_path),
            );
        }
        if !found.hidden.is_empty() {
            say(Msg::TreeHidden, &[], names(&found.hidden, lang, by_path));
        }
        if !found.repositories.is_empty() {
            say(
                Msg::TreeInnerRepository,
                &[],
                names(&found.repositories, lang, by_path),
            );
        }
        if let Some(what) = found.under_way {
            say(Msg::TreeUnderWay, &[what], String::new());
        }
        let (left, idle) = away::unnamed(&found.ignored, &asked.drop);
        if !left.is_empty() {
            say(Msg::TreeIgnored, &[], names(&left, lang, by_ref));
        }
        if !idle.is_empty() {
            say(Msg::TreeIdle, &[], names(&idle, lang, by_ref));
        }
        if !found.only_here.is_empty() && !asked.commits {
            let list = names(&found.only_here, lang, String::clone);
            say(Msg::TreeOnlyHere, &[], list);
        }
        Ok(reasons)
    }
}

fn find(asked: &Asked, place: Option<&Path>, lang: Lang) -> io::Result<(Seen, Look)> {
    let name = clean(&asked.name);
    let mut theirs = false;
    for seen in of(&env::current_dir()?)? {
        let own_name = seen.tree.path.file_name().unwrap_or_default();
        if own_name.as_bytes() != asked.name.as_bytes() {
            continue;
        }
        if let Some(place) = place {
            if let Some(look) = Look::at(place, &seen, asked)? {
                return Ok((seen, look));
            }
        }
        theirs = true;
    }
    let words = if theirs {
        Msg::TreeTheirs
    } else {
        Msg::TreeUnknown
    };
    Err(io::Error::other(fill(words.text(lang), &[&name])))
}

/// One letter, typed after the question. What was typed or pasted before it is thrown away.
fn answer(lang: Lang) -> io::Result<bool> {
    print!("{}", Msg::TreeAsk.text(lang));
    io::stdout().flush()?;
    let stdin = io::stdin();
    rustix::termios::tcflush(&stdin, rustix::termios::QueueSelector::IFlush)?;
    let mut line = String::new();
    stdin.read_line(&mut line)?;
    let yes: &[&str] = match lang {
        Lang::En => &["y", "Y"],
        Lang::Tr => &["e", "E", "y", "Y"],
    };
    Ok(yes.contains(&line.trim_end_matches(['\n', '\r'])))
}

fn remove(asked: &Asked, lang: Lang) -> io::Result<u8> {
    let place = place()?;
    let place = place.as_deref();
    let refuse = |reasons: &[String]| {
        eprintln!(
            "{}",
            fill(Msg::TreeStays.text(lang), &[&clean(&asked.name)])
        );
        for reason in reasons {
            eprintln!("- {reason}");
        }
        Ok(1)
    };
    let (seen, look) = find(asked, place, lang)?;
    let reasons = look.reasons(&seen, asked, lang)?;
    if !reasons.is_empty() {
        return refuse(&reasons);
    }
    let branch = seen.branch();
    let path = text(&seen.tree.path);
    println!("{}", fill(Msg::TreeCard.text(lang), &[&path]));
    if let Some(branch) = &branch {
        println!("{}", fill(Msg::TreeBranchStays.text(lang), &[branch]));
    }
    let (found, dropped) = (&look.found, &look.dropped);
    if !found.only_branch.is_empty() {
        let list = names(&found.only_branch, lang, String::clone);
        println!("{}{list}", Msg::TreeOnlyBranch.text(lang));
    }
    if !found.only_here.is_empty() {
        let list = names(&found.only_here, lang, String::clone);
        println!("{}{list}", Msg::TreeCommitsGo.text(lang));
    }
    if !found.links.is_empty() {
        let list = names(&found.links, lang, |link| {
            format!("{} -> {}", text(&link.name), text(&link.to))
        });
        println!("{}{list}", Msg::TreeLinksGo.text(lang));
    }
    if !found.ignored.is_empty() {
        let list = names(&found.ignored, lang, |path| text(path));
        let count = dropped.files.to_string();
        println!("{}{list}", fill(Msg::TreeFilesGo.text(lang), &[&count]));
    }
    if !dropped.keys.is_empty() {
        // All of them: this is the one list that nobody may cut.
        let keys: Vec<_> = dropped.keys.iter().map(|path| text(path)).collect();
        println!(
            "{}\n    {}",
            Msg::TreeKeysGo.text(lang),
            keys.join("\n    ")
        );
    }
    if !dropped.repositories.is_empty() {
        let list: Vec<_> = dropped.repositories.iter().map(|path| text(path)).collect();
        println!(
            "{}\n    {}",
            Msg::TreeRepositoriesGo.text(lang),
            list.join("\n    ")
        );
    }
    if dropped.more {
        println!("{}", Msg::TreeNotCounted.text(lang));
    }
    let person = !dropped.keys.is_empty() || !dropped.repositories.is_empty() || dropped.more;
    if !asked.yes || person {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            eprintln!("{}", Msg::TreeNobody.text(lang));
            return Ok(NOTHING);
        }
        if !answer(lang)? {
            println!("{}", Msg::LaunchCancelled.text(lang));
            return Ok(NOTHING);
        }
    }
    // Nobody starts an agent in it from here to the end, and what the person has said yes to is still the same.
    let _trees = Mux::worktrees_lock(lang)?;
    let _lock = Mux::launch_lock()?;
    let (seen, again) = find(asked, place, lang)?;
    if again != look {
        return refuse(&[Msg::TreeMoved.text(lang).into()]);
    }
    let reasons = again.reasons(&seen, asked, lang)?;
    if !reasons.is_empty() {
        return refuse(&reasons);
    }
    let allows = |found: &Findings| {
        !found.refuses()
            && away::unnamed(&found.ignored, &asked.drop).0.is_empty()
            && (found.only_here.is_empty() || asked.commits)
    };
    let unfinished = again.own == Own::Unfinished;
    if let Err(error) = away::remove(
        &seen.main,
        &seen.tree,
        unfinished,
        &again.found.links,
        allows,
    ) {
        // git lets go of a worktree first or last, as it comes. Whether it still knows this one decides what helps.
        let known = worktree::list(&seen.main)
            .is_ok_and(|trees| trees.iter().any(|tree| tree.path == seen.tree.path));
        let help = if known {
            Msg::TreeByHand
        } else {
            Msg::TreeLeftOver
        };
        let help = fill(help.text(lang), &[&path]);
        return Err(io::Error::other(format!("{error}\n{help}")));
    }
    // KOVAN's folder for this repository goes when it is empty, and only then.
    if let Some(folder) = seen.tree.path.parent() {
        let _ = fs::remove_dir(folder);
    }
    println!("{}", fill(Msg::TreeAway.text(lang), &[&seen.name()]));
    Ok(0)
}

pub(super) fn run(args: &[&str]) -> io::Result<u8> {
    let lang = Lang::from_env();
    let wrong = || io::Error::new(io::ErrorKind::InvalidInput, USAGE);
    match args {
        ["remove", name, flags @ ..] => remove(&parse(name, flags).ok_or_else(wrong)?, lang),
        [] => print_list(false, false, lang).map(|()| 0),
        ["--all"] => print_list(true, false, lang).map(|()| 0),
        ["--json"] => print_list(false, true, lang).map(|()| 0),
        ["--all", "--json"] | ["--json", "--all"] => print_list(true, true, lang).map(|()| 0),
        _ => Err(wrong()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_rename_changes_the_removal_preview_at_the_same_commit() {
        let capture = |name: &str| {
            let tree = Tree {
                branch: Some(format!("refs/heads/{name}").into_bytes()),
                head: Some("a".repeat(40)),
                ..Tree::default()
            };
            Look::capture(
                &tree,
                Own::Unfinished,
                Findings::default(),
                Dropped::default(),
            )
        };
        assert_ne!(capture("one"), capture("two"));
    }

    #[test]
    fn the_words_of_a_removal() {
        let asked = parse("one", &["--drop", "./build.log"]).unwrap();
        let ignored = [PathBuf::from("build.log")];
        let (left, idle) = away::unnamed(&ignored, &asked.drop);
        assert!(left.is_empty() && idle.is_empty());
        assert!(parse("one", &["--drop", "."]).is_none());
        let all = parse(
            "one",
            &[
                "--drop",
                "target",
                "--yes",
                "--drop",
                ".env",
                "--drop-commits",
            ],
        );
        assert_eq!(
            all,
            Some(Asked {
                name: "one".into(),
                drop: vec!["target".into(), ".env".into()],
                commits: true,
                yes: true,
            })
        );
        assert_eq!(parse("one", &[]).unwrap().name, "one");
        for (name, flags) in [
            ("one", &["--force"][..]),
            ("one", &["--drop"]),
            ("one", &["--drop", "--yes"]),
            ("one", &["--yes", "--yes"]),
            ("one", &["two"]),
            ("--yes", &[]),
            ("", &[]),
        ] {
            assert_eq!(parse(name, flags), None, "{name} {flags:?}");
        }
    }

    #[test]
    fn a_long_list_says_how_many_more() {
        let list: Vec<_> = (0..23).collect();
        let lines = names(&list, Lang::En, |n| n.to_string());
        assert_eq!(lines.lines().count(), 1 + SHOWN + 1);
        assert!(lines.ends_with("3 more"), "{lines}");
        assert_eq!(names(&list[..1], Lang::Tr, |n| n.to_string()), "\n    0");
    }
}
