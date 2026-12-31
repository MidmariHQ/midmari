//! A small file that is there while the app moves a belt. A crash leaves it behind, and then the next start of the app knows
//! that the belt can still move.

use std::fs::File;
use std::io::{ErrorKind, Result, Write};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Marker(PathBuf);

impl Marker {
    pub fn new(file: PathBuf) -> Self {
        Self(file)
    }

    /// The ID of the treadmill whose belt can still move.
    pub fn read(&self) -> Option<String> {
        let id = std::fs::read_to_string(&self.0).ok()?;
        (!id.is_empty()).then_some(id)
    }

    /// Call it before the start goes out. It waits for the disk, because a phone can also run out of power.
    pub fn set(&self, id: &str) {
        let write = || -> Result<()> {
            if let Some(folder) = self.0.parent() {
                std::fs::create_dir_all(folder)?;
            }
            let mut file = File::create(&self.0)?;
            file.write_all(id.as_bytes())?;
            file.sync_all()
        };
        if let Err(e) = write() {
            eprintln!("The marker of a moving belt is not saved: {e}");
        }
    }

    /// The belt is still.
    pub fn clear(&self) {
        if let Err(e) = std::fs::remove_file(&self.0)
            && e.kind() != ErrorKind::NotFound
        {
            eprintln!("The marker of a moving belt stays: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_stays_until_the_belt_is_still() {
        let folder = std::env::temp_dir().join(format!("midmari-marker-{}", std::process::id()));
        let marker = Marker::new(folder.join("moving-belt"));
        assert_eq!(marker.read(), None);
        marker.set("one");
        marker.set("two");
        assert_eq!(marker.clone().read().as_deref(), Some("two"));
        marker.clear();
        marker.clear();
        assert_eq!(marker.read(), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
