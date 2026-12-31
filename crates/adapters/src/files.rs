//! The files that a person adds. The app keeps a copy of each, so the first one can move or go.

use crate::storage::new_id;
use std::io::{ErrorKind, Result};
use std::path::Path;

pub use crate::platform::pick;

/// The endings of the pictures that the app reads.
pub const PICTURES: &[&str] = &["jpg", "jpeg", "png"];

/// The endings of the sounds that the app reads.
pub const SOUNDS: &[&str] = &["mp3", "wav", "flac", "ogg", "m4a"];

/// The ending of a file that the app exports.
pub const EXPORTS: &[&str] = &["json"];

/// A name for a file, from the name that a person gave to something. Letters of every language stay.
pub fn file_name(title: &str) -> String {
    let words = title.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|w| !w.is_empty()).collect();
    words.join("-").to_lowercase().chars().take(40).collect()
}

/// Copies a file into a folder under a new name, and returns that name.
pub fn keep(file: &Path, folder: &Path) -> Result<String> {
    let ending = file.extension().and_then(|e| e.to_str());
    let ending = ending.ok_or(ErrorKind::InvalidInput)?.to_lowercase();
    let name = format!("{}.{ending}", new_id());
    std::fs::create_dir_all(folder)?;
    std::fs::copy(file, folder.join(&name))?;
    Ok(name)
}

/// Deletes the copies that nothing uses. A file that the app did not name stays.
pub fn clean(folder: &Path, used: &[String]) -> Result<()> {
    let files = match std::fs::read_dir(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        files => files?,
    };
    for file in files {
        let path = file?.path();
        let ours = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| uuid::Uuid::parse_str(stem).is_ok());
        let name = path.file_name().and_then(|name| name.to_str());
        if ours && name.is_some_and(|name| !used.iter().any(|u| u == name)) {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_of_a_file_has_no_sign_of_a_path() {
        assert_eq!(file_name("My ../Rowing: 5/2 "), "my-rowing-5-2");
        assert_eq!(file_name("تمرين الصباح"), "تمرين-الصباح");
        assert_eq!(file_name("//"), "");
        assert_eq!(file_name(&"é".repeat(300)).chars().count(), 40);
    }

    #[test]
    fn only_a_copy_that_nothing_uses_goes() {
        let folder = std::env::temp_dir().join(new_id());
        clean(&folder, &[]).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        let photo = folder.join("Our garden.JPG");
        std::fs::write(&photo, "a").unwrap();
        let copies = folder.join("pictures");
        let (first, second) = (
            keep(&photo, &copies).unwrap(),
            keep(&photo, &copies).unwrap(),
        );
        assert!(first.ends_with(".jpg") && first != second);
        std::fs::write(copies.join("notes.txt"), "b").unwrap();
        clean(&copies, std::slice::from_ref(&first)).unwrap();
        assert!(copies.join(first).exists() && copies.join("notes.txt").exists());
        assert!(!copies.join(second).exists() && photo.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
