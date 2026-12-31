# 0024: The languages are built into the app, and Slint picks the texts

## Status

accepted

## Decision

Every text that a person sees stands in a `.slint` file, inside `@tr`. Each language has one catalog, and the build puts all of them into the app. Rust holds the English text in `tr!`, and finds it in the language of now in the lists of one Slint global, `Words`. Numbers with a word come from its functions. The language is the one of the system when the app has it, and English if not. A choice in the settings replaces it.

## Why

Slint changes the texts on the screen by itself when the language changes, and it knows the plural forms. One way for all texts means one catalog and one test. A second library for the texts of Rust would need a second catalog, and its own rules for plurals.

The catalogs are gettext files, because translators and their tools know them.

`core` returns meanings, such as a kind of step or a number of minutes, and never a sentence. A sentence is never put together from parts, because languages order their words in different ways.

## Cost

- Rust can only ask for a text on the UI thread. Without a window it gets the English one.
- A text of Rust stands in two places: in `tr!` and in `Words`. A test fails when they differ.
- After a change of the language, Rust writes its texts again on every screen.
- A new text needs a translation in every language, in the same change. A test fails without it.
- The catalogs and the fonts make the app larger.
- The questions of the system, such as the one for Bluetooth, follow the language of the system and not the choice in the app.

## Where

- [Architecture](../architecture.md#languages)
- [Features](../features.md#settings)
- `crates/core/src/language.rs`
- `crates/app/src/words.rs`
- `crates/app/ui/words.slint`
- `crates/app/translations/`
- `crates/adapters/src/phrases.rs`
- `assets/permissions/`
- `crates/app/tests/languages.rs`
