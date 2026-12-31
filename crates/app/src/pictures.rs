//! Reads the pictures of a person on a thread of its own, because a photo takes a moment.

use crate::controller::{Handle, News};
use midmari_adapters::files;
use midmari_core::routine::Scene;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

type Pixels = SharedPixelBuffer<Rgba8Pixel>;

/// The largest picture that the app keeps in memory, and a small one for the lists.
const BIG: (u32, u32) = (2560, 1440);
const SMALL: (u32, u32) = (480, 480);

/// Where a picked picture goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Target {
    pub scene: Scene,
    /// It is only for the light theme.
    pub light: bool,
}

pub(crate) enum PictureNews {
    /// One of the files, or nothing when it cannot be read.
    Read(String, Option<Sizes>),
    /// The app has a copy of a picked picture. `title` is the name of the file as the person has it.
    Added {
        target: Target,
        title: String,
        file: String,
        sizes: Sizes,
    },
    Refused,
}

pub(crate) struct Sizes {
    big: Pixels,
    small: Pixels,
}

enum Job {
    Read(String),
    Add(Target, PathBuf),
}

/// The pictures in memory: a small one of each, and the big ones of the scene that shows.
#[derive(Default)]
pub(crate) struct Pictures {
    folder: Option<PathBuf>,
    jobs: Option<Sender<Job>>,
    asked: HashSet<String>,
    broken: HashSet<String>,
    small: HashMap<String, Image>,
    big: HashMap<String, Image>,
    shown: Vec<String>,
}

pub(crate) enum Found {
    Here(Image),
    /// It comes later, as news.
    Later,
    Broken,
}

impl Pictures {
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    pub fn new(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            ..Self::default()
        }
    }

    fn send(&mut self, job: Job, tell: impl FnOnce() -> Handle) -> bool {
        let Some(folder) = self.folder.clone() else {
            return false;
        };
        let jobs = self.jobs.get_or_insert_with(|| {
            let (jobs, inbox) = channel();
            let app = tell();
            std::thread::spawn(move || work(&folder, &inbox, &app));
            jobs
        });
        jobs.send(job).is_ok()
    }

    fn find(&mut self, file: &str, big: bool, tell: impl FnOnce() -> Handle) -> Found {
        let sizes = if big { &self.big } else { &self.small };
        if let Some(image) = sizes.get(file) {
            return Found::Here(image.clone());
        }
        if self.broken.contains(file) {
            return Found::Broken;
        }
        if self.asked.insert(file.into()) && !self.send(Job::Read(file.into()), tell) {
            return Found::Broken;
        }
        Found::Later
    }

    pub fn small(&mut self, file: &str, tell: impl FnOnce() -> Handle) -> Found {
        self.find(file, false, tell)
    }

    pub fn big(&mut self, file: &str, tell: impl FnOnce() -> Handle) -> Found {
        self.find(file, true, tell)
    }

    /// Names the pictures of the scene that shows. The other big ones leave the memory.
    pub fn show_only(&mut self, files: Vec<String>) {
        self.big.retain(|file, _| files.contains(file));
        self.shown = files;
    }

    pub fn add(&mut self, target: Target, path: PathBuf, tell: impl FnOnce() -> Handle) -> bool {
        self.send(Job::Add(target, path), tell)
    }

    pub fn take(&mut self, file: &str, sizes: Option<Sizes>) {
        self.asked.remove(file);
        let Some(Sizes { big, small }) = sizes else {
            self.broken.insert(file.into());
            return;
        };
        self.small.insert(file.into(), Image::from_rgba8(small));
        if self.shown.iter().any(|f| f == file) {
            self.big.insert(file.into(), Image::from_rgba8(big));
        }
    }

    /// Deletes the copies that no scene uses.
    pub fn clean(&self, used: Vec<String>) {
        if let Some(folder) = self.folder.clone() {
            std::thread::spawn(move || {
                if let Err(e) = files::clean(&folder, &used) {
                    eprintln!("An old picture stays: {e}");
                }
            });
        }
    }
}

fn work(folder: &Path, inbox: &Receiver<Job>, app: &Handle) {
    while let Ok(job) = inbox.recv() {
        let news = match job {
            Job::Read(file) => {
                let sizes = read(&folder.join(&file));
                PictureNews::Read(file, sizes)
            }
            Job::Add(target, path) => add(target, &path, folder).unwrap_or(PictureNews::Refused),
        };
        app.tell(News::Picture(news));
    }
}

/// Reads the picture before the copy, so a file that is no picture leaves nothing behind.
fn add(target: Target, path: &Path, folder: &Path) -> Option<PictureNews> {
    let sizes = read(path)?;
    let file = files::keep(path, folder)
        .map_err(|e| eprintln!("The picture is not copied: {e}"))
        .ok()?;
    let title = path.file_stem().unwrap_or_default().to_string_lossy();
    Some(PictureNews::Added {
        target,
        title: title.into(),
        file,
        sizes,
    })
}

fn read(path: &Path) -> Option<Sizes> {
    let ending = path.extension()?.to_str()?.to_lowercase();
    if !files::PICTURES.contains(&ending.as_str()) {
        return None;
    }
    let whole = Image::load_from_path(path).ok()?.to_rgba8()?;
    let big = shrink(whole, BIG);
    let small = shrink(big.clone(), SMALL);
    Some(Sizes { big, small })
}

/// Makes a picture as small as the limits, and keeps its shape. Each new pixel is the mean of those it covers.
fn shrink(from: Pixels, limits: (u32, u32)) -> Pixels {
    let (w, h) = (from.width(), from.height());
    let scale = (f64::from(limits.0) / f64::from(w)).min(f64::from(limits.1) / f64::from(h));
    if scale >= 1.0 {
        return from;
    }
    let new = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
    let (nw, nh) = (new(w), new(h));
    let mut to = Pixels::new(nw, nh);
    let source = from.as_slice();
    // The first old pixel of a new one. A new pixel has at least one.
    let edge = |k: u32, old: u32, new: u32| (u64::from(k) * u64::from(old) / u64::from(new)) as u32;
    for (k, pixel) in to.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (k as u32 % nw, k as u32 / nw);
        let mut sum = [0u32; 4];
        let mut count = 0;
        for row in edge(y, h, nh)..edge(y + 1, h, nh) {
            let start = (row * w) as usize;
            let line = edge(x, w, nw) as usize..edge(x + 1, w, nw) as usize;
            for p in &source[start..][line] {
                for (sum, part) in sum.iter_mut().zip([p.r, p.g, p.b, p.a]) {
                    *sum += u32::from(part);
                }
                count += 1;
            }
        }
        let [r, g, b, a] = sum.map(|sum| (sum / count) as u8);
        *pixel = Rgba8Pixel { r, g, b, a };
    }
    to
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: Target = Target {
        scene: Scene::RainyRoom,
        light: false,
    };

    #[test]
    fn a_large_picture_shrinks_and_keeps_its_shape_and_colors() {
        let mut whole = Pixels::new(1000, 500);
        for (k, p) in whole.make_mut_slice().iter_mut().enumerate() {
            let left = k % 1000 < 500;
            *p = Rgba8Pixel::new(if left { 200 } else { 40 }, 10, 90, 255);
        }
        let small = shrink(whole.clone(), (100, 100));
        assert_eq!((small.width(), small.height()), (100, 50));
        assert_eq!(small.as_slice()[0], Rgba8Pixel::new(200, 10, 90, 255));
        assert_eq!(small.as_slice()[99], Rgba8Pixel::new(40, 10, 90, 255));
        assert_eq!(shrink(whole, (2000, 2000)).width(), 1000);
    }

    #[test]
    fn a_file_that_is_no_picture_leaves_nothing() {
        let folder = std::env::temp_dir().join(midmari_adapters::storage::new_id());
        std::fs::create_dir_all(&folder).unwrap();
        let letter = folder.join("letter.png");
        std::fs::write(&letter, "Dear reader").unwrap();
        let copies = folder.join("pictures");
        assert!(add(TARGET, &letter, &copies).is_none());
        assert!(!copies.exists());
        let photo = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/scenes/small/rain-dark.jpg");
        let Some(PictureNews::Added { title, file, .. }) = add(TARGET, &photo, &copies) else {
            panic!("the picture is refused");
        };
        assert_eq!(title, "rain-dark");
        assert!(copies.join(file).exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
