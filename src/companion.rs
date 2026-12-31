//! The tmux that belongs to this program. An installation is two files, `bin/kovan` and one tmux in `lib/kovan`, and the two go
//! together. The tmux has the plain name, or it has the number of its program: `lib/kovan/tmux-0.9.0`, and beside it
//! `lib/kovan/tmux-0.9.0.sha256` with its sum. So the tmux of a new version can lie there beside the old one and changes nothing,
//! until the program itself is changed.
//!
//! A program takes the tmux with its own number. It takes the plain one only where nothing with its number is there, not even the
//! sum: a tmux that ought to be there and is missing is an error with its name, and never a reason to take another one in silence.
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

const PLAIN: &str = "tmux";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Use the executable built from this checkout. Deliberately never look up
/// a different client on PATH: old distro versions have a different protocol.
pub(crate) fn path() -> &'static Path {
    static CORE: OnceLock<PathBuf> = OnceLock::new();
    CORE.get_or_init(|| {
        let path = std::env::current_exe().expect("cannot resolve KOVAN executable");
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
        if stands(&own) || stands(&sum_of(&own)) {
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
