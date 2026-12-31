//! The scenes: those that come with the app, those that a person changed, and those that a person made.
//!
//! A scene is three layers that know nothing of each other: a picture, a movement over it, and a sound.

use crate::routine::{OwnId, Scene};

/// The scenes with a picture that come with the app, in the order of every list.
pub const BUILT_IN: [Scene; 11] = [
    Scene::RainyRoom,
    Scene::SnowyBlossoms,
    Scene::AutumnForest,
    Scene::LanternNight,
    Scene::DesertStars,
    Scene::NightTrain,
    Scene::UnderTheSea,
    Scene::QuietBeach,
    Scene::NorthernLights,
    Scene::EveningHills,
    Scene::RamadanNight,
];

/// The picture of a scene.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shown {
    /// The picture of a scene that comes with the app.
    Scene(Scene),
    /// The file of a person.
    File,
}

/// What moves over a picture. Each one goes with every picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Movement {
    Still,
    Rain,
    Snow,
    SnowAndPetals,
    Petals,
    Leaves,
    Lanterns,
    Stars,
    Sand,
    Sea,
    Waves,
    Fireflies,
    RamadanLanterns,
}

/// Every movement, in the order of every list.
pub const MOVEMENTS: [Movement; 13] = [
    Movement::Still,
    Movement::Rain,
    Movement::Snow,
    Movement::SnowAndPetals,
    Movement::Petals,
    Movement::Leaves,
    Movement::Lanterns,
    Movement::Stars,
    Movement::Sand,
    Movement::Sea,
    Movement::Waves,
    Movement::Fireflies,
    Movement::RamadanLanterns,
];

/// What moves over a picture of the app when a person chose nothing. The night train and the northern lights have
/// parts of the picture itself that slide.
fn usual(scene: Scene, light: bool) -> &'static [Movement] {
    match (scene, light) {
        (Scene::RainyRoom, _) => &[Movement::Rain],
        (Scene::SnowyBlossoms, _) => &[Movement::SnowAndPetals],
        (Scene::AutumnForest, _) => &[Movement::Leaves],
        (Scene::LanternNight, _) => &[Movement::Lanterns],
        (Scene::DesertStars, true) => &[Movement::Sand],
        (Scene::DesertStars, false) => &[Movement::Stars, Movement::Sand],
        (Scene::UnderTheSea, _) => &[Movement::Sea],
        (Scene::QuietBeach, true) => &[Movement::Waves],
        (Scene::QuietBeach, false) => &[Movement::Stars, Movement::Waves],
        (Scene::NorthernLights, true) => &[Movement::Snow],
        (Scene::EveningHills, false) => &[Movement::Fireflies],
        (Scene::RamadanNight, true) => &[Movement::RamadanLanterns],
        (Scene::RamadanNight, false) => &[Movement::Stars, Movement::RamadanLanterns],
        _ => &[],
    }
}

/// What a scene sounds like.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Noise {
    Silent,
    /// The sound of a scene that comes with the app.
    Of(Scene),
    /// A sound of a person. It can be deleted, and then the scene is silent.
    File(OwnId),
}

/// How a scene looks and sounds.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub scene: Scene,
    pub name: String,
    pub shows: Shown,
    /// The file of a person. It stays while the scene shows a picture of the app, so the way back is one choice.
    pub picture: Option<String>,
    /// The file for the light theme. Without one, both themes have the same picture.
    pub picture_light: Option<String>,
    /// Without a choice, it is the usual one of the picture.
    pub movement: Option<Movement>,
    pub noise: Noise,
    /// From 0 to 1. The volume of all scenes in the settings comes on top.
    pub volume: f32,
}

/// The name of a new scene.
const NEW: &str = "My scene";

/// The longest name of a scene or a sound, in characters.
pub const LONGEST: usize = 40;

/// A name of a person without the spaces around it, and no longer than fits. An empty one is no name.
pub(crate) fn tidy(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(LONGEST).collect();
    (!name.is_empty()).then(|| name.trim_end().into())
}

fn name(scene: Scene) -> &'static str {
    match scene {
        Scene::RainyRoom => "Rainy room",
        Scene::SnowyBlossoms => "Snowy blossoms",
        Scene::AutumnForest => "Autumn forest",
        Scene::LanternNight => "Lantern night",
        Scene::DesertStars => "Desert stars",
        Scene::NightTrain => "Night train",
        Scene::UnderTheSea => "Under the sea",
        Scene::QuietBeach => "Quiet beach",
        Scene::NorthernLights => "Northern lights",
        Scene::EveningHills => "Evening hills",
        Scene::RamadanNight => "Ramadan night",
        // A deleted scene looks like no scene.
        Scene::Plain | Scene::Own(_) => "No scene",
    }
}

impl Look {
    /// A scene as it comes with the app.
    pub fn original(scene: Scene) -> Self {
        Self {
            scene,
            name: name(scene).into(),
            shows: Shown::Scene(scene),
            picture: None,
            picture_light: None,
            movement: None,
            noise: if BUILT_IN.contains(&scene) && scene != Scene::EveningHills {
                Noise::Of(scene)
            } else {
                Noise::Silent
            },
            volume: 1.0,
        }
    }

    /// A new scene of a person. It starts with the calmest picture of the app, and without a sound.
    pub fn new(id: OwnId) -> Self {
        Self {
            name: NEW.into(),
            shows: Shown::Scene(Scene::EveningHills),
            ..Self::original(Scene::Own(id))
        }
    }

    pub fn comes_with_app(&self) -> bool {
        BUILT_IN.contains(&self.scene)
    }

    /// Whether a person changed it, or made it.
    pub fn is_own(&self) -> bool {
        *self != Self::original(self.scene)
    }

    /// Gives it another name. An empty name changes nothing, and a scene of the app keeps its name.
    pub fn rename(&mut self, name: &str) {
        if let (false, Some(name)) = (self.comes_with_app(), tidy(name)) {
            self.name = name;
        }
    }

    /// The file for this theme, when the scene shows a file.
    pub fn file(&self, light: bool) -> Option<&str> {
        if self.shows != Shown::File {
            return None;
        }
        let own = self.picture_light.as_deref().filter(|_| light);
        own.or(self.picture.as_deref())
    }

    /// The pictures to choose from: those of the app, and the one of a person when there is one.
    pub fn pictures(&self) -> Vec<Shown> {
        let own = self.picture.iter().map(|_| Shown::File);
        BUILT_IN.map(Shown::Scene).into_iter().chain(own).collect()
    }

    /// Takes the picture of a person, and shows it. `title` names a scene that has no name yet.
    pub fn take_picture(&mut self, file: String, title: &str) {
        self.picture = Some(file);
        self.shows = Shown::File;
        if self.name == NEW {
            self.rename(title);
        }
    }

    /// Uses another picture for the light theme, or the same one again. It needs a picture to stand beside.
    pub fn set_light_picture(&mut self, file: Option<String>) {
        if self.picture.is_some() {
            self.picture_light = file;
        }
    }

    /// The movements to choose from. Only a picture of the app has a usual one.
    pub fn movements(&self) -> Vec<Option<Movement>> {
        let usual = (self.shows != Shown::File).then_some(None);
        let all = MOVEMENTS.into_iter().map(Some);
        usual.into_iter().chain(all).collect()
    }

    /// The number of its movement among the choices.
    pub fn movement_number(&self) -> usize {
        let place = self.movements().iter().position(|m| *m == self.movement);
        // A file without a choice stands still, which is the first choice then.
        place.unwrap_or(0)
    }

    /// Everything that moves over the picture.
    pub fn moving(&self, light: bool) -> Vec<Movement> {
        match (self.movement, self.shows) {
            (Some(Movement::Still), _) | (None, Shown::File) => Vec::new(),
            (Some(movement), _) => vec![movement],
            (None, Shown::Scene(scene)) => usual(scene, light).to_vec(),
        }
    }

    /// Whether the picture stands still too, such as the view from the night train.
    pub fn rests(&self) -> bool {
        self.movement == Some(Movement::Still)
    }
}

/// The scenes that differ from those of the app. The app keeps only these.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Scenes(Vec<Look>);

impl Scenes {
    pub fn new(own: Vec<Look>) -> Self {
        let mut scenes = Self::default();
        for look in own {
            scenes.put(look);
        }
        scenes
    }

    /// Every scene with a picture: those of the app, and then yours.
    pub fn all(&self) -> Vec<Look> {
        let own = self.0.iter().filter(|l| !l.comes_with_app());
        BUILT_IN
            .iter()
            .map(|scene| self.look(*scene))
            .chain(own.cloned())
            .collect()
    }

    /// Those that a person made or changed.
    pub fn own(&self) -> &[Look] {
        &self.0
    }

    /// The scene as it shows now. One that is deleted is no scene.
    pub fn look(&self, scene: Scene) -> Look {
        let own = self.0.iter().find(|l| l.scene == scene);
        own.cloned().unwrap_or_else(|| {
            Look::original(match scene {
                Scene::Own(_) => Scene::Plain,
                scene => scene,
            })
        })
    }

    /// Adds a scene, or changes it. A scene of the app that is as it came needs no place here.
    pub fn put(&mut self, look: Look) {
        let place = self.0.iter().position(|l| l.scene == look.scene);
        match (place, look.is_own()) {
            (Some(k), true) => self.0[k] = look,
            (None, true) => self.0.push(look),
            (Some(k), false) => drop(self.0.remove(k)),
            (None, false) => {}
        }
    }

    /// Deletes a scene of a person, and brings one of the app back as it came.
    pub fn remove(&mut self, scene: Scene) {
        self.0.retain(|l| l.scene != scene);
    }

    /// The files of all pictures.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        let both = self.0.iter().flat_map(|l| [&l.picture, &l.picture_light]);
        both.flatten().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINE: Scene = Scene::Own(OwnId(7));

    fn mine() -> Look {
        let mut look = Look::new(OwnId(7));
        look.take_picture("a.jpg".into(), "  Our garden ");
        look
    }

    #[test]
    fn a_new_scene_comes_after_those_of_the_app() {
        let scenes = Scenes::new(vec![mine()]);
        let all = scenes.all();
        assert_eq!(all.len(), BUILT_IN.len() + 1);
        assert_eq!(all.last().unwrap().name, "Our garden");
        assert_eq!(scenes.look(MINE).noise, Noise::Silent);
    }

    #[test]
    fn a_deleted_scene_shows_as_no_scene() {
        let mut scenes = Scenes::new(vec![mine()]);
        scenes.remove(MINE);
        let look = scenes.look(MINE);
        assert_eq!((look.scene, look.name.as_str()), (Scene::Plain, "No scene"));
        assert_eq!(look.noise, Noise::Silent);
    }

    #[test]
    fn a_scene_of_the_app_comes_back_as_it_was() {
        let mut scenes = Scenes::default();
        let mut look = scenes.look(Scene::NightTrain);
        look.noise = Noise::Of(Scene::RainyRoom);
        look.rename("Another name");
        scenes.put(look.clone());
        assert_eq!(scenes.look(Scene::NightTrain).name, "Night train");
        assert_eq!(scenes.own().len(), 1);
        look.noise = Noise::Of(Scene::NightTrain);
        scenes.put(look);
        assert!(scenes.own().is_empty(), "it is as it came");
    }

    #[test]
    fn the_light_theme_can_have_a_picture_of_its_own() {
        let mut look = Look::original(Scene::RainyRoom);
        look.set_light_picture(Some("b.jpg".into()));
        assert!(!look.is_own(), "it needs the other picture first");
        let mut look = mine();
        assert_eq!(look.file(true), Some("a.jpg"));
        look.set_light_picture(Some("b.jpg".into()));
        assert_eq!(
            (look.file(false), look.file(true)),
            (Some("a.jpg"), Some("b.jpg"))
        );
        look.set_light_picture(None);
        assert_eq!(look.file(true), Some("a.jpg"));
    }

    #[test]
    fn a_picture_of_the_app_can_take_the_place_of_a_file() {
        let mut look = mine();
        assert_eq!(look.pictures().len(), BUILT_IN.len() + 1);
        look.shows = Shown::Scene(Scene::LanternNight);
        assert_eq!(look.file(false), None);
        assert_eq!(look.moving(false), [Movement::Lanterns]);
        look.shows = Shown::File;
        assert_eq!(look.file(false), Some("a.jpg"), "the file is still there");
    }

    #[test]
    fn every_movement_goes_with_every_picture() {
        for scene in BUILT_IN {
            let mut look = Look::original(scene);
            for movement in MOVEMENTS {
                look.movement = Some(movement);
                let still = movement == Movement::Still;
                assert_eq!(look.moving(true).is_empty(), still);
                assert_eq!(look.moving(true), look.moving(false));
                assert_eq!((look.rests(), look.is_own()), (still, true));
            }
            look.movement = None;
            assert!(!look.is_own() && look.movement_number() == 0);
        }
    }

    #[test]
    fn a_picture_of_the_app_has_its_usual_movement() {
        let desert = Look::original(Scene::DesertStars);
        assert_eq!(desert.moving(false), [Movement::Stars, Movement::Sand]);
        assert_eq!(desert.moving(true), [Movement::Sand]);
        let beach = Look::original(Scene::QuietBeach);
        assert_eq!(beach.moving(false), [Movement::Stars, Movement::Waves]);
        assert_eq!(beach.moving(true), [Movement::Waves]);
        let ramadan = Look::original(Scene::RamadanNight);
        assert_eq!(ramadan.moving(true), [Movement::RamadanLanterns]);
        assert_eq!(
            ramadan.moving(false),
            [Movement::Stars, Movement::RamadanLanterns]
        );
        let hills = Look::new(OwnId(7));
        assert_eq!(hills.moving(false), [Movement::Fireflies]);
        assert!(hills.moving(true).is_empty() && !hills.rests());
    }

    #[test]
    fn a_file_has_no_usual_movement() {
        let mut look = mine();
        assert!(look.moving(false).is_empty());
        assert_eq!(look.movements().len(), MOVEMENTS.len());
        look.movement = Some(Movement::Snow);
        assert_eq!(look.movements()[look.movement_number()], look.movement);
        assert_eq!(look.moving(false), [Movement::Snow]);
    }

    #[test]
    fn a_new_scene_takes_the_name_of_its_first_picture() {
        let mut look = Look::new(OwnId(1));
        assert_eq!((look.name.as_str(), look.is_own()), ("My scene", true));
        look.take_picture("a.jpg".into(), " ");
        assert_eq!(look.name, "My scene");
        look.take_picture("a.jpg".into(), "Garden");
        look.take_picture("b.jpg".into(), "Beach");
        look.rename("  ");
        assert_eq!(look.name, "Garden", "a name of a person stays");
    }
}
