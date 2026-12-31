//! The tmux that belongs to this program. An installation is two files, `bin/kovan` and one tmux in `lib/kovan`, and the two go
//! together. The tmux has the plain name, or it has the number of its program: `lib/kovan/tmux-0.9.0`, and beside it
//! `lib/kovan/tmux-0.9.0.sha256` with its sum. So the tmux of a new version can lie there beside the old one and changes nothing,
//! until the program itself is changed.
//!
//! A program takes the tmux with its own number. It takes the plain one only where nothing speaks for one with its number: not the
//! file, not its sum, and not `lib/kovan/versions`, in which each line begins with the number of a program that has one. A tmux
//! that ought to be there and is missing is an error with its name, and never a reason to take another one in silence.
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

const PLAIN: &str = "tmux";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where this program lay when it was started. An update may put it aside while it runs, and on Linux the system would name the
/// place of today.
fn started() -> Option<&'static Path> {
    static STARTED: OnceLock<Option<PathBuf>> = OnceLock::new();
    STARTED
        .get_or_init(|| std::env::current_exe().ok())
        .as_deref()
}

/// Both paths are looked up before anything else is done, so an update behind that changes neither.
pub(crate) fn settle() {
    if started().is_some() {
        path();
    }
}

/// The path of this installation's program, for whatever is started or written down for later: the hook of a session, a line for
/// an agent, a grant beside it. While something stands where this one was started, that is the place, although an update may have
/// put another version there. A folder that was moved as a whole is asked of the system.
pub(crate) fn program() -> io::Result<PathBuf> {
    match started() {
        Some(path) if path.is_file() => Ok(path.to_owned()),
        _ => std::env::current_exe(),
    }
}

/// Was this program started out of a `bin`, and now it is not in one any more?
pub(crate) fn out_of_its_place() -> bool {
    let in_bin = |path: &Path| path.parent().is_some_and(|dir| dir.ends_with("bin"));
    started().is_some_and(in_bin) && !program().is_ok_and(|path| in_bin(&path))
}

/// Use the executable built from this checkout. Deliberately never look up
/// a different client on PATH: old distro versions have a different protocol.
pub(crate) fn path() -> &'static Path {
    static CORE: OnceLock<PathBuf> = OnceLock::new();
    CORE.get_or_init(|| {
        let path = started().expect("cannot resolve KOVAN executable");
        of(path.parent().expect("KOVAN path has no directory"), VERSION)
    })
}

/// The name of the tmux when it is one with a number.
pub(crate) fn numbered() -> Option<&'static str> {
    path()
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| *name != PLAIN)
}

/// Is the tmux with a number the one whose sum was written down for it?
pub(crate) fn as_recorded() -> io::Result<bool> {
    recorded(path())
}

/// What a command says that finds no tmux.
pub(crate) fn missing() -> io::Error {
    match numbered() {
        Some(name) => io::Error::other(format!(
            "{name} is missing beside this KOVAN, and no other tmux is taken in its place; look at kovan doctor"
        )),
        None => io::Error::other("missing KOVAN tmux core; run make core"),
    }
}

/// The tmux of a program with this version that lies in `dir`.
fn of(dir: &Path, version: &str) -> PathBuf {
    if dir.file_name().is_some_and(|name| name == "bin") {
        let lib = dir.parent().unwrap_or(dir).join("lib/kovan");
        let own = lib.join(format!("{PLAIN}-{version}"));
        if stands(&own) || stands(&sum_of(&own)) || written_down(&lib, version) {
            return own;
        }
        return lib.join(PLAIN);
    }
    let direct = dir.join("core/tmux");
    if direct.is_file() {
        return direct;
    }
    dir.parent().unwrap_or(dir).join("core/tmux")
}

/// Only a clear "there is none" is a no.
fn stands(path: &Path) -> bool {
    !matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

/// Does the list of versions say that this one has a tmux of its own? A list that cannot be read is no no.
fn written_down(lib: &Path, version: &str) -> bool {
    match fs::read_to_string(lib.join("versions")) {
        Ok(list) => list
            .lines()
            .any(|line| line.split_whitespace().next() == Some(version)),
        Err(e) => e.kind() != io::ErrorKind::NotFound,
    }
}

fn sum_of(tmux: &Path) -> PathBuf {
    let mut name = tmux.as_os_str().to_owned();
    name.push(".sha256");
    name.into()
}

fn recorded(tmux: &Path) -> io::Result<bool> {
    let sum = fs::read_to_string(sum_of(tmux))?;
    Ok(sum.trim_end() == format!("{:x}", Sha256::digest(fs::read(tmux)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `bin` of an installation of its own, with these files in `lib/kovan`.
    fn installation(name: &str, files: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("kovan pair {name} {}", std::process::id()));
        let lib = root.join("lib/kovan");
        fs::create_dir_all(&lib).unwrap();
        fs::create_dir_all(root.join("bin")).unwrap();
        for file in files {
            fs::write(lib.join(file), file).unwrap();
        }
        root.join("bin")
    }

    #[test]
    fn a_program_takes_the_tmux_with_its_own_number_and_no_other() {
        let cases: [(&str, &[&str], &str); 7] = [
            ("nothing", &[], "tmux"),
            ("plain", &["tmux"], "tmux"),
            ("both", &["tmux", "tmux-2.0", "tmux-2.0.sha256"], "tmux-2.0"),
            // The new one of an update is laid down already, and this is still the old program.
            ("next", &["tmux", "tmux-3.0", "tmux-3.0.sha256"], "tmux"),
            // The number begins like another one.
            (
                "longer",
                &["tmux", "tmux-2.0.1", "tmux-2.0.1.sha256"],
                "tmux",
            ),
            // Its own is gone and the sum is not: the plain one is not taken.
            ("gone", &["tmux", "tmux-2.0.sha256"], "tmux-2.0"),
            ("no sum", &["tmux", "tmux-2.0"], "tmux-2.0"),
        ];
        for (name, files, wanted) in cases {
            let bin = installation(name, files);
            let found = of(&bin, "2.0");
            assert_eq!(
                found,
                bin.parent().unwrap().join("lib/kovan").join(wanted),
                "{name}"
            );
        }
    }

    #[test]
    fn the_list_of_versions_speaks_for_a_tmux_that_is_gone_with_its_sum() {
        let bin = installation("list", &["tmux"]);
        let lib = bin.parent().unwrap().join("lib/kovan");
        for (list, wanted) in [
            ("", "tmux"),
            ("1.0 a b\n3.0 c d\n", "tmux"),
            ("2.0.1 a b\n", "tmux"),
            ("1.0 a 2.0\n", "tmux"),
            ("1.0 a b\n2.0 c d\n", "tmux-2.0"),
            ("2.0", "tmux-2.0"),
        ] {
            fs::write(lib.join("versions"), list).unwrap();
            assert_eq!(of(&bin, "2.0"), lib.join(wanted), "{list:?}");
        }
        // Something stands there that is no text: nobody can say what it names.
        fs::write(lib.join("versions"), [0xff, 0xfe]).unwrap();
        assert_eq!(of(&bin, "2.0"), lib.join("tmux-2.0"));
    }

    #[test]
    fn the_program_is_named_by_the_place_where_it_was_started() {
        assert_eq!(program().unwrap(), started().unwrap());
    }

    #[test]
    fn the_sum_beside_a_numbered_tmux_is_looked_at() {
        let bin = installation("sum", &["tmux-2.0"]);
        let tmux = of(&bin, "2.0");
        assert!(recorded(&tmux).is_err(), "no sum is no yes");
        let right = format!("{:x}\n", Sha256::digest(b"tmux-2.0"));
        fs::write(sum_of(&tmux), &right).unwrap();
        assert!(recorded(&tmux).unwrap());
        fs::write(&tmux, "another one").unwrap();
        assert!(!recorded(&tmux).unwrap());
        fs::write(sum_of(&tmux), "").unwrap();
        assert!(!recorded(&tmux).unwrap());
    }

    #[test]
    fn a_program_outside_of_bin_finds_no_installed_tmux() {
        let bin = installation("stored", &["tmux", "tmux-2.0", "tmux-2.0.sha256"]);
        let stored = bin.parent().unwrap().join("lib/kovan");
        assert!(!of(&stored, "2.0").exists());
    }
}
