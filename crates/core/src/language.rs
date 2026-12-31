//! The languages of the app, and which one a person sees.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Arabic,
    German,
    English,
    French,
    Hindi,
    Russian,
    Turkish,
    Chinese,
}

impl Language {
    /// In the order of the list in the settings.
    pub const ALL: [Self; 8] = [
        Self::Arabic,
        Self::German,
        Self::English,
        Self::French,
        Self::Hindi,
        Self::Russian,
        Self::Turkish,
        Self::Chinese,
    ];

    /// The code of the language in ISO 639-1.
    pub fn code(self) -> &'static str {
        match self {
            Self::Arabic => "ar",
            Self::German => "de",
            Self::English => "en",
            Self::French => "fr",
            Self::Hindi => "hi",
            Self::Russian => "ru",
            Self::Turkish => "tr",
            Self::Chinese => "zh",
        }
    }

    /// The choice of a person, or else the language of the system, such as "ar-EG" or "de_DE.UTF-8".
    /// A system in a language that the app does not have gets English.
    pub fn shown(choice: Option<Self>, system: &str) -> Self {
        let code = system.split(['-', '_', '.', '@']).next().unwrap_or("");
        let of_system = Self::ALL
            .into_iter()
            .find(|l| l.code().eq_ignore_ascii_case(code));
        choice.or(of_system).unwrap_or(Self::English)
    }

    pub fn reads_from_the_right(self) -> bool {
        self == Self::Arabic
    }
}

#[cfg(test)]
mod tests {
    use super::Language::{self, *};

    #[test]
    fn the_language_of_the_system_counts_until_a_person_picks_one() {
        for (system, expected) in [
            ("ar-EG", Arabic),
            ("de_DE.UTF-8", German),
            ("zh-Hans-CN", Chinese),
            ("TR", Turkish),
            ("sr_RS@latin", English),
            ("C", English),
            ("", English),
            ("fro", English),
        ] {
            assert_eq!(Language::shown(None, system), expected, "{system}");
            assert_eq!(Language::shown(Some(Hindi), system), Hindi);
        }
    }
}
