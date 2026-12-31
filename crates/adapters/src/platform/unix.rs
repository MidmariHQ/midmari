//! What macOS and Linux share.

use std::process::Command;
use std::sync::LazyLock;
use std::thread::spawn;
use std::time::Instant;

/// The seconds on a clock that never jumps. It stands still while the computer sleeps.
pub fn steady() -> f64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_secs_f64()
}

/// Puts a new window where all of it shows. These systems do it by themselves.
pub fn place_window() {}

/// The title bar follows the system.
pub fn color_title(_: bool) {}

/// Runs a program of the system that opens something, and does not wait for it. A thread takes its answer, so the system can
/// forget the program when it ends.
pub fn open_with(program: &str, what: &str) {
    match Command::new(program).arg(what).spawn() {
        Ok(mut child) => drop(spawn(move || child.wait())),
        Err(e) => eprintln!("A page does not open: {e}"),
    }
}

/// Calls back once, on a thread of its own, when something asks the process to end: a logout on Linux,
/// or a terminal.
pub fn follow_end(tell: impl FnOnce() + Send + 'static) {
    spawn(move || match end_of_process() {
        Ok(()) => tell(),
        Err(e) => eprintln!("The system does not tell when the app must end: {e}"),
    });
}

fn end_of_process() -> std::io::Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()?;
    runtime.block_on(async {
        let mut asked = signal(SignalKind::terminate())?;
        let mut left = signal(SignalKind::hangup())?;
        let mut stopped = signal(SignalKind::interrupt())?;
        tokio::select! {
            _ = asked.recv() => {}
            _ = left.recv() => {}
            _ = stopped.recv() => {}
        }
        Ok(())
    })
}
