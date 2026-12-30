//! The folder of a server with a name can be a link. One that leads nowhere is no folder, and one that leads to a folder names the same server.
//! In a file of its own: it makes two links in its own folder, and not every computer lets a test do that.
#![cfg(unix)]

mod common;
mod named;

use named::{text, tmux, with, Place};
use std::os::unix::fs::symlink;

#[test]
fn a_link_leads_to_the_same_server_or_nowhere() {
    let Some(place) = Place::new("links") else {
        return;
    };
    let (name, root) = (&place.name, &place.root);
    let names = ["-L", name.as_str(), "inbox", "--all", "--json"];
    // The one that must not be asked: it stands where tmux goes when the folder has gone.
    let _usual = place.start(None, "usual");

    let nowhere = root.0.join("nowhere");
    symlink(root.0.join("gone"), &nowhere).unwrap();
    for way in [&[][..], &[("KOVAN_ASK_BY_PROGRAM", "1")]] {
        for words in [&["list"][..], &["start", "--detach", "new"], &["snapshot"]] {
            let words = [&["-L", name.as_str()], words].concat();
            let said = place.kovan(Some(nowhere.as_os_str()), &words, way);
            let why = text(&said.stderr);
            assert!(
                !said.status.success() && said.stdout.is_empty(),
                "{words:?}: {said:?}"
            );
            assert!(
                why.contains("TMUX_TMPDIR names no folder: "),
                "{words:?}: {why}"
            );
        }
    }

    let link = root.0.join("link");
    symlink(&root.0, &link).unwrap();
    let _own = place.start(Some(root.0.as_os_str()), "own");
    let mut core = tmux();
    with(&mut core, Some(link.as_os_str()));
    let core = core.args(["-N", "-L", name, "list-sessions", "-F", "#S"]);
    assert_eq!(text(&core.output().unwrap().stdout), "own\n");
    let found = text(&place.kovan(Some(link.as_os_str()), &names, &[]).stdout);
    assert!(found.contains("own") && !found.contains("usual"), "{found}");
}
