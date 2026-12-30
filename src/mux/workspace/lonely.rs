//! A sidebar whose shells have all ended is of no use to anybody once nobody looks at it. It ends by itself then, and its session
//! with it, as in a plain tmux. Until then it stays: a person may stand in front of it and go on from there.
use super::{Duration, Instance, AUTO_EVERY, ENDS};
use std::{fs, io};

/// So many looks in a row have to find it alone, each AUTO_EVERY behind the one before.
const LOOKS: u32 = 3;

/// Alone in its window, seen by no client, in a session that KOVAN has made. In one of the person's own nothing ends by itself.
fn alone() -> String {
    format!(
        "#{{&&:#{{&&:#{{==:#{{window_panes}},1}},#{{==:#{{window_active_clients}},0}}}},#{{!=:#{{{ENDS}}},}}}}"
    )
}

pub(crate) struct Lonely {
    instance: Instance,
    pane: String,
    looks: u32,
}

impl Lonely {
    /// `pane` is the sidebar itself, as SESSION:WINDOW.PANE.
    pub(crate) fn new(instance: Instance, pane: &str) -> Self {
        Self {
            instance,
            pane: pane.to_owned(),
            looks: 0,
        }
    }

    /// For a sidebar that saves nothing. One that does asks behind each of its saves, so that the save of what a person has closed is
    /// always gone before the last one that could take it back.
    pub(in crate::mux) fn run(mut self, target: crate::mux::SidebarTarget) {
        let _ = std::thread::Builder::new()
            .name("sidebar-lonely".into())
            .spawn(move || loop {
                let pane = target.id();
                if self.pane != pane {
                    self.looks = 0;
                    self.instance.follow(&pane);
                    self.pane = pane;
                }
                self.look();
                std::thread::sleep(AUTO_EVERY);
            });
    }

    /// One look. In every doubt the sidebar stays.
    pub(super) fn look(&mut self) {
        let server = &self.instance.server;
        let asked = format!("{}#{{server_sessions}}", alone());
        let said = server
            .query(&["-N", "display-message", "-p", "-t", &self.pane, &asked])
            .unwrap_or_default();
        let Some(sessions) = said.strip_prefix('1') else {
            self.looks = 0;
            return;
        };
        self.looks += 1;
        if self.looks < LOOKS {
            return;
        }
        // With the last session the server goes. While it keeps a layout of an agent or of a program that was lost, the next one
        // who asks would take that for a crash, for example a window that is open. So the last one stays then.
        let last = sessions == "1";
        if last && self.instance.keeps_any().unwrap_or(true) {
            return;
        }
        let raw = self.pane.rsplit('.').next().unwrap_or_default();
        // The server looks once more in the same step. Two that go at the same time go one behind the other, and the second one sees
        // that it is the last: it waits for its next look.
        let still = if last {
            alone()
        } else {
            format!("#{{&&:{},#{{!=:#{{server_sessions}},1}}}}", alone())
        };
        let go = format!("kill-pane -t {raw}");
        let _ = server.query(&["-N", "if-shell", "-F", "-t", &self.pane, &still, &go]);
    }
}

impl Instance {
    /// Whether a layout that this very server has saved is still kept.
    fn keeps_any(&self) -> io::Result<bool> {
        let probe = super::path(&self.server, "probe")?;
        let dir = probe
            .parent()
            .ok_or_else(|| io::Error::other("no state directory"))?;
        let begin = format!("workspace-v1-{}", self.own);
        for entry in fs::read_dir(dir)? {
            let name = entry?.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(&begin) && name.ends_with(".json") {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// The time in which a sidebar that stands alone has gone, for whoever waits for it.
const _: () = assert!(AUTO_EVERY.as_secs() * LOOKS as u64 <= Duration::from_secs(90).as_secs());
