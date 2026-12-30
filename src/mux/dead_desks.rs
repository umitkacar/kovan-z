//! Each desk has a small server of its own, and tmux leaves the socket of a server behind when it ends. So does a terminal that is
//! closed: nobody of the desk is left then to take it away. The next desk does it.
use super::wire;
use rustix::process::{test_kill_process, Pid};
use std::{
    fs,
    io::ErrorKind,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::Path,
    time::Duration,
};

/// What `desk` and `desk --machines` call their servers: this, the number of their process and a time.
const NAMES: [&str; 2] = ["kovan-desk-", "kovan-machines-"];
/// So many are looked at by one desk. The rest is for the next one.
const MOST: usize = 500;
/// A younger one can be on its way.
const YOUNG: Duration = Duration::from_secs(60);
/// Between the two questions. A server whose queue is full in that moment also refuses, on macOS.
const AGAIN: Duration = Duration::from_secs(1);

/// Beside the desk, which waits for nothing here. A folder that is named and is not there means nothing to do, and not /tmp.
pub(super) fn sweep() {
    let Ok(folder) = wire::folder(std::env::var_os("TMUX_TMPDIR")) else {
        return;
    };
    if let Some(place) =
        wire::named("any", &folder).and_then(|path| Some(path.parent()?.to_owned()))
    {
        std::thread::spawn(move || sweep_at(&place, YOUNG, AGAIN));
    }
}

/// Takes away what is a socket of this person, has such a name, is not young, belongs to no process that is there, and refuses a
/// connection twice. In any doubt it stays, and no failure is told: a desk opens all the same.
fn sweep_at(place: &Path, young: Duration, again: Duration) {
    let Ok(entries) = fs::read_dir(place) else {
        return;
    };
    let ours = entries
        .flatten()
        .filter_map(|entry| Some((owner(entry.file_name().to_str()?)?, entry.path())));
    let dead: Vec<_> = ours
        .take(MOST)
        .filter_map(|(pid, path)| Some((is_dead(pid, &path, young)?, pid, path)))
        .collect();
    if dead.is_empty() {
        return;
    }
    std::thread::sleep(again);
    for (file, pid, path) in dead {
        // Still the same file: another one under that name would be somebody's new server.
        if is_dead(pid, &path, young) == Some(file) {
            let _ = fs::remove_file(&path);
        }
    }
}

/// The number of the file, when nobody can stand behind it.
fn is_dead(pid: Pid, path: &Path, young: Duration) -> Option<u64> {
    let state = fs::symlink_metadata(path).ok()?;
    let old = state.modified().ok()?.elapsed().ok()? >= young;
    let dead = old
        && state.file_type().is_socket()
        && state.uid() == rustix::process::getuid().as_raw()
        && test_kill_process(pid) == Err(rustix::io::Errno::SRCH)
        && wire::connect(path, Duration::from_millis(100))
            .is_err_and(|e| e.kind() == ErrorKind::ConnectionRefused);
    dead.then(|| state.ino())
}

/// The process of the desk in such a name, and None for any other.
fn owner(name: &str) -> Option<Pid> {
    let rest = NAMES.iter().find_map(|head| name.strip_prefix(head))?;
    let (pid, time) = rest.split_once('-')?;
    let number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    (number(pid) && number(time))
        .then(|| pid.parse().ok())
        .flatten()
        .and_then(Pid::from_raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    fn only_a_dead_socket_of_a_desk_that_has_gone_is_taken_away() {
        let place = std::env::temp_dir().join(format!("kovan-dead-{}", std::process::id()));
        let _ = fs::remove_dir_all(&place);
        fs::create_dir_all(&place).unwrap();
        // A number that no process has any more: that of a child that has ended and been collected.
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let gone = child.id();
        child.wait().unwrap();
        let here = std::process::id();
        let dead = |name: String| drop(UnixListener::bind(place.join(name)).unwrap());
        let there = || {
            let mut names: Vec<_> = fs::read_dir(&place)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        dead(format!("kovan-desk-{gone}-1"));
        dead(format!("kovan-machines-{gone}-2"));
        sweep_at(&place, YOUNG, Duration::ZERO);
        assert_eq!(there().len(), 2, "a young one stays");
        // These stay: a desk that is there, a server that answers, a file, and other names.
        dead(format!("kovan-desk-{here}-3"));
        let _answers = UnixListener::bind(place.join(format!("kovan-desk-{gone}-4"))).unwrap();
        fs::write(place.join(format!("kovan-desk-{gone}-5")), "").unwrap();
        for name in ["kovan", "default", "kovan-desk-", "kovan-desk-x-1"] {
            dead(name.to_owned());
        }
        dead(format!("kovan-desk-{gone}"));
        dead(format!("kovan-desk-{gone}-1-mine"));
        let mut stay = there();
        stay.retain(|n| {
            *n != format!("kovan-desk-{gone}-1") && *n != format!("kovan-machines-{gone}-2")
        });
        assert_eq!(stay.len(), 9);
        // One that begins to answer between the two questions stays as well.
        let late = place.join(format!("kovan-desk-{gone}-1"));
        let wakes = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            fs::remove_file(&late).unwrap();
            UnixListener::bind(&late).unwrap()
        });
        sweep_at(&place, Duration::ZERO, Duration::from_secs(1));
        let _late = wakes.join().unwrap();
        stay.push(format!("kovan-desk-{gone}-1"));
        stay.sort();
        assert_eq!(there(), stay);
        fs::remove_dir_all(&place).unwrap();
    }
}
