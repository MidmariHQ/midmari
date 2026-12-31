//! The sounds of a person, beside those that come with the app. An alert and a scene can use each of them.

use crate::routine::{OwnId, Sound};
use crate::scene::tidy;

/// The sounds of the alerts that come with the app, in the order of every list.
pub const BUILT_IN: [Sound; 3] = [Sound::Bell, Sound::Whistle, Sound::SoftChime];

/// Whether the sound of a scene is quiet, because another app plays or the person is in a call.
///
/// Short sounds of the computer, and the gap between two songs, change nothing.
#[derive(Default, Debug)]
pub struct MakesWay {
    /// Nothing until the first answer.
    quiet: Option<bool>,
    /// Since when the others do the opposite.
    differs: Option<f64>,
}

impl MakesWay {
    /// How long another app plays before the scene is quiet, in seconds.
    pub const QUIET_AFTER: f64 = 1.0;
    /// How long the others are silent before the scene is back.
    pub const BACK_AFTER: f64 = 3.0;

    /// A scene waits for the first answer in silence, so it never starts over the music of a person.
    pub fn is_quiet(&self) -> bool {
        self.quiet != Some(false)
    }

    pub fn knows(&self) -> bool {
        self.quiet.is_some()
    }

    /// Takes a look at the others. Nothing means that the system does not know yet. The first answer counts at once.
    pub fn look(&mut self, others_play: Option<bool>, now: f64) {
        let Some(others_play) = others_play else {
            return;
        };
        let Some(quiet) = self.quiet else {
            self.quiet = Some(others_play);
            return;
        };
        if others_play == quiet {
            self.differs = None;
            return;
        }
        let since = *self.differs.get_or_insert(now);
        let wait = if quiet {
            Self::BACK_AFTER
        } else {
            Self::QUIET_AFTER
        };
        if now - since >= wait {
            *self = Self {
                quiet: Some(others_play),
                differs: None,
            };
        }
    }
}

/// A sound that a person added.
#[derive(Clone, PartialEq, Debug)]
pub struct OwnSound {
    pub id: OwnId,
    pub name: String,
    pub file: String,
}

impl OwnSound {
    pub fn new(id: OwnId, name: &str, file: String) -> Self {
        let name = tidy(name).unwrap_or_else(|| "My sound".into());
        Self { id, name, file }
    }
}

/// The sounds that a person added, in the order of every list.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Sounds(Vec<OwnSound>);

impl Sounds {
    pub fn new(own: Vec<OwnSound>) -> Self {
        Self(own)
    }

    pub fn own(&self) -> &[OwnSound] {
        &self.0
    }

    /// The file of a sound. A deleted one has none.
    pub fn file(&self, id: OwnId) -> Option<&str> {
        let sound = self.0.iter().find(|s| s.id == id);
        sound.map(|s| s.file.as_str())
    }

    /// The choices for an alert: those of the app, and then yours.
    pub fn choices(&self) -> Vec<Sound> {
        let own = self.0.iter().map(|s| Sound::Own(s.id));
        BUILT_IN.into_iter().chain(own).collect()
    }

    /// The sound that an alert plays. For a deleted one it is the bell.
    pub fn heard(&self, sound: Sound) -> Sound {
        match sound {
            Sound::Own(id) if self.file(id).is_none() => Sound::Bell,
            sound => sound,
        }
    }

    pub fn add(&mut self, sound: OwnSound) {
        self.0.push(sound);
    }

    pub fn remove(&mut self, id: OwnId) {
        self.0.retain(|s| s.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_is_quiet_while_another_app_plays() {
        let mut way = MakesWay::default();
        let mut at = |others, now| {
            way.look(Some(others), now);
            way.is_quiet()
        };
        assert!(!at(false, 0.0));
        assert!(!at(true, 1.0), "it can be a short sound of the computer");
        assert!(!at(false, 2.0));
        assert!(!at(true, 3.0));
        assert!(at(true, 4.0));
        assert!(at(false, 5.0), "it can be the gap between two songs");
        assert!(at(true, 7.0));
        assert!(at(false, 8.0));
        assert!(at(false, 10.0));
        assert!(!at(false, 11.0));
    }

    #[test]
    fn a_scene_never_starts_over_the_music_of_a_person() {
        let mut way = MakesWay::default();
        way.look(None, 0.0);
        assert!(way.is_quiet() && !way.knows());
        way.look(Some(true), 0.1);
        assert!(way.is_quiet());
    }

    #[test]
    fn a_deleted_sound_rings_as_the_bell() {
        let gong = OwnSound::new(OwnId(1), " Gong ", "a.mp3".into());
        let mut sounds = Sounds::new(vec![gong]);
        let mine = Sound::Own(OwnId(1));
        assert_eq!(sounds.own()[0].name, "Gong");
        assert_eq!(sounds.choices().last(), Some(&mine));
        assert_eq!(sounds.heard(mine), mine);
        sounds.remove(OwnId(1));
        assert_eq!(sounds.heard(mine), Sound::Bell);
        assert_eq!(sounds.choices(), BUILT_IN);
    }

    #[test]
    fn a_sound_always_has_a_name() {
        assert_eq!(
            OwnSound::new(OwnId(1), "  ", String::new()).name,
            "My sound"
        );
    }
}
