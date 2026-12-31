//! What the app and the treadmill said to each other, in a file on this computer. It answers why a belt
//! did not start, or why it stopped. It holds no routines and no names.

use crate::platform::zone;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// A longer file begins again, and the old one stays beside it.
const LONGEST: u64 = 1_000_000;

static FILE: Mutex<Option<File>> = Mutex::new(None);

/// Keeps the notes in this file from now on.
pub fn keep(path: &Path) {
    let file = open(path);
    if let Err(e) = &file {
        eprintln!("The log of the treadmill does not open: {e}");
    }
    *FILE.lock().unwrap_or_else(PoisonError::into_inner) = file.ok();
}

fn open(path: &Path) -> std::io::Result<File> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    if std::fs::metadata(path).is_ok_and(|about| about.len() > LONGEST) {
        std::fs::rename(path, path.with_extension("old.log"))?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}

/// Adds a line with the time.
pub fn note(text: &str) {
    if let Some(file) = &mut *FILE.lock().unwrap_or_else(PoisonError::into_inner) {
        let now = jiff::Timestamp::now().to_zoned_datetime(zone());
        // A full disk must not stop a belt from stopping.
        let _ = writeln!(file, "{} {text}", now.strftime("%F %T%.3f"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_log_begins_again_and_the_old_one_stays() {
        let folder = std::env::temp_dir().join(format!("midmari-log-{}", std::process::id()));
        let path = folder.join("treadmill.log");
        writeln!(open(&path).unwrap(), "one").unwrap();
        writeln!(open(&path).unwrap(), "two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\n");
        std::fs::write(&path, vec![b'x'; LONGEST as usize + 1]).unwrap();
        writeln!(open(&path).unwrap(), "three").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "three\n");
        assert!(path.with_extension("old.log").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
