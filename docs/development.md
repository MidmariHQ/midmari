# Development

The tools that a build of Midmari needs, for each system.

## Every system

| Tool | Version | What it does |
|---|---|---|
| [Rust](https://rustup.rs) | 1.101 or newer | Builds the app |
| [pre-commit](https://pre-commit.com/#install) | 4 or newer | Runs the checks before each commit |

`make run` needs only Rust and the row of your system below. It opens the app without a package. macOS gives notifications only to a packaged app: on a Mac, `make app` builds `Midmari.app` and opens it. It needs the tools of `make setup`. Quit a running Midmari first, or macOS shows that one again.

To check a change, install pre-commit and run this once:

```sh
make setup
```

It installs `cargo-deny`, `cargo-about`, and `cargo-bundle` in the versions that the `Makefile` names, and turns on the checks. Then `make check` runs all of them.

## Each system

| You build for | You build on | Install | Command |
|---|---|---|---|
| macOS | A Mac | The Xcode command line tools: `xcode-select --install` | `make bundle` |
| Linux: packages and AppImage | Debian or Ubuntu | The system libraries: `scripts/libraries.sh` | `make package` |
| Windows | Windows, a Mac, or Linux | See [Windows](#windows) | `make windows` |
| Android | A Mac or Linux | See [Android](#android) | `make android` |
| iPhone | A Mac | See [iPhone](#iphone) | `make ios` |

For another Linux, see the [list of Slint](https://github.com/slint-ui/slint/blob/v1.19.1/docs/building.md#linux), and add the ALSA and D-Bus libraries.

## Windows

| Tool | You build on | How to get it |
|---|---|---|
| [NSIS](https://nsis.sourceforge.io) 3.13 | All | `choco install nsis` on Windows, `brew install makensis` on a Mac |
| `cargo-about` 0.9.3 | All | `make setup`, or `cargo install cargo-about --version 0.9.3 --locked --features cli` |
| Visual Studio Build Tools | Windows | With the workload for C++ on the desktop. Run the script in Git Bash |
| `cargo-xwin` 0.25 | A Mac or Linux | `cargo install cargo-xwin --version 0.25.0 --locked`. It loads the libraries of Microsoft, and asks for their license |
| LLVM | A Mac or Linux | `brew install llvm` on a Mac |
| Rust target | All | `rustup target add x86_64-pc-windows-msvc` |

The icon is `design/icon/icon.svg`, and `node design/build.mjs` copies it to `assets/icon.svg`. `assets/icon.ico`, `assets/icon.png`, and `assets/installer.bmp` are drawn from it. After a change of the icon, draw them again. The icons of the phones are drawn from it too: `icon.png` in both folders of `ios` has a full square without round corners, and Android has `icon_front.xml`, `icon_back.xml`, and `icon_mono.xml`. The sizes of 16 to 32 pixels in `icon.ico` have a simpler drawing, `design/icon/icon-small.svg`, with larger eyes and a thicker ring.

## Android

| Tool | Version | How to get it |
|---|---|---|
| JDK | 17 | From your package manager |
| [Gradle](https://gradle.org/install/) | 9 | From your package manager |
| Android SDK | Platform 36 | `sdkmanager 'platforms;android-36' 'platform-tools'` |
| Android NDK | 30 or newer | `sdkmanager 'ndk;30.0.16248370'` |
| `cargo-ndk` | 4 | `cargo install cargo-ndk --locked` |
| Rust target | | `rustup target add aarch64-linux-android` |

`sdkmanager` comes with [Android Studio](https://developer.android.com/studio), or with its command line tools alone.

The script looks for the SDK in its usual place. `ANDROID_HOME`, `ANDROID_NDK_HOME`, and `JAVA_HOME` name other places.

To open the app on a phone, turn on USB debugging in its developer options, connect it, and run `make phone`.

## iPhone

| Tool | Version | How to get it |
|---|---|---|
| [Xcode](https://developer.apple.com/xcode/) | 27 | From the App Store |
| [XcodeGen](https://github.com/yonaskolb/XcodeGen) | 2.49 | `brew install xcodegen` |
| Rust target | | `rustup target add aarch64-apple-ios` |

To open the app on a phone:

1. Add your Apple account to Xcode, under Settings, Accounts. A free account is enough for tests, and its builds expire after 7 days.
2. Connect the phone, and trust the Mac on it.
3. Turn on Developer Mode on the phone, under Settings, Privacy & Security. The phone restarts.
4. Run `make iphone`. The first time, allow your own certificate on the phone, under Settings, General, VPN & Device Management.

The build asks Apple for what is missing: it can make a certificate and a profile in your team, and it adds the phone to the team. When more than one team can sign on your Mac, the script stops. Then name yours in `MIDMARI_APPLE_TEAM`.

## Commands

`make` alone lists every command. To make a file for other computers, see [Release](release.md).

## Database

The routines, the plan, and the history are in one SQLite file, `midmari.db`. `sqlite3` 3.38 or newer reads it. Quit Midmari first, so nothing writes to the file while you work on it.

| System | Folder of the database | Get `sqlite3` |
|---|---|---|
| macOS | `~/Library/Application Support/Midmari` | It comes with macOS. An older macOS needs `brew install sqlite` |
| Linux | `~/.local/share/midmari`, or `midmari` in `XDG_DATA_HOME` | `sudo apt install sqlite3`, or the package of your system |
| Windows | `%LOCALAPPDATA%\Midmari` | `winget install SQLite.SQLite` |
| Android | `files`, in the private folder of the app | On your computer |
| iPhone | `Library/Application Support/Midmari`, in the private folder of the app | On your Mac |

On a computer, go to the folder.

macOS:

```sh
cd ~/Library/Application\ Support/Midmari
```

Linux:

```sh
cd "${XDG_DATA_HOME:-$HOME/.local/share}/midmari"
```

Windows, in PowerShell:

```powershell
cd $env:LOCALAPPDATA\Midmari
```

On a phone, copy the folder to your computer first, as [below](#database-of-a-phone).

### Check, back up, and convert

These commands are the same on every system. The first says `ok`, the second says the version of the tables, and the third makes the backup:

```sh
sqlite3 midmari.db "PRAGMA integrity_check;"
sqlite3 midmari.db "PRAGMA user_version;"
sqlite3 midmari.db ".backup midmari-backup.db"
```

`.backup` also takes the changes that are still in `midmari.db-wal`, and a plain copy of `midmari.db` misses them. The pictures and sounds that a person adds are files beside the database, and `settings.toml` holds the settings. Copy those too for a full backup. On Linux, the settings are in `~/.config/midmari`.

The version is the number of steps in `STEPS`, in `crates/adapters/src/storage.rs`. Midmari brings a database with a lower number up to date when it opens it. It does not open one with a higher number, and Stats says that the history could not be read.

A database that has the tables of version 1 and another number needs only the right number. Compare its tables first, from the folder of the repository, with the path of your backup. On Windows, use Git Bash:

```sh
diff <(sqlite3 midmari-backup.db .schema) \
     <(sqlite3 :memory: ".read crates/adapters/migrations/01-tables.sql" .schema)
```

When it shows no difference in a table or a column, set the number in the folder of the database:

```sh
sqlite3 midmari.db "PRAGMA user_version = 1;"
```

When a table or a column differs, do not set the number: Midmari would then fail on the first record that it reads or saves.

To go back, quit Midmari and restore the backup:

```sh
sqlite3 midmari.db ".restore midmari-backup.db"
```

### Database of a phone

These commands are for a terminal on macOS or Linux, or for Git Bash on Windows.

Android opens the private folder of a test build only, which is the one of `make android`. Close Midmari, connect the phone, and copy the folder to your computer:

```sh
adb shell am force-stop com.midmari.app
adb exec-out run-as com.midmari.app tar c files | tar x
cd files
```

To put a changed database back:

```sh
sqlite3 midmari.db "PRAGMA wal_checkpoint(TRUNCATE);"
adb push midmari.db /data/local/tmp/midmari.db
adb shell run-as com.midmari.app rm -f files/midmari.db-wal files/midmari.db-shm
adb shell run-as com.midmari.app cp /data/local/tmp/midmari.db files/midmari.db
adb shell rm /data/local/tmp/midmari.db
```

An iPhone opens the private folder of a build that you signed yourself. Close Midmari, connect the phone, and give its name from `xcrun devicectl list devices`:

```sh
xcrun devicectl device copy from --device "<name>" \
  --domain-type appDataContainer --domain-identifier com.midmari.app.test \
  --source "Library/Application Support/Midmari" --destination midmari-phone
```

To put the changed folder back:

```sh
sqlite3 midmari-phone/midmari.db "PRAGMA wal_checkpoint(TRUNCATE);"
xcrun devicectl device copy to --device "<name>" --remove-existing-content true \
  --domain-type appDataContainer --domain-identifier com.midmari.app.test \
  --source midmari-phone --destination "Library/Application Support/Midmari"
```

An app from a store does not open its folder to a computer. There, use "Export" in the settings of the app, under Data.

## Texts and languages

To add or change a text:

1. Write the English text in a `.slint` file, inside `@tr("…")`. For a text in Rust, write `tr!("…")`, and add the same text to `texts` in `crates/app/ui/words.slint`. A new name that comes with the app goes to `names`.
2. Add the same text to each `crates/app/translations/<language>/LC_MESSAGES/midmari.po`. `msgctxt` is the name of the component that holds the text.
3. Run `cargo test -p midmari --test languages`. It names each text that is missing. The same test runs before each commit.

Give a value a place in the sentence, such as `@tr("{} has its own scene.", name)`. For a number, write both forms: `@tr("{n} minute" | "{n} minutes" % n)`. Rust gets such a text from a function in `Words`. The header of a catalog says how many forms its language has.

`scripts/fonts.py` makes the Noto fonts of the app from the original files.

A new Chinese character also goes into the font of the app. A test names the missing ones. Get [Noto Sans SC](https://fonts.google.com/noto/specimen/Noto+Sans+SC), and run `scripts/fonts.py` with its file.

In each language, a term is the one that most apps for timers, fitness, and planning use. Read their pages in the store of that country before you choose a new one. In Arabic, a step is "فترة", and a text about the belt names the machine, "جهاز المشي".

Arabic texts are in Modern Standard Arabic, without words of a dialect. A noun after a value changes with its number, so a text with a value uses a plural, or puts the value in brackets.

An Arabic text that starts with a Latin word or a value starts with the invisible sign U+200F. Without it, the sentence takes its direction from that word.

Arabic reads from the right, so a screen uses these parts of `components/base.slint` and `theme.slint`:

- `Line` in place of `HorizontalLayout`. Words that wrap need a `GridLayout` that sets `col` from `Theme.rtl`, because Slint cannot tell the height of a `Line` from its width.
- `Label` in place of `Text`, and `FitLabel` for a short name in a fixed room.
- `Theme.side(x, width, all)` for a place that counts from the start of the line.
