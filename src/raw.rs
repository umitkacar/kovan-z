//! A page takes the keys as they come, and ends with its terminal.

use std::io::{self, IsTerminal};
use std::sync::Once;
use std::thread;
use std::time::Duration;

/// The raw mode for a page. Every page takes it here, for the reader of the keys alone does not notice the end of the terminal.
#[allow(clippy::disallowed_methods)]
pub(crate) fn on() -> io::Result<()> {
    static WATCH: Once = Once::new();
    // No page begins without a terminal at its standard input. A pipe there would end long before the page.
    if io::stdin().is_terminal() {
        WATCH.call_once(end_with_the_terminal);
    }
    crossterm::terminal::enable_raw_mode()
}

/// Ends this program when its terminal goes. The system does that by SIGHUP, but whoever began the program may have told it to
/// hear none (nohup, some services). Then the reader of the keys takes the end for a pause: it reads again and again, never
/// comes back, and takes a whole processor.
fn end_with_the_terminal() {
    thread::spawn(|| loop {
        let mut look = libc::pollfd {
            fd: libc::STDIN_FILENO,
            // The end alone is asked for, so a key wakes nobody here. Linux tells it unasked; macOS does not, and there a read
            // of the terminal that has gone gives nothing and no error, for ever.
            events: libc::POLLHUP,
            revents: 0,
        };
        // Asked anew twice a second: macOS does not wake a poll that waits already when tmux takes the terminal away.
        // SAFETY: one record of this function, for the time of the call.
        let told = unsafe { libc::poll(&mut look, 1, 500) };
        if told > 0 && look.revents & (libc::POLLHUP | libc::POLLERR) != 0 {
            std::process::exit(1);
        }
        // A signal, or something that nobody has asked for.
        if told != 0 {
            thread::sleep(Duration::from_millis(200));
        }
    });
}
