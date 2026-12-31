//! The sounds of a person: the list in the settings, the choices for alerts and scenes, and what plays now.

use crate::TimerWindow;
use crate::controller::{App, Handle, News, Shared, command};
use crate::view_model as view;
use crate::words::{self, tr};
use midmari_adapters::audio::{self, Audio, Cue, Under};
use midmari_adapters::files;
use midmari_adapters::storage::new_own_id;
use midmari_core::routine::{OwnId, Scene, Sound};
use midmari_core::scene::{Look, Noise};
use midmari_core::session::State;
use midmari_core::sound::{OwnSound, Sounds};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::path::PathBuf;
use std::rc::Rc;

/// What came of a file that a person picked. The scene uses the sound at once.
pub(crate) struct SoundNews {
    scene: Option<Scene>,
    /// The name of the file as the person has it, and the name of the copy.
    added: Result<(String, String), NoSound>,
}

/// Why a file is not a sound of the app.
enum NoSound {
    NotPlayed,
    NotCopied,
}

fn name(sound: Sound, sounds: &Sounds) -> SharedString {
    match sound {
        Sound::Bell => tr!("Bell"),
        Sound::Whistle => tr!("Whistle"),
        Sound::SoftChime => tr!("Soft chime"),
        Sound::Own(id) => {
            let own = sounds.own().iter().find(|s| s.id == id);
            own.map_or_else(|| tr!("Bell"), |s| words::name(&s.name))
        }
    }
}

impl App {
    /// The number of a sound among the choices. A deleted one is the bell.
    pub fn sound_number(&self, sound: Sound) -> i32 {
        view::position(&self.sounds.choices(), &self.sounds.heard(sound))
    }

    /// The choice behind a number. The same number as before changes nothing, also for a deleted sound.
    pub fn choice_of_sound(&self, before: Sound, number: i32) -> Sound {
        let same = number == self.sound_number(before);
        let choice = usize::try_from(number).ok();
        let choice = choice.and_then(|n| self.sounds.choices().get(n).copied());
        choice.filter(|_| !same).unwrap_or(before)
    }

    /// The choices for a scene: silence, the noises of the app, and then the sounds of a person.
    pub fn noise_choices(&self) -> Vec<Noise> {
        let own = self.sounds.own().iter().map(|s| Noise::File(s.id));
        let noises = crate::scenes::noises().map(Noise::Of);
        std::iter::once(Noise::Silent)
            .chain(noises)
            .chain(own)
            .collect()
    }

    pub fn noise_names(&self) -> ModelRc<SharedString> {
        let own = self.sounds.own().iter().map(|s| words::name(&s.name));
        let noises = crate::scenes::noises().map(|scene| words::name(&Look::original(scene).name));
        let names = std::iter::once(tr!("None")).chain(noises).chain(own);
        ModelRc::new(VecModel::from_iter(names))
    }

    /// Gives every list the names of the sounds.
    pub fn show_sound_names(&self) {
        let choices = self.sounds.choices();
        let names = choices.iter().map(|sound| name(*sound, &self.sounds));
        if let Some(w) = self.window.upgrade() {
            let g = w.global::<crate::Sounds>();
            g.set_names(ModelRc::new(VecModel::from_iter(names)));
            let own = self.sounds.own().iter().map(|s| s.name.as_str().into());
            g.set_own(ModelRc::new(VecModel::from_iter(own)));
        }
    }

    fn file_of(&self, id: OwnId) -> Option<PathBuf> {
        let folder = self.sound_folder.as_ref()?;
        self.sounds.file(id).map(|file| folder.join(file))
    }

    /// Plays the sound under the scene of now while the session runs.
    pub fn sound_scene(&self) {
        if let Some(audio) = &self.audio {
            let runs = self.session.state == State::Running && !self.settings.mute_scenes;
            let scene = runs.then(|| self.scene_now());
            let look = self.book.listens.or(scene).map(|s| self.scenes.look(s));
            let volume = look.as_ref().map_or(0.0, |look| look.volume);
            let under = match look.map_or(Noise::Silent, |look| look.noise) {
                Noise::Silent => None,
                Noise::Of(scene) => Some(Under::Scene(scene)),
                Noise::File(id) => self.file_of(id).map(Under::File),
            };
            // A person who listens to a scene asked for its sound.
            let makes_way = self.settings.makes_way && self.book.listens.is_none();
            audio.under(under, self.settings.scene_volume * volume, makes_way);
        }
    }

    /// Whether the sound of the scene reaches the speakers now, so an alert reaches them too.
    pub fn is_heard(&self) -> bool {
        self.audio.as_ref().is_some_and(Audio::plays)
    }

    pub fn play(&self, cue: Cue) {
        let routine = &self.session.routine;
        let sound = routine.sound_with(self.settings.sound);
        // Off the screen of a phone, the notification has the sound. Without one, a belt must not start in silence.
        let told = self.away.is_silent() && self.may_notify();
        if !self.settings.mute_alerts && !told {
            self.alert(cue, sound);
        }
    }

    fn alert(&self, cue: Cue, sound: Sound) {
        if let Some(audio) = &self.audio {
            let sound = self.sounds.heard(sound);
            let file = match sound {
                Sound::Own(id) => self.file_of(id),
                _ => None,
            };
            audio.alert(cue, sound, file, self.settings.alert_volume);
        }
    }

    /// Plays a sound of the list, also while the alerts are silent.
    fn hear_own(&self, n: i32) {
        if let Some(sound) = self.sounds.own().get(n as usize) {
            self.alert(Cue::Finish, Sound::Own(sound.id));
        }
    }

    fn show_adding(&self, adding: bool, problem: SharedString) {
        if let Some(w) = self.window.upgrade() {
            let g = w.global::<crate::Sounds>();
            g.set_adding(adding);
            g.set_problem(problem);
        }
    }

    /// Copies a file that a person picked, on a thread of its own.
    fn add_sound(&mut self, scene: Option<Scene>, path: PathBuf) {
        let Some(folder) = self.sound_folder.clone() else {
            return self.show_adding(false, tr!("Couldn't import the sound"));
        };
        self.show_adding(true, SharedString::new());
        let app = Handle::of(self);
        std::thread::spawn(move || {
            let added = if audio::can_play(&path) {
                let title = path.file_stem().unwrap_or_default().to_string_lossy();
                let copy = files::keep(&path, &folder);
                copy.map(|copy| (title.into(), copy)).map_err(|e| {
                    eprintln!("The sound is not copied: {e}");
                    NoSound::NotCopied
                })
            } else {
                Err(NoSound::NotPlayed)
            };
            app.tell(News::Sound(SoundNews { scene, added }));
        });
    }

    pub fn hear_sound(&mut self, news: SoundNews) {
        let (title, file) = match news.added {
            Ok(added) => added,
            Err(NoSound::NotCopied) => {
                return self.show_adding(false, tr!("Couldn't import the sound"));
            }
            Err(NoSound::NotPlayed) => {
                let problem = tr!(
                    "This sound can't be played. Use an MP3, WAV, FLAC, OGG, or M4A file without copy protection."
                );
                return self.show_adding(false, problem);
            }
        };
        self.show_adding(false, SharedString::new());
        let sound = OwnSound::new(new_own_id(), &title, file);
        if let Some(storage) = &self.storage {
            storage.save_sound(&sound);
        }
        let noise = Noise::File(sound.id);
        self.sounds.add(sound);
        self.use_sounds();
        // The scene can be deleted while its sound is on the way.
        if let Some(scene) = news.scene {
            let mut look = self.scenes.look(scene);
            if look.scene == scene {
                look.noise = noise;
                self.put_scene(look);
            }
        }
    }

    fn remove_sound(&mut self, n: i32) {
        let Some(id) = self.sounds.own().get(n as usize).map(|s| s.id) else {
            return;
        };
        if let Some(storage) = &self.storage {
            storage.delete_sound(id);
        }
        self.sounds.remove(id);
        if self.settings.sound == Some(Sound::Own(id)) {
            self.settings.sound = None;
        }
        self.use_sounds();
        self.use_settings();
    }

    /// Shows the sounds everywhere after a change.
    fn use_sounds(&mut self) {
        self.show_sound_names();
        self.show_routines();
        self.show_settings();
        self.show_book();
        self.sound_scene();
    }

    /// Deletes the copies that nothing uses.
    pub fn clean_sounds(&self) {
        let Some(folder) = self.sound_folder.clone() else {
            return;
        };
        let used: Vec<_> = self.sounds.own().iter().map(|s| s.file.clone()).collect();
        std::thread::spawn(move || {
            if let Err(e) = files::clean(&folder, &used) {
                eprintln!("An old sound stays: {e}");
            }
        });
    }
}

/// Asks for a sound, and gives it to the app. The open scene uses it when `for_scene` is set.
fn pick(app: &Shared, for_scene: bool) {
    let scene = app.borrow().book.open.filter(|_| for_scene);
    let weak = Rc::downgrade(app);
    let picked = files::pick(&tr!("Choose a sound"), &tr!("Sounds"), files::SOUNDS);
    let done = slint::spawn_local(async move {
        if let (Some(path), Some(app)) = (picked.await, weak.upgrade()) {
            command(&app, |a| a.add_sound(scene, path));
        }
    });
    if let Err(e) = done {
        eprintln!("The window for files does not open: {e}");
    }
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let g = window.global::<crate::Sounds>();
    let weak = Rc::downgrade(app);
    g.on_add(move |for_scene| {
        if let Some(app) = weak.upgrade() {
            pick(&app, for_scene);
        }
    });
    let weak = Rc::downgrade(app);
    g.on_play(move |n| {
        if let Some(app) = weak.upgrade() {
            app.borrow().hear_own(n);
        }
    });
    let weak = Rc::downgrade(app);
    g.on_remove(move |n| {
        if let Some(app) = weak.upgrade() {
            command(&app, |a| a.remove_sound(n));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::{Controller, Outside};
    use crate::{SceneBook, SettingsPanel};
    use slint::Model;
    use std::time::{Duration, Instant};

    /// A tenth of a second of silence, on one channel.
    fn wav() -> Vec<u8> {
        let mut bytes = b"RIFF\xC4\x06\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        bytes.extend(b"\x40\x1F\0\0\x80\x3E\0\0\x02\0\x10\0data\xA0\x06\0\0");
        bytes.extend([0; 1696]);
        bytes
    }

    /// Waits for the thread that copies a sound.
    fn hear(app: &Shared) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(10));
            let news = app.borrow().inbox.try_recv();
            if let Ok(News::Sound(news)) = news {
                return command(app, |a| a.hear_sound(news));
            }
        }
        panic!("no sound came");
    }

    #[test]
    fn a_person_adds_a_sound_uses_it_and_removes_it() {
        i_slint_backend_testing::init_no_event_loop();
        let folder = std::env::temp_dir().join(midmari_adapters::storage::new_id());
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Temple gong.wav");
        std::fs::write(&file, wav()).unwrap();
        let c = Controller::new(Outside {
            sounds: Some(folder.join("sounds")),
            ..Outside::default()
        })
        .expect("a window");
        let app = c.shared();
        c.window.invoke_open_settings();
        let settings = c.window.global::<SettingsPanel>();
        let sounds = c.window.global::<crate::Sounds>();
        let book = c.window.global::<SceneBook>();

        command(app, |a| a.add_sound(None, file.clone()));
        assert!(sounds.get_adding());
        hear(app);
        assert!(!sounds.get_adding() && sounds.get_problem().is_empty());
        assert_eq!(sounds.get_names().iter().last().unwrap(), "Temple gong");
        let names = c.window.global::<crate::Sounds>().get_names();
        assert_eq!(names.row_count(), 4, "the routines offer it too");
        let mine = Sound::Own(app.borrow().sounds.own()[0].id);

        settings.set_sound(3);
        settings.invoke_changed_by_hand();
        assert_eq!(app.borrow().settings.sound, Some(mine));

        // A sound for a scene is in use at once.
        book.invoke_turn(1);
        book.invoke_open(0);
        command(app, |a| a.add_sound(a.book.open, file.clone()));
        hear(app);
        let rain = app.borrow().scenes.look(Scene::RainyRoom).noise;
        let second = app.borrow().sounds.own()[1].id;
        assert_eq!(rain, Noise::File(second));
        assert_eq!(book.get_sounds().row_count() as i32, book.get_sound() + 1);
        assert!(app.borrow().file_of(second).unwrap().exists());

        app.borrow_mut().routines[0].sound = mine;
        sounds.invoke_remove(1);
        assert_eq!(book.get_sound(), 0, "the scene shows no sound");
        sounds.invoke_remove(0);
        assert_eq!(app.borrow().settings.sound, None);
        assert_eq!(settings.get_sound(), 0);
        assert_eq!(app.borrow().sound_number(mine), 0, "it shows as the bell");
        // The same choice again keeps what the routine has.
        assert_eq!(app.borrow().choice_of_sound(mine, 0), mine);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_sound_that_cannot_be_copied_says_so() {
        i_slint_backend_testing::init_no_event_loop();
        let folder = std::env::temp_dir().join(midmari_adapters::storage::new_id());
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("gong.wav");
        std::fs::write(&file, wav()).unwrap();
        // The file stands where the folder of the copies must be.
        let c = Controller::new(Outside {
            sounds: Some(file.clone()),
            ..Outside::default()
        })
        .expect("a window");
        let app = c.shared();
        command(app, |a| a.add_sound(None, file));
        hear(app);
        let sounds = c.window.global::<crate::Sounds>();
        assert_eq!(sounds.get_problem(), "Couldn't import the sound");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_is_no_sound_is_refused() {
        i_slint_backend_testing::init_no_event_loop();
        let folder = std::env::temp_dir().join(midmari_adapters::storage::new_id());
        let c = Controller::new(Outside {
            sounds: Some(folder.clone()),
            ..Outside::default()
        })
        .expect("a window");
        let app = c.shared();
        c.window.invoke_open_settings();
        command(app, |a| a.add_sound(None, "gone.mp3".into()));
        hear(app);
        let sounds = c.window.global::<crate::Sounds>();
        assert!(sounds.get_problem().contains("can't be played"));
        assert!(app.borrow().sounds.own().is_empty() && !folder.exists());
    }
}
