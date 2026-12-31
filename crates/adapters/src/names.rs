//! The words that stand for a value in the files of the app. A word never changes, because the files of a person hold it.

use midmari_core::history::{Measure, Period};
use midmari_core::language::Language;
use midmari_core::repeat::Days;
use midmari_core::routine::{Category, Kind, OwnId, Scene, Sound};
use midmari_core::scene::{Movement, Noise, Shown};
use std::borrow::Cow;

/// A value with a word of its own.
pub trait Named: Copy + PartialEq + 'static {
    const WORDS: &'static [(Self, &'static str)];

    fn word(self) -> Cow<'static, str> {
        let found = Self::WORDS.iter().find(|(value, _)| *value == self);
        found.expect("every value has a word").1.into()
    }

    fn from_word(word: &str) -> Option<Self> {
        listed(word)
    }
}

/// What the word of a scene or a sound of a person starts with. Its ID comes after it.
const SCENE: &str = "own-";
const SOUND: &str = "sound-";

fn own_word(start: &str, id: OwnId) -> Cow<'static, str> {
    format!("{start}{:032x}", id.0).into()
}

fn own_id(start: &str, word: &str) -> Option<OwnId> {
    let id = u128::from_str_radix(word.strip_prefix(start)?, 16);
    id.ok().map(OwnId)
}

fn listed<T: Named>(word: &str) -> Option<T> {
    let found = T::WORDS.iter().find(|(_, w)| *w == word);
    found.map(|(value, _)| *value)
}

impl Named for Scene {
    const WORDS: &'static [(Self, &'static str)] = &[
        (Scene::Plain, "none"),
        (Scene::RainyRoom, "rainy-room"),
        (Scene::SnowyBlossoms, "snowy-blossoms"),
        (Scene::AutumnForest, "autumn-forest"),
        (Scene::LanternNight, "lantern-night"),
        (Scene::DesertStars, "desert-stars"),
        (Scene::NightTrain, "night-train"),
        (Scene::UnderTheSea, "under-the-sea"),
        (Scene::QuietBeach, "quiet-beach"),
        (Scene::NorthernLights, "northern-lights"),
        (Scene::EveningHills, "evening-hills"),
        (Scene::RamadanNight, "ramadan-night"),
    ];

    fn word(self) -> Cow<'static, str> {
        if let Scene::Own(id) = self {
            return own_word(SCENE, id);
        }
        let found = Self::WORDS.iter().find(|(scene, _)| *scene == self);
        found.expect("every scene of the app has a word").1.into()
    }

    /// A scene can be deleted while a routine still names it, so an ID is enough.
    fn from_word(word: &str) -> Option<Self> {
        own_id(SCENE, word).map(Scene::Own).or_else(|| listed(word))
    }
}

impl Named for Language {
    const WORDS: &'static [(Self, &'static str)] = &[];

    fn word(self) -> Cow<'static, str> {
        self.code().into()
    }

    fn from_word(word: &str) -> Option<Self> {
        Language::ALL.into_iter().find(|l| l.code() == word)
    }
}

impl Named for Noise {
    const WORDS: &'static [(Self, &'static str)] = &[(Noise::Silent, "none")];

    fn word(self) -> Cow<'static, str> {
        match self {
            Noise::Silent => "none".into(),
            Noise::Of(scene) => scene.word(),
            Noise::File(id) => own_word(SOUND, id),
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        listed(word)
            .or_else(|| listed::<Scene>(word).map(Noise::Of))
            .or_else(|| own_id(SOUND, word).map(Noise::File))
    }
}

impl Named for Shown {
    const WORDS: &'static [(Self, &'static str)] = &[(Shown::File, "file")];

    fn word(self) -> Cow<'static, str> {
        match self {
            Shown::File => "file".into(),
            Shown::Scene(scene) => scene.word(),
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        listed(word).or_else(|| listed::<Scene>(word).map(Shown::Scene))
    }
}

impl Named for Option<Movement> {
    const WORDS: &'static [(Self, &'static str)] = &[
        (None, "usual"),
        (Some(Movement::Still), "none"),
        (Some(Movement::Rain), "rain"),
        (Some(Movement::Snow), "snow"),
        (Some(Movement::SnowAndPetals), "snow-and-petals"),
        (Some(Movement::Petals), "petals"),
        (Some(Movement::Leaves), "leaves"),
        (Some(Movement::Lanterns), "lanterns"),
        (Some(Movement::Stars), "stars"),
        (Some(Movement::Sand), "sand"),
        (Some(Movement::Sea), "sea"),
        (Some(Movement::Waves), "waves"),
        (Some(Movement::Fireflies), "fireflies"),
        (Some(Movement::RamadanLanterns), "ramadan-lanterns"),
    ];
}

impl Named for Sound {
    const WORDS: &'static [(Self, &'static str)] = &[
        (Sound::Bell, "bell"),
        (Sound::Whistle, "whistle"),
        (Sound::SoftChime, "soft-chime"),
    ];

    fn word(self) -> Cow<'static, str> {
        if let Sound::Own(id) = self {
            return own_word(SOUND, id);
        }
        let found = Self::WORDS.iter().find(|(sound, _)| *sound == self);
        found.expect("every sound of the app has a word").1.into()
    }

    /// A sound can be deleted while a routine still names it, so an ID is enough.
    fn from_word(word: &str) -> Option<Self> {
        own_id(SOUND, word).map(Sound::Own).or_else(|| listed(word))
    }
}

impl Named for Kind {
    const WORDS: &'static [(Self, &'static str)] = &[
        (Kind::Prepare, "prepare"),
        (Kind::Focus, "focus"),
        (Kind::Rest, "rest"),
    ];
}

impl Named for Category {
    const WORDS: &'static [(Self, &'static str)] = &[
        (Category::Training, "training"),
        (Category::Work, "work"),
        (Category::Study, "study"),
    ];
}

impl Named for Measure {
    const WORDS: &'static [(Self, &'static str)] =
        &[(Measure::Focus, "focus"), (Measure::Sessions, "sessions")];
}

impl Named for Period {
    const WORDS: &'static [(Self, &'static str)] = &[(Period::Day, "day"), (Period::Week, "week")];
}

impl Named for Days {
    const WORDS: &'static [(Self, &'static str)] = &[
        (Days::Every, "every"),
        (Days::Weekdays, "weekdays"),
        (Days::Weekly(0), "monday"),
        (Days::Weekly(1), "tuesday"),
        (Days::Weekly(2), "wednesday"),
        (Days::Weekly(3), "thursday"),
        (Days::Weekly(4), "friday"),
        (Days::Weekly(5), "saturday"),
        (Days::Weekly(6), "sunday"),
    ];
}
