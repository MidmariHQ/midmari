//! The scenes: what shows and sounds now, the lists of names, and the pages in the settings.

use crate::connect::on;
use crate::controller::{App, Handle, Shared, command};
use crate::pictures::{Found, PictureNews, Target};
use crate::view_model;
use crate::words::{self, tr};
use crate::{Moves, Place, SceneBook, SceneCard, SceneLook, SettingsPanel, TimerWindow};
use midmari_adapters::audio::has_sound;
use midmari_adapters::files;
use midmari_adapters::platform;
use midmari_adapters::storage::new_own_id;
use midmari_core::routine::{OwnId, Scene};
use midmari_core::scene::{BUILT_IN, Look, Movement, Shown};
use slint::{ComponentHandle, Image, ModelRc, SharedString, Timer, VecModel};
use std::rc::Rc;
use std::time::Duration;

/// How long a person hears a scene in the settings.
const LISTEN: Duration = Duration::from_secs(8);

/// The scene that is open in the settings, and the one that a person listens to.
#[derive(Default)]
pub(crate) struct Book {
    pub open: Option<Scene>,
    pub listens: Option<Scene>,
    /// The preview has its picture.
    ready: bool,
    stop: Timer,
}

fn names(first: &[SharedString], all: &[Look]) -> ModelRc<SharedString> {
    let first = first.iter().cloned();
    let all = all.iter().map(|look| words::name(&look.name));
    ModelRc::new(VecModel::from_iter(first.chain(all)))
}

fn place(scene: Scene) -> Place {
    match scene {
        Scene::Plain => Place::Glow,
        Scene::RainyRoom => Place::Rain,
        Scene::SnowyBlossoms => Place::Snow,
        Scene::AutumnForest => Place::Autumn,
        Scene::LanternNight => Place::Lanterns,
        Scene::DesertStars => Place::Desert,
        Scene::NightTrain => Place::Train,
        Scene::UnderTheSea => Place::Sea,
        Scene::QuietBeach => Place::Beach,
        Scene::NorthernLights => Place::North,
        Scene::EveningHills => Place::Hills,
        Scene::RamadanNight => Place::Ramadan,
        Scene::Own(_) => Place::Own,
    }
}

/// The component that draws a movement, and its name in the lists.
fn moves(movement: Movement) -> (Option<Moves>, SharedString) {
    let (moves, name) = match movement {
        Movement::Still => return (None, tr!("None")),
        Movement::Rain => (Moves::Rain, tr!("Rain")),
        Movement::Snow => (Moves::Snow, tr!("Snow")),
        Movement::SnowAndPetals => (Moves::SnowAndPetals, tr!("Snow and petals")),
        Movement::Petals => (Moves::Petals, tr!("Petals")),
        Movement::Leaves => (Moves::Leaves, tr!("Leaves")),
        Movement::Lanterns => (Moves::Lanterns, tr!("Lanterns")),
        Movement::Stars => (Moves::Stars, tr!("Stars")),
        Movement::Sand => (Moves::Sand, tr!("Drifting sand")),
        Movement::Sea => (Moves::Sea, tr!("Bubbles and fish")),
        Movement::Waves => (Moves::Waves, tr!("Waves")),
        Movement::Fireflies => (Moves::Fireflies, tr!("Fireflies")),
        Movement::RamadanLanterns => (Moves::RamadanLanterns, tr!("Ramadan lanterns")),
    };
    (Some(moves), name)
}

/// A scene as the window draws it. `own` is the picture of a person, for the dark and the light theme.
fn view(look: &Look, own: Option<(Image, Image)>) -> SceneLook {
    let place = match (&own, look.shows, look.scene) {
        (Some(_), ..) => Place::Own,
        (None, Shown::Scene(scene), _) => place(scene),
        // The file cannot be read.
        (None, Shown::File, Scene::Own(_)) => Place::Glow,
        (None, Shown::File, scene) => place(scene),
    };
    let (dark, light) = own.unwrap_or_default();
    let moving = |light| {
        let all = look.moving(light).into_iter();
        ModelRc::new(VecModel::from_iter(all.filter_map(|m| moves(m).0)))
    };
    SceneLook {
        key: key(look).into(),
        place,
        dark,
        light,
        moves_dark: moving(false),
        moves_light: moving(true),
        rests: look.rests(),
    }
}

/// Different for each look of a scene.
fn key(look: &Look) -> String {
    let files = (look.file(false), look.file(true));
    format!("{:?}", (look.scene, look.shows, files, look.movement))
}

/// The scenes that have a sound, in the order of the list. The first choice of the list is no sound.
pub(crate) fn noises() -> impl Iterator<Item = Scene> {
    BUILT_IN.into_iter().filter(|scene| has_sound(*scene))
}

impl App {
    /// The choices for a routine: no scene, and then each one.
    pub fn scene_choices(&self) -> Vec<Scene> {
        let all = self.scenes.all().into_iter().map(|look| look.scene);
        std::iter::once(Scene::Plain).chain(all).collect()
    }

    /// The number of a scene among the choices. A deleted one counts as no scene.
    pub fn scene_number(&self, scene: Scene) -> i32 {
        view_model::position(&self.scene_choices(), &scene)
    }

    /// The number of the choice for all presets. The first one is "Same as routine".
    pub fn all_scenes_number(&self) -> i32 {
        self.settings
            .scene
            .map_or(0, |scene| self.scene_number(scene) + 1)
    }

    /// The choice behind a number. The same number as before changes nothing, also for a deleted scene.
    pub fn choice_of_all(&self, number: i32) -> Option<Scene> {
        if number == self.all_scenes_number() {
            return self.settings.scene;
        }
        let choices = self.scene_choices();
        (number > 0).then(|| choices.get(number as usize - 1).copied())?
    }

    /// Gives every list the names of the scenes.
    pub fn show_scene_names(&self) {
        let all = self.scenes.all();
        if let Some(w) = self.window.upgrade() {
            let lists = w.global::<crate::Scenes>();
            lists.set_names(names(&[tr!("Same as routine"), tr!("None")], &all));
            lists.set_own_names(names(&[tr!("None")], &all));
            lists.set_step_names(names(&[tr!("Same as routine"), tr!("None")], &all));
            lists.set_walk_names(names(&[tr!("Automatic"), tr!("None")], &all));
            w.set_look(self.all_scenes_number());
        }
    }

    /// Shows the scene of now. While its picture is on the way, the one before stays.
    pub fn show_scene(&mut self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let look = self.scenes.look(self.scene_now());
        if w.get_view().key == key(&look) && !self.scene_waits {
            return;
        }
        let files = [look.file(false), look.file(true)];
        let files: Vec<String> = files.into_iter().flatten().map(Into::into).collect();
        self.pictures.show_only(files.clone());
        let app = Handle::of(self);
        let handle = || app.clone();
        let mut found = Vec::new();
        self.scene_waits = false;
        for file in &files {
            match self.pictures.big(file, handle) {
                Found::Here(image) => found.push(image),
                Found::Later => self.scene_waits = true,
                Found::Broken => {}
            }
        }
        if self.scene_waits {
            return;
        }
        let both = match &found[..] {
            [dark, light] => Some((dark.clone(), light.clone())),
            // One of the two cannot be read.
            [one] => Some((one.clone(), one.clone())),
            _ => None,
        };
        w.set_view(view(&look, both));
    }

    fn card(&mut self, look: &Look) -> SceneCard {
        let mut small = |file: Option<&str>| {
            let app = Handle::of(self);
            let handle = || app.clone();
            match self.pictures.small(file?, handle) {
                Found::Here(image) => Some(image),
                Found::Later | Found::Broken => None,
            }
        };
        let (dark, light) = (small(look.file(false)), small(look.file(true)));
        let at = match look.shows {
            Shown::Scene(shown) => BUILT_IN.iter().position(|scene| *scene == shown),
            Shown::File => None,
        };
        SceneCard {
            name: words::name(&look.name),
            note: match (look.comes_with_app(), look.is_own()) {
                (true, true) => tr!("Changed"),
                (true, false) => SharedString::new(),
                (false, _) => tr!("Custom"),
            },
            at: at.map_or(-1, |at| at as i32),
            dark: dark.unwrap_or_default(),
            light: light.unwrap_or_default(),
        }
    }

    /// Shows the page of the settings that is open.
    pub fn show_book(&mut self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        if !w.global::<SettingsPanel>().get_open() {
            return;
        }
        let g = w.global::<SceneBook>();
        g.set_listening(self.book.listens.is_some());
        let all = self.scenes.all();
        match (g.get_page(), self.book.open) {
            // The settings show a row of them, and the page after it shows them all.
            (0 | 1, _) => {
                let cards: Vec<_> = all.iter().map(|look| self.card(look)).collect();
                g.set_cards(ModelRc::new(VecModel::from(cards)));
            }
            (2, Some(scene)) => {
                let look = self.scenes.look(scene);
                let card = self.card(&look);
                let small = (card.dark.clone(), card.light.clone());
                // The movement goes on while only the sound or the name changes.
                let own = look.file(false).map(|_| small);
                let ready = own
                    .as_ref()
                    .is_none_or(|(dark, light)| dark.size().width.min(light.size().width) > 0);
                if g.get_view().key != key(&look) || !std::mem::replace(&mut self.book.ready, ready)
                {
                    g.set_view(view(&look, own));
                }
                g.set_card(card);
                g.set_comes_with_app(look.comes_with_app());
                g.set_differs(look.is_own());
                let pictures = look.pictures();
                let names = pictures.iter().map(|shown| match shown {
                    Shown::Scene(scene) => words::name(&Look::original(*scene).name),
                    Shown::File => tr!("Custom"),
                });
                g.set_pictures(ModelRc::new(VecModel::from_iter(names)));
                g.set_picture(view_model::position(&pictures, &look.shows));
                g.set_shows_own(look.shows == Shown::File);
                g.set_has_light(look.shows == Shown::File && look.picture_light.is_some());
                let names = look.movements().into_iter();
                let names = names.map(|m| m.map_or_else(|| tr!("Original"), |m| moves(m).1));
                g.set_movements(ModelRc::new(VecModel::from_iter(names)));
                g.set_movement(look.movement_number() as i32);
                g.set_sounds(self.noise_names());
                // A deleted sound is no sound.
                g.set_sound(view_model::position(&self.noise_choices(), &look.noise));
                g.set_volume((look.volume * 100.0).round());
            }
            _ => {}
        }
    }

    pub fn turn_to(&mut self, page: i32) {
        self.listen(None);
        if let Some(w) = self.window.upgrade() {
            let g = w.global::<SceneBook>();
            g.set_problem("".into());
            w.global::<crate::Sounds>().set_problem("".into());
            g.set_page(page);
        }
        self.show_book();
    }

    fn open_scene(&mut self, scene: Scene) {
        self.book.open = Some(scene);
        self.show_scene_name();
        self.turn_to(2);
    }

    fn show_scene_name(&self) {
        if let (Some(w), Some(scene)) = (self.window.upgrade(), self.book.open) {
            let name = self.scenes.look(scene).name;
            w.global::<SceneBook>().set_name(name.into());
        }
    }

    fn create_scene(&mut self) {
        let id: OwnId = new_own_id();
        self.put_scene(Look::new(id));
        self.open_scene(Scene::Own(id));
    }

    /// Saves the change of a scene, and shows it everywhere.
    pub fn put_scene(&mut self, look: Look) {
        if let Some(storage) = &self.storage {
            if look.is_own() {
                storage.save_scene(&look);
            } else {
                storage.delete_scene(look.scene);
            }
        }
        self.scenes.put(look);
        self.use_scenes();
    }

    /// Shows the scenes everywhere after a change.
    pub fn use_scenes(&mut self) {
        self.show_scene_names();
        self.show_routines();
        self.show_settings();
        self.show_book();
        self.show_all();
    }

    fn change_scene(&mut self, change: impl FnOnce(&mut Look)) {
        let Some(scene) = self.book.open else { return };
        let mut look = self.scenes.look(scene);
        let before = look.clone();
        change(&mut look);
        if look != before {
            self.put_scene(look);
        }
    }

    /// Deletes the open scene, or brings back the one of the app.
    fn remove_scene(&mut self) {
        let Some(scene) = self.book.open else { return };
        if let Some(storage) = &self.storage {
            storage.delete_scene(scene);
        }
        self.scenes.remove(scene);
        if let Scene::Own(_) = scene {
            if self.settings.scene == Some(scene) {
                self.settings.scene = None;
                self.use_settings();
            }
            self.turn_to(1);
        }
        self.use_scenes();
    }

    /// Plays the sound of a scene for a few seconds, or stops it.
    pub fn listen(&mut self, scene: Option<Scene>) {
        self.book.listens = scene;
        self.book.stop.stop();
        if scene.is_some() {
            let app = self.me.clone();
            let stop = move || {
                if let Some(app) = app.upgrade() {
                    command(&app, |a| a.listen(None));
                }
            };
            self.book
                .stop
                .start(slint::TimerMode::SingleShot, LISTEN, stop);
        }
        self.sound_scene();
        self.show_book();
    }

    fn set_reading(&self, reading: bool, problem: SharedString) {
        if let Some(w) = self.window.upgrade() {
            let g = w.global::<SceneBook>();
            g.set_reading(reading);
            g.set_problem(problem);
        }
    }

    /// Reads a picture that a person picked, and uses it.
    pub fn add_picture(&mut self, target: Target, path: std::path::PathBuf) {
        self.set_reading(true, SharedString::new());
        let app = Handle::of(self);
        let handle = || app.clone();
        if !self.pictures.add(target, path, handle) {
            self.set_reading(false, tr!("Couldn't import the picture"));
        }
    }

    pub fn hear_picture(&mut self, news: PictureNews) {
        match news {
            PictureNews::Read(file, sizes) => {
                self.pictures.take(&file, sizes);
                self.show_scene();
                self.show_book();
            }
            PictureNews::Added {
                target,
                title,
                file,
                sizes,
            } => {
                self.set_reading(false, SharedString::new());
                self.pictures.take(&file, Some(sizes));
                // The scene can be deleted while its picture is on the way.
                let mut look = self.scenes.look(target.scene);
                if look.scene == target.scene {
                    if target.light {
                        look.set_light_picture(Some(file));
                    } else {
                        // A phone names a photo by a number, which says nothing about the scene.
                        let title = if platform::HAS_DESKTOP {
                            title
                        } else {
                            look.name.clone()
                        };
                        look.take_picture(file, &title);
                    }
                    self.put_scene(look);
                    self.show_scene_name();
                }
            }
            PictureNews::Refused => {
                self.set_reading(
                    false,
                    tr!("This picture can't be opened. Use a JPG or PNG file."),
                );
            }
        }
    }
}

/// Asks for a picture, and gives it to the app.
fn pick(app: &Shared, target: Target) {
    let weak = Rc::downgrade(app);
    let picked = files::pick(&tr!("Choose a picture"), &tr!("Pictures"), files::PICTURES);
    let done = slint::spawn_local(async move {
        if let (Some(path), Some(app)) = (picked.await, weak.upgrade()) {
            command(&app, |a| a.add_picture(target, path));
        }
    });
    if let Err(e) = done {
        eprintln!("The window for files does not open: {e}");
    }
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let g = window.global::<SceneBook>();
    on!(app, g, on_turn, |a, page| a.turn_to(page));
    on!(app, g, on_open, |a, n| {
        let scene = a.scenes.all()[n as usize].scene;
        a.open_scene(scene);
    });
    on!(app, g, on_rename, |a, name| a
        .change_scene(|l| l.rename(&name)));
    on!(app, g, on_create, |a| a.create_scene());
    on!(app, g, on_remove_light, |a| a
        .change_scene(|l| l.set_light_picture(None)));
    on!(app, g, on_set_picture, |a, n| a.change_scene(|l| {
        if let Some(shown) = l.pictures().get(n as usize) {
            l.shows = *shown;
        }
    }));
    on!(app, g, on_set_movement, |a, n| a.change_scene(|l| {
        if let Some(movement) = l.movements().get(n as usize) {
            l.movement = *movement;
        }
    }));
    on!(app, g, on_set_sound, |a, n| {
        if let Some(noise) = a.noise_choices().get(n as usize).copied() {
            a.change_scene(|l| l.noise = noise);
        }
    });
    on!(app, g, on_set_volume, |a, volume| a
        .change_scene(|l| l.volume = volume / 100.0));
    on!(app, g, on_listen, |a| {
        let scene = a.book.open.filter(|_| a.book.listens.is_none());
        a.listen(scene);
    });
    on!(app, g, on_remove, |a| a.remove_scene());
    let weak = Rc::downgrade(app);
    g.on_pick(move |light| {
        let Some(app) = weak.upgrade() else { return };
        let scene = app.borrow().book.open;
        if let Some(scene) = scene {
            pick(&app, Target { scene, light });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::{Controller, Outside};
    use midmari_core::scene::Noise;
    use std::path::Path;
    use std::time::Instant;

    fn photo() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/scenes/small/rain-dark.jpg")
    }

    /// Waits for the thread of the pictures.
    fn hear(app: &Shared) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(10));
            let news = app.borrow().inbox.try_recv();
            if let Ok(crate::controller::News::Picture(news)) = news {
                return command(app, |a| a.hear_picture(news));
            }
        }
        panic!("no picture came");
    }

    #[test]
    fn a_person_adds_a_scene_uses_it_and_deletes_it() {
        i_slint_backend_testing::init_no_event_loop();
        let folder = std::env::temp_dir().join(midmari_adapters::storage::new_id());
        let c = Controller::new(Outside {
            pictures: Some(folder.clone()),
            ..Outside::default()
        })
        .expect("a window");
        let app = c.shared();
        c.window.invoke_open_settings();
        let settings = c.window.global::<SettingsPanel>();
        let book = c.window.global::<SceneBook>();
        book.invoke_turn(1);
        assert_eq!(slint::Model::row_count(&book.get_cards()), 11);

        book.invoke_create();
        assert_eq!((book.get_page(), book.get_shows_own()), (2, false));
        assert_eq!(book.get_card().name, "My scene");
        let scene = app.borrow().book.open.expect("the new scene");
        let light = false;
        command(app, |a| a.add_picture(Target { scene, light }, photo()));
        assert!(book.get_reading());
        hear(app);
        assert_eq!((book.get_page(), book.get_reading()), (2, false));
        assert_eq!(book.get_card().name, "rain-dark");
        assert!(book.get_shows_own() && !book.get_comes_with_app());
        book.invoke_rename("Our garden".into());
        book.invoke_set_movement(2);
        book.invoke_set_sound(1);
        let names = c.window.global::<crate::Scenes>().get_names();
        assert_eq!(slint::Model::iter(&names).last().unwrap(), "Our garden");

        // The scene for all presets shows on the timer.
        settings.set_scene(13);
        settings.invoke_changed_by_hand();
        let mine = app.borrow().scenes.own()[0].scene;
        assert_eq!(app.borrow().settings.scene, Some(mine));
        assert_eq!(
            c.window.get_view().place,
            Place::Rain,
            "the picture is on its way"
        );
        hear(app);
        assert_eq!(c.window.get_view().place, Place::Own);
        let moves = c.window.get_view().moves_dark;
        assert_eq!(
            slint::Model::iter(&moves).collect::<Vec<_>>(),
            [Moves::Snow]
        );

        app.borrow_mut().routines[0].scene = mine;
        book.invoke_remove();
        assert_eq!(book.get_page(), 1);
        assert_eq!(app.borrow().settings.scene, None);
        assert_ne!(c.window.get_view().place, Place::Own);
        assert_eq!(app.borrow().scene_number(mine), 0, "it shows as none");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_scene_of_the_app_changes_and_comes_back() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let app = c.shared();
        c.window.invoke_open_settings();
        let book = c.window.global::<SceneBook>();
        book.invoke_turn(1);
        book.invoke_open(5);
        assert_eq!(book.get_card().name, "Night train");
        assert!(!book.get_differs());
        book.invoke_set_sound(0);
        book.invoke_set_volume(50.0);
        assert!(book.get_differs());
        let look = app.borrow().scenes.look(Scene::NightTrain);
        assert_eq!((look.noise, look.volume), (Noise::Silent, 0.5));
        book.invoke_remove();
        assert!(!book.get_differs());
        assert!(app.borrow().scenes.own().is_empty());
        assert_eq!(book.get_page(), 2, "the scene is still there");
    }

    #[test]
    fn each_layer_of_a_scene_is_a_choice_of_its_own() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let app = c.shared();
        c.window.invoke_open_settings();
        let book = c.window.global::<SceneBook>();
        let names = |all: ModelRc<SharedString>| slint::Model::iter(&all).collect::<Vec<_>>();
        let moves = |look: SceneLook| slint::Model::iter(&look.moves_dark).collect::<Vec<_>>();
        book.invoke_turn(1);
        book.invoke_open(5);
        let all = names(book.get_movements());
        assert_eq!((all.len(), all[0].as_str()), (14, "Original"));
        assert!(moves(book.get_view()).is_empty() && !book.get_view().rests);
        // The movement of another scene, over the same picture and with the same sound.
        book.invoke_set_movement(12);
        assert_eq!(moves(book.get_view()), [Moves::Fireflies]);
        assert_eq!(book.get_view().place, Place::Train);
        assert_eq!(book.get_movement(), 12);
        book.invoke_set_picture(3);
        assert_eq!(book.get_view().place, Place::Lanterns);
        assert_eq!(moves(book.get_view()), [Moves::Fireflies]);
        assert_eq!(book.get_card().at, 3);
        book.invoke_set_movement(0);
        assert_eq!(moves(book.get_view()), [Moves::Lanterns]);
        book.invoke_set_movement(1);
        assert!(book.get_view().rests, "nothing moves at all");
        let look = app.borrow().scenes.look(Scene::NightTrain);
        assert_eq!(look.noise, Noise::Of(Scene::NightTrain));
        book.invoke_remove();
        assert_eq!(book.get_view().place, Place::Train);
        assert!(!book.get_differs());
    }

    #[test]
    fn a_step_names_the_scene_it_has_without_a_choice() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let lists = c.window.global::<crate::Scenes>();
        let first = |names| slint::Model::iter(&names).next().unwrap();
        assert_eq!(first(lists.get_step_names()), "Same as routine");
        assert_eq!(first(lists.get_walk_names()), "Automatic");
        let routines = c.window.global::<crate::Routines>();
        for (id, walks) in [("preset-interval-walk", true), ("preset-training", false)] {
            routines.invoke_open(id.into());
            let steps = routines.get_steps();
            assert!(
                slint::Model::iter(&steps).any(|step| step.walks) == walks,
                "{id}"
            );
        }
    }

    #[test]
    fn a_picture_that_is_gone_shows_no_scene() {
        i_slint_backend_testing::init_no_event_loop();
        let folder = std::env::temp_dir().join(midmari_adapters::storage::new_id());
        let mut look = Look::new(OwnId(7));
        look.take_picture("gone.jpg".into(), "Gone");
        let c = Controller::new(Outside {
            pictures: Some(folder),
            scenes: vec![look.clone()],
            ..Outside::default()
        })
        .expect("a window");
        let app = c.shared();
        command(app, |a| {
            a.settings.scene = Some(look.scene);
            a.use_settings();
        });
        hear(app);
        assert_eq!(c.window.get_view().place, Place::Glow);
    }
}
