mod account;
mod board;
mod companion;
mod detect;
mod doctor;
mod extras;
mod i18n;
mod modules;
mod mux;
mod observe;
mod of_a_session;
mod rail;
mod raw;
mod review;
mod sample;
mod sidebar;
mod tools;
mod watch;
mod worktree;
mod zoom;
fn main() {
    companion::settle();
    of_a_session::leave_behind();
    if let Err(error) = mux::run() {
        eprintln!("kovan: {error}{}", mux::afterthought(&error));
        std::process::exit(1);
    }
}

use companion::path as core_path;
