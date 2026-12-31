//! The settings, in a TOML file that a person can read.

use crate::names::Named;
use midmari_core::language::Language;
use midmari_core::routine::{Scene, Sound};
use midmari_core::treadmills::{HIGHEST, Treadmills};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::io::{ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    System,
    Dark,
    Light,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    /// The person saw the welcome screen.
    pub welcomed: bool,
    /// The keys that start and pause from any app, such as "control+option+KeyM".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    pub keep_awake: bool,
    /// Today stands beside the ring in a large landscape window.
    pub show_today: bool,
    /// Without a language, the app takes the one of the system.
    #[serde(with = "word", skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    pub theme: Appearance,
    /// One scene for all presets. Without one, each routine keeps its own.
    #[serde(with = "word", skip_serializing_if = "Option::is_none")]
    pub scene: Option<Scene>,
    pub less_motion: bool,
    /// Scenes stand still on battery.
    pub save_battery: bool,
    #[serde(with = "word")]
    pub sound: Option<Sound>,
    /// From 0 to 1.
    pub alert_volume: f32,
    pub mute_alerts: bool,
    pub scene_volume: f32,
    pub mute_scenes: bool,
    /// The sound of a scene is quiet while another app plays.
    pub makes_way: bool,
    pub notifications: bool,
    /// The words of the Slack status, before the time.
    pub slack_status: String,
    /// Pause the notifications of Slack during focus steps.
    pub slack_quiet: bool,
    /// The name of the connected workspace. Its token is in the secret store of the system.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slack: Option<String>,
    /// The working hours, in minutes after midnight, and the free minutes around each meeting.
    pub work_starts: u32,
    pub work_ends: u32,
    pub free_around: u32,
    /// Whether My day reads the calendar of the system. Without a value, the person did not decide yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calendar: Option<bool>,
    /// The IDs of its calendars that a person switched off.
    pub hidden_calendars: Vec<String>,
    /// The mark in the events that this copy of the app writes.
    pub calendar_mark: String,
    #[serde(with = "mills")]
    pub treadmills: Treadmills,
    /// How the open session walks, so it goes on in the same way after a restart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub walk: Option<Walk>,
    pub calendar_links: Vec<CalendarLink>,
    /// The calendar of the system that gets the planned routines. Without one, the app writes nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own_calendar: Option<CalendarLink>,
}

/// A calendar with its name. The address of a calendar link is in the secret
/// store of the system, because it can open a private calendar.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct CalendarLink {
    pub id: String,
    pub name: String,
}

/// The choice of a person for a walk.
#[derive(Clone, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Walk {
    /// The ID of the treadmill. Without one, it is the default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub treadmill: Option<String>,
    /// The session runs as a plain timer.
    pub alone: bool,
}

/// The treadmills in the file, one table for each.
mod mills {
    use super::*;

    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "kebab-case")]
    struct Mill {
        id: String,
        name: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        default: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        lowest: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        fastest: Option<f64>,
        #[serde(default = "highest")]
        highest_speed: f64,
    }

    fn highest() -> f64 {
        HIGHEST
    }

    pub fn serialize<S: Serializer>(
        all: &Treadmills,
        to: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        let mills = all.list().iter().map(|t| Mill {
            id: t.id.clone(),
            name: t.name.clone(),
            default: all.is_default(&t.id),
            lowest: t.range.map(|r| r.0),
            fastest: t.range.map(|r| r.1),
            highest_speed: t.highest,
        });
        to.collect_seq(mills)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        from: D,
    ) -> std::result::Result<Treadmills, D::Error> {
        let mut all = Treadmills::default();
        for mill in Vec::<Mill>::deserialize(from)? {
            all.add(&mill.id, &mill.name);
            all.set_highest(&mill.id, mill.highest_speed);
            if let (Some(lowest), Some(fastest)) = (mill.lowest, mill.fastest) {
                all.learn(&mill.id, lowest, fastest);
            }
            if mill.default {
                all.make_default(&mill.id);
            }
        }
        Ok(all)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            welcomed: false,
            shortcut: None,
            keep_awake: true,
            show_today: false,
            language: None,
            theme: Appearance::System,
            scene: None,
            less_motion: false,
            save_battery: true,
            sound: Some(Sound::Bell),
            alert_volume: 1.0,
            mute_alerts: false,
            scene_volume: 1.0,
            mute_scenes: false,
            makes_way: true,
            notifications: true,
            slack_status: "Focusing".into(),
            slack_quiet: true,
            slack: None,
            work_starts: 540,
            work_ends: 1080,
            free_around: 5,
            calendar: None,
            hidden_calendars: Vec::new(),
            treadmills: Treadmills::default(),
            calendar_links: Vec::new(),
            walk: None,
            own_calendar: None,
            calendar_mark: String::new(),
        }
    }
}

/// Writes a value as its word. A word that this version does not know counts as no choice.
mod word {
    use super::*;

    pub fn serialize<T: Named, S: Serializer>(
        value: &Option<T>,
        to: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        value.map(Named::word).serialize(to)
    }

    pub fn deserialize<'de, T: Named, D: Deserializer<'de>>(
        from: D,
    ) -> std::result::Result<Option<T>, D::Error> {
        Ok(Option::<String>::deserialize(from)?.and_then(|w| T::from_word(&w)))
    }
}

/// The file with the settings. A thread of its own writes it, so the screen never waits for the disk.
pub struct SettingsFile {
    saves: Option<Sender<Settings>>,
    writer: Option<JoinHandle<()>>,
}

impl SettingsFile {
    /// Reads the file. A missing file gives the default settings.
    /// A file with a mistake stays as a copy beside the new one, so nothing that a person wrote is lost.
    /// `failed` runs on the thread that writes.
    pub fn open(path: PathBuf, failed: impl Fn(String) + Send + 'static) -> (Self, Settings) {
        let settings = read(&path).unwrap_or_else(|e| {
            eprintln!("The settings cannot be read: {e}");
            let _ = std::fs::rename(&path, path.with_extension("broken.toml"));
            Settings::default()
        });
        let (saves, inbox) = channel::<Settings>();
        let writer = std::thread::spawn(move || {
            while let Ok(first) = inbox.recv() {
                // Only the newest counts, such as while a slider moves.
                let newest = inbox.try_iter().last().unwrap_or(first);
                if let Err(e) = write(&path, &newest) {
                    failed(e.to_string());
                }
            }
        });
        let file = Self {
            saves: Some(saves),
            writer: Some(writer),
        };
        (file, settings)
    }

    pub fn save(&self, settings: &Settings) {
        if let Some(saves) = &self.saves {
            let _ = saves.send(settings.clone());
        }
    }
}

impl Drop for SettingsFile {
    /// Waits until the last change is on the disk.
    fn drop(&mut self) {
        self.saves = None;
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

fn read(path: &Path) -> Result<Settings> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).map_err(|e| std::io::Error::other(e.to_string())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e),
    }
}

/// Writes a new file and then swaps it in, so a crash never leaves half a file.
fn write(path: &Path, settings: &Settings) -> Result<()> {
    let text = toml::to_string(settings).map_err(std::io::Error::other)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new");
    let mut file = std::fs::File::create(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(new, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use midmari_core::routine::OwnId;

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("midmari-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn settings_that_cannot_be_written_are_told() {
        let folder = folder("no-settings");
        // A file stands where the folder of the settings must be.
        std::fs::write(&folder, "").unwrap();
        let (tell, told) = channel();
        let (file, settings) = SettingsFile::open(folder.join("settings.toml"), move |e| {
            let _ = tell.send(e);
        });
        file.save(&settings);
        drop(file);
        assert!(told.recv().is_ok());
        let _ = std::fs::remove_file(folder);
    }

    #[test]
    fn settings_come_back_after_a_restart() {
        let path = folder("settings").join("settings.toml");
        let (file, mut settings) = SettingsFile::open(path.clone(), |_| {});
        assert_eq!(settings, Settings::default());
        settings.scene = Some(Scene::NightTrain);
        settings.alert_volume = 0.35;
        let mills = &mut settings.treadmills;
        mills.add("1", "Home");
        mills.add("2", "Office");
        mills.learn("2", 1.0, 8.0);
        mills.set_highest("2", 4.5);
        mills.make_default("2");
        settings.hidden_calendars = vec!["a".into()];
        settings.calendar_mark = "m".into();
        settings.own_calendar = Some(CalendarLink {
            id: "w".into(),
            name: "Work".into(),
        });
        settings.calendar_links = vec![CalendarLink {
            id: "2".into(),
            name: "Team".into(),
        }];
        settings.walk = Some(Walk {
            treadmill: Some("1".into()),
            alone: true,
        });
        file.save(&settings);
        drop(file);
        assert_eq!(SettingsFile::open(path.clone(), |_| {}).1, settings);
        settings.scene = Some(Scene::Own(OwnId(7)));
        settings.language = Some(Language::Arabic);
        let (file, _) = SettingsFile::open(path.clone(), |_| {});
        file.save(&settings);
        drop(file);
        assert_eq!(SettingsFile::open(path.clone(), |_| {}).1, settings);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn an_unknown_word_leaves_the_rest_of_the_file() {
        let file =
            "language = \"tlh\"\ntheme = \"light\"\nscene = \"the-moon\"\nsomething-new = 3\n";
        let settings: Settings = toml::from_str(file).unwrap();
        assert_eq!(
            (settings.theme, settings.scene, settings.language),
            (Appearance::Light, None, None)
        );
        assert!(settings.keep_awake && !settings.show_today);
        assert!(!settings.welcomed, "nobody saw the welcome screen");
        assert_eq!(Settings::default().theme, Appearance::System);
        let usual = Settings::default();
        assert_eq!((usual.alert_volume, usual.scene_volume), (1.0, 1.0));
    }

    #[test]
    fn a_short_file_gets_the_usual_values_for_the_rest() {
        let file =
            "slack = \"Team\"\n[[treadmills]]\nid = \"1\"\nname = \"FS-1\"\nhighest-speed = 3.0\n";
        let settings: Settings = toml::from_str(file).unwrap();
        assert_eq!(settings.slack.as_deref(), Some("Team"));
        let mill = settings.treadmills.the_default().expect("the only one");
        assert_eq!((mill.name.as_str(), mill.highest), ("FS-1", 3.0));
        assert_eq!((settings.work_starts, settings.work_ends), (540, 1080));
        assert!(settings.calendar.is_none() && settings.calendar_links.is_empty());
    }

    #[test]
    fn a_broken_file_is_kept_beside_the_new_one() {
        let path = folder("broken").join("settings.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "theme = ").unwrap();
        assert_eq!(
            SettingsFile::open(path.clone(), |_| {}).1,
            Settings::default()
        );
        let copy = path.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(copy).unwrap(), "theme = ");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
