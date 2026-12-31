# Third-party parts

The [license of Midmari](LICENSE) covers its code and the pictures of its scenes. Others made these parts, and each has its own license:

| Part | Where | License |
|---|---|---|
| Slint, which draws the app | A library, from crates.io | [Royalty-free license 2.0](https://github.com/slint-ui/slint/blob/v1.19.1/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md). Slint also offers the GPL 3 and a paid license |
| Ubuntu Sans, the font for Latin and Cyrillic letters and for the numbers. The app has it without the condensed width, so its license asks for the name "Ubuntu Sans derivative Midmari" | `crates/app/ui/theme/UbuntuSans.ttf` | [Ubuntu Font Licence 1.0](crates/app/ui/theme/UbuntuSans-UFL.txt) |
| Noto Kufi Arabic, the font for Arabic titles | `crates/app/ui/theme/NotoKufiArabic.ttf` | [SIL Open Font License 1.1](crates/app/ui/theme/NotoKufiArabic-OFL.txt) |
| Noto Naskh Arabic, the font for other Arabic text, with the Latin letters and digits of Noto Sans Arabic | `crates/app/ui/theme/NotoNaskhArabic.ttf` | [SIL Open Font License 1.1](crates/app/ui/theme/NotoNaskhArabic-OFL.txt) |
| Noto Sans Devanagari, the font for Hindi | `crates/app/ui/theme/NotoSansDevanagari.ttf` | [SIL Open Font License 1.1](crates/app/ui/theme/NotoSansDevanagari-OFL.txt) |
| Noto Sans SC, the font for Chinese, with the characters that the app needs | `crates/app/ui/theme/NotoSansSC.ttf` | [SIL Open Font License 1.1](crates/app/ui/theme/NotoSansSC-OFL.txt) |
| The sound of the scene Rainy room, cut to one round | `crates/adapters/sounds/rainy-room.mp3` | Source and license not confirmed |
| The sound of the scene Snowy blossoms, cut to one round | `crates/adapters/sounds/snowy-blossoms.mp3` | Source and license not confirmed |
| "Birds singing in and leaves rustling with the wind" by freesound_community, the sound of the scene Autumn forest, cut to one round | `crates/adapters/sounds/autumn-forest.mp3` | [Pixabay Content License](https://pixabay.com/service/license-summary/), from [its page](https://pixabay.com/sound-effects/nature-birds-singing-in-and-leaves-rustling-with-the-wind-14557/). Do not share the file on its own |
| "River Night (Mono)" by PeterLin07, the sound of the scene Lantern night, cut to one round | `crates/adapters/sounds/lantern-night.mp3` | [Pixabay Content License](https://pixabay.com/service/license-summary/), from [its page](https://pixabay.com/sound-effects/nature-river-night-mono-613203/). Do not share the file on its own |
| "Sonido Ambiente Desierto" by EstudioCoati, the sound of the scene Desert stars, cut to one round | `crates/adapters/sounds/desert-stars.mp3` | [Pixabay Content License](https://pixabay.com/service/license-summary/), from [its page](https://pixabay.com/sound-effects/nature-sonido-ambiente-desierto-ambience-sound-desert-217122/). Do not share the file on its own |
| "Inside Old Train" by kokoreli777, the sound of the scene Night train, cut to one round | `crates/adapters/sounds/night-train.mp3` | [Pixabay Content License](https://pixabay.com/service/license-summary/), from [its page](https://pixabay.com/sound-effects/film-special-effects-inside-old-train-169418/). Do not share the file on its own |
| The sound of the scene Under the sea, cut to one round | `crates/adapters/sounds/under-the-sea.mp3` | Source and license not confirmed |
| The sound of the scene Quiet beach, cut to one round | `crates/adapters/sounds/beach.mp3` | Source and license not confirmed |
| "Howling polar wind" by TanwerAman, the sound of the scene Northern lights, cut to one round | `crates/adapters/sounds/northern-lights.mp3` | [Pixabay Content License](https://pixabay.com/service/license-summary/), from [its page](https://pixabay.com/sound-effects/nature-howling-polar-wind-445023/). Do not share the file on its own |
| "Background Nasheed 6" by [I_read_quran](https://pixabay.com/users/i_read_quran-47661823/), the song of the Ramadan scene, cut to one round | `crates/adapters/sounds/ramadan-night.mp3` | [Pixabay Content License](https://pixabay.com/service/license-summary/), from [its page](https://pixabay.com/sound-effects/musical-background-nasheed-6-504317/). Do not share the file on its own |
| Symphonia, which reads sound files | A library, from crates.io | [MPL 2.0](https://www.mozilla.org/MPL/2.0/), with its source on [GitHub](https://github.com/pdeljanov/Symphonia) |
| The [runtime of AppImage](https://github.com/AppImage/type2-runtime), which opens the file | In the AppImage only. `cargo-bundle` downloads it | MIT, with parts under their own licenses |

The app comes with the license text of every library: see [Release](docs/release.md#the-licenses). The libraries are in `Cargo.lock`. `deny.toml` lists the licenses that they may have, and `make check` refuses any other.

## What these licenses require

- **Slint:** an app that other people use shows the logo of Slint on a page about the app, or its badge on a public page. Midmari does both: the logo is on the About page of the settings, and the badge is in the README.
- **The recordings:** nobody may share one of the files on its own. An app may hold them, and the repository stays private.
- **Symphonia:** the list of licenses in the app says where its source is. Changes to its files must be published, so the app uses them unchanged.
