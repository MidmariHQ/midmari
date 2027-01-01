//! The catalogs of the languages, and a change of the language while the app runs.

mod common;

use common::{sample, walk};
use i_slint_backend_testing::{ElementQuery, mock_elapsed_time};
use midmari::{Controller, Outside, Routines, SettingsPanel, Stats, Theme, Words};
use midmari_adapters::settings::Appearance;
use midmari_core::language::Language;
use midmari_core::routine::presets;
use slint::{ComponentHandle, Model};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

const HOME: &str = env!("CARGO_MANIFEST_DIR");

/// The context and the English text of an entry, and its translations: one, or one for each plural form.
type Catalog = BTreeMap<(String, String), Vec<String>>;

/// Reads a catalog that has each text on one line, and the number of its plural forms.
fn catalog(code: &str) -> (Catalog, usize) {
    let path = format!("{HOME}/translations/{code}/LC_MESSAGES/midmari.po");
    let text = std::fs::read_to_string(&path).expect(&path);
    let forms = text.split("nplurals=").nth(1).expect("the plural forms");
    let forms = forms.split(';').next().and_then(|n| n.parse().ok());
    let mut all = Catalog::new();
    for entry in text.split("\n\n").skip(1) {
        let of = |word: &str| -> Vec<String> {
            let lines = entry.lines().filter_map(|l| l.strip_prefix(word));
            let texts = lines.filter_map(|l| l.split_once('"'));
            texts.map(|(_, l)| l.trim_end_matches('"').into()).collect()
        };
        let name = |word| of(word).swap_remove(0);
        let old = all.insert((name("msgctxt "), name("msgid ")), of("msgstr"));
        assert!(old.is_none(), "{code} has this twice: {entry}");
    }
    (all, forms.expect("a number"))
}

/// Every file of a folder that ends like this, with its name.
fn files(folder: &str, ending: &str) -> Vec<(String, String)> {
    let mut folders = vec![Path::new(HOME).join(folder)];
    let mut all = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("the folder") {
            let path = entry.expect("a file").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == ending) {
                let text = std::fs::read_to_string(&path).expect("a text");
                all.push((path.display().to_string(), text));
            }
        }
    }
    all
}

/// The English texts that the screens mark for translation, and whether each one has a plural.
fn marked() -> BTreeMap<String, bool> {
    let mut all = BTreeMap::new();
    for (_, file) in files("ui", "slint") {
        for call in file.split("@tr(\"").skip(1) {
            let (text, rest) = call.split_once('"').expect("the end of the text");
            all.insert(text.into(), rest.trim_start().starts_with('|'));
        }
    }
    all
}

/// The places for values, such as "{}" and "{0}".
fn places(text: &str) -> BTreeSet<&str> {
    let parts = text.split('{').skip(1);
    parts.filter_map(|p| p.split('}').next()).collect()
}

#[test]
fn every_language_has_every_text() {
    let marked = marked();
    let (first, _) = catalog("ar");
    for language in Language::ALL {
        if language == Language::English {
            continue;
        }
        let code = language.code();
        let (all, forms) = catalog(code);
        let odd: Vec<_> = first.keys().filter(|k| !all.contains_key(*k)).collect();
        assert!(odd.is_empty(), "{code} misses {odd:?}, which ar has");
        let odd: Vec<_> = all.keys().filter(|k| !first.contains_key(*k)).collect();
        assert!(odd.is_empty(), "ar misses {odd:?}, which {code} has");
        let texts: BTreeSet<_> = all.keys().map(|(_, text)| text).collect();
        let needed: BTreeSet<_> = marked.keys().collect();
        let missing: Vec<_> = needed.difference(&texts).collect();
        assert!(missing.is_empty(), "{code} misses {missing:?}");
        let unused: Vec<_> = texts.difference(&needed).collect();
        assert!(unused.is_empty(), "no screen has {unused:?} of {code}");
        for ((_, text), translated) in &all {
            let expected = if marked[text] { forms } else { 1 };
            assert_eq!(translated.len(), expected, "{code}: {text}");
            for t in translated {
                assert!(!t.is_empty(), "{code} misses: {text}");
                // A plural form such as "two minutes" can say its number in words.
                let same = places(t) == places(text);
                assert!(same || marked[text], "{code} loses a value: {t}");
            }
        }
    }
}

#[test]
fn a_choice_changes_the_language_while_the_app_runs() {
    i_slint_backend_testing::init_no_event_loop();
    let c = Controller::new(Outside::default()).expect("a window");
    let panel = c.window.global::<SettingsPanel>();
    let words = c.window.global::<Words>();
    c.window.invoke_open_settings();
    let pick = |n| {
        panel.set_language(n);
        panel.invoke_changed_by_hand();
        let turn_on = words.get_texts().iter().find(|e| e.english == "Turn on");
        (turn_on.expect("a text").shown, panel.get_notify_note())
    };
    let english = pick(0);
    assert_eq!(english.0, "Turn on");
    let mut seen = BTreeSet::from([english.0.clone()]);
    for (n, language) in (1..).zip(Language::ALL) {
        let (turn_on, note) = pick(n);
        let is_english = language == Language::English;
        assert_eq!(seen.insert(turn_on), !is_english, "{language:?}");
        assert_eq!(note == english.1, is_english, "{language:?}");
        let from_the_right = c.window.global::<Theme>().get_rtl();
        assert_eq!(from_the_right, language == Language::Arabic);
    }
    // The other settings stay, and System goes back to English here.
    c.set_settings(|s| s.theme = Appearance::Light);
    assert_eq!(pick(0), english);
    assert!(c.window.global::<Theme>().get_light());
}

/// The texts between quotes in code, without its comments.
fn quoted(code: &str) -> Vec<&str> {
    let lines = code.lines();
    let lines = lines.map(|l| l.split_once("// ").map_or(l, |(code, _)| code));
    lines
        .flat_map(|l| l.split('"').skip(1).step_by(2))
        .collect()
}

#[test]
fn rust_and_the_screens_hold_the_same_texts() {
    i_slint_backend_testing::init_no_event_loop();
    let c = Controller::new(Outside::default()).expect("a window");
    let words = c.window.global::<Words>();
    let mut held = BTreeSet::new();
    for entry in words.get_texts().iter().chain(words.get_names().iter()) {
        assert_eq!(entry.english, entry.shown, "one entry has two texts");
    }
    for entry in words.get_texts().iter() {
        assert!(held.insert(entry.english.to_string()), "{entry:?} is twice");
    }
    let mut used = BTreeSet::new();
    for (name, code) in files("src", "rs") {
        let code = code.split("#[cfg(test)]").next().expect("the code");
        // The macro itself is in this file.
        if name.ends_with("words.rs") {
            used.insert("{0}, {1}".to_string());
            continue;
        }
        for call in code.split("tr!(").skip(1) {
            let text = call.trim_start().strip_prefix('"').expect("a text");
            used.insert(text.split('"').next().expect("its end").into());
        }
    }
    let missing: Vec<_> = used.difference(&held).collect();
    assert!(missing.is_empty(), "words.slint misses {missing:?}");
    let unused: Vec<_> = held.difference(&used).collect();
    assert!(unused.is_empty(), "nothing uses {unused:?}");
}

/// Texts that are the same in every language: names, codes of languages, and the menu for the development.
const SAME: [&str; 22] = [
    "Midmari",
    "Midmari \\{SettingsPanel.version}",
    "© 2026 Mohamed Rekiba",
    "Deutsch",
    "English",
    "Français",
    "Türkçe",
    "Noto Kufi Arabic",
    "Noto Naskh Arabic",
    "Noto Sans Devanagari",
    "Noto Sans SC",
    "en",
    "hi",
    "zh",
    "Ubuntu Sans derivative Midmari",
    "Test",
    "Sample treadmill",
    "Real time",
    "10 times",
    "60 times",
    "Go to the next change",
    "Go to the finish",
];

/// The Chinese font holds the characters of the catalog only. `scripts/fonts.py` makes it again.
#[test]
fn the_chinese_font_has_every_character_of_the_catalog() {
    let font = include_str!("../ui/theme/NotoSansSC.txt");
    let catalog = include_str!("../translations/zh/LC_MESSAGES/midmari.po");
    let missing: BTreeSet<_> = (catalog.chars())
        .filter(|c| !c.is_whitespace() && !font.contains(*c))
        .collect();
    assert!(missing.is_empty(), "run scripts/fonts.py: {missing:?}");
}

/// The system asks for a permission in its own language, and takes the reason from these files.
#[test]
fn every_language_says_why_the_system_asks() {
    let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let list = std::fs::read_to_string(home.join("info.plist")).unwrap();
    let keys = list
        .split("<key>")
        .skip(1)
        .filter_map(|k| k.split('<').next());
    let keys: Vec<_> = keys.collect();
    assert!(!keys.is_empty());
    for language in Language::ALL {
        let code = match language {
            Language::Chinese => "zh-Hans",
            other => other.code(),
        };
        let file = home.join(format!("permissions/{code}.lproj/InfoPlist.strings"));
        let texts = std::fs::read_to_string(&file).unwrap_or_default();
        for key in &keys {
            assert!(
                texts.contains(&format!("\n{key} = \"")),
                "{}: {key}",
                file.display()
            );
        }
    }
}

/// The words of a text in Latin letters, because every language writes some names with them.
fn latin(text: &str) -> impl Iterator<Item = &str> {
    let is_latin = |c: char| c.is_alphabetic() && c < '\u{250}';
    text.split(move |c| !is_latin(c)).filter(|w| w.len() > 1)
}

#[test]
fn the_screens_mark_every_text() {
    let mut bare = Vec::new();
    for (name, code) in files("ui", "slint") {
        if name.ends_with("words.slint") {
            continue;
        }
        let marked = ["@tr(\"", "@image-url(\"", "from \"", "import \""];
        let marked = marked.iter().fold(code, |c, m| c.replace(m, "\"\u{1}"));
        for text in quoted(&marked) {
            // A drawing starts with M and a number.
            let mut signs = text.chars();
            let draws = signs.next() == Some('M') && signs.next().is_some_and(|c| c.is_numeric());
            let is_free = text.starts_with('\u{1}') || draws || SAME.contains(&text);
            if !is_free && latin(text).next().is_some() {
                bare.push(format!("{name}: {text}"));
            }
        }
    }
    assert!(bare.is_empty(), "{}", bare.join("\n"));
}

/// Texts wrap at other places in each language, and each row grows with its own.
#[test]
fn every_row_of_the_settings_holds_its_text() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(sample()).expect("the app starts");
    let window = &app.window;
    window
        .window()
        .set_size(slint::LogicalSize::new(360.0, 4000.0));
    window.show().expect("the window opens");
    window.invoke_open_settings();
    let mut wrong = Vec::new();
    for language in Language::ALL {
        app.set_settings(|s| {
            s.language = Some(language);
            s.slack = Some("Team".into());
            s.treadmills.add("1", "FS-9D00");
            s.calendar = Some(true);
        });
        mock_elapsed_time(Duration::from_secs(1));
        let mut seen = 0;
        for kind in ["AppAction", "Row"] {
            let rows = ElementQuery::from_root(window).match_inherits(kind);
            for row in rows.find_all() {
                let end = row.absolute_position().y + row.size().height - 7.0;
                let texts = row.query_descendants().match_inherits("Label");
                for text in texts.find_all() {
                    seen += 1;
                    if text.absolute_position().y + text.size().height > end {
                        let text = text.accessible_label().unwrap_or_default();
                        wrong.push(format!("{}: {text}", language.code()));
                    }
                }
            }
        }
        assert!(seen > 50, "only {seen} texts");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The card beside the steps is narrow, and a fact takes a second line there.
#[test]
fn the_card_of_a_routine_holds_its_facts() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(sample()).expect("the app starts");
    let window = &app.window;
    window.show().expect("the window opens");
    let routines = window.global::<Routines>();
    app.visit(2);
    let walk = presets().into_iter().find(|r| r.name == "Interval walk");
    routines.invoke_open(walk.expect("a preset").id.into());
    // The longest facts: hours of focus, and kilometers on the treadmill.
    routines.invoke_enter_rounds("40".into());
    let mut wrong = Vec::new();
    let mut wrapped = 0;
    for (width, height) in [(1080.0, 760.0), (420.0, 760.0)] {
        window
            .window()
            .set_size(slint::LogicalSize::new(width, height));
        for language in Language::ALL {
            app.set_settings(|s| s.language = Some(language));
            mock_elapsed_time(Duration::from_secs(1));
            let cards: Vec<_> = ElementQuery::from_root(window)
                .match_inherits("Summary")
                .find_all();
            assert_eq!(cards.len(), 1, "one card at {width} by {height}");
            let card = &cards[0];
            let end = card.absolute_position().y + card.size().height;
            let texts = card.query_descendants().match_inherits("Label").find_all();
            assert_eq!(texts.len(), 4, "the time, and three facts");
            let line = texts[1].size().height;
            for text in &texts {
                if text.absolute_position().y + text.size().height > end {
                    let text = text.accessible_label().unwrap_or_default();
                    wrong.push(format!("{}: {text}", language.code()));
                }
            }
            wrapped += texts[2..]
                .iter()
                .filter(|t| t.size().height > line * 1.5)
                .count();
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(wrapped > 0, "no fact took a second line");
}

/// On a small phone, each card of My day holds its words, and the numbers stand on one line.
#[test]
fn the_numbers_of_a_day_hold_their_words() {
    i_slint_backend_testing::init_no_event_loop();
    // A day without plans has no question, which takes the place of the cards.
    let day = Outside {
        plans: Vec::new(),
        ..sample()
    };
    let app = Controller::new(day).expect("the app starts");
    let window = &app.window;
    window
        .window()
        .set_size(slint::LogicalSize::new(360.0, 780.0));
    window.show().expect("the window opens");
    app.visit(3);
    let stats = window.global::<Stats>();
    stats.invoke_new_goal();
    stats.invoke_set_goal_measure(0);
    stats.invoke_set_goal_period(0);
    stats.invoke_set_goal_category(0);
    stats.invoke_put_goal();
    app.visit(1);
    let mut wrong = Vec::new();
    for language in Language::ALL {
        app.set_settings(|s| {
            s.language = Some(language);
            s.calendar = Some(false);
        });
        mock_elapsed_time(Duration::from_secs(1));
        let cards = ElementQuery::from_root(window).match_inherits("Number");
        let cards: Vec<_> = cards.find_all();
        assert!(cards.len() > 1, "only {} cards", cards.len());
        let mut lines = BTreeSet::new();
        for card in &cards {
            let end = card.absolute_position().y + card.size().height;
            let texts = card.query_descendants().match_inherits("Label").find_all();
            let mut last = card.absolute_position().y;
            for text in &texts {
                let y = text.absolute_position().y;
                if y + 0.5 < last || y + text.size().height > end {
                    wrong.push(format!("{}: a text of a card", language.code()));
                }
                last = y + text.size().height;
            }
            lines.insert(texts[1].absolute_position().y.round() as i32);
        }
        if lines.len() > 1 {
            wrong.push(format!(
                "{}: the numbers stand at {lines:?}",
                language.code()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The names in the sample, the languages, and the author.
const TYPED: &str = "Design review Client call Report Book Notes Our garden Gong Team Family FS \
    Runner Deutsch English Français Türkçe Mohamed Rekiba";

/// The logo of Slint, which its license asks for. Slint draws it with these texts, in no other language.
fn is_logo_of_slint(text: &str) -> bool {
    text == "#MadeWithSlint"
        || (text.starts_with("Version ") && text.ends_with("\nhttps://slint.dev/"))
}

/// The texts that are not in the language. A word on the screen has to come from the catalog, or from a person.
fn strange(language: Language) -> BTreeSet<String> {
    i_slint_backend_testing::init_no_event_loop();
    let code = language.code();
    let (all, _) = catalog(code);
    let known = all.values().flatten().flat_map(|t| latin(t));
    let known: BTreeSet<&str> = known.chain(latin(TYPED)).collect();
    // The app starts in English, so a text that stays from before shows up too.
    let app = Controller::new(sample()).expect("the app starts");
    app.set_settings(|s| s.language = Some(language));
    let mut seen = 0;
    let mut wrong = BTreeSet::new();
    let sizes = [(420.0, 760.0), (1080.0, 680.0), (300.0, 104.0)];
    walk(&app, &sizes, |place| {
        let elements = ElementQuery::from_root(&app.window).match_descendants();
        for element in elements.find_all() {
            let texts = [
                element.accessible_label(),
                element.accessible_value(),
                element.accessible_description(),
                element.accessible_placeholder_text(),
            ];
            for text in texts.into_iter().flatten() {
                seen += 1;
                if !is_logo_of_slint(&text) && latin(&text).any(|w| !known.contains(w)) {
                    wrong.insert(format!("{code}, {place}: {text}"));
                }
            }
        }
    });
    assert!(seen > 1000, "{code}: the walk saw only {seen} texts");
    wrong
}

#[test]
fn every_screen_is_in_every_language() {
    let others = Language::ALL
        .into_iter()
        .filter(|l| *l != Language::English);
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let all: Vec<_> = others.map(|l| scope.spawn(move || strange(l))).collect();
        let all = all.into_iter();
        all.flat_map(|one| one.join().expect("the walk ends"))
            .collect()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
