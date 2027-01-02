# Release

How a version of Midmari gets to other computers.

## What a release has

A release is on the page of the public repository, [MidmariHQ/packages](https://github.com/MidmariHQ/packages/releases), because nobody outside can download from this one. It has a text that says what is new, and the files for each system.

For Macs with an Apple chip, it has one `.dmg`. A person opens the file and drags the app into the Applications folder. Homebrew installs the same file, and the `.AppImage` on Linux:

```sh
brew install --cask midmarihq/tap/midmari
```

For Linux, it has four files, each for Intel and for ARM:

| File | For | Needs |
|---|---|---|
| `.deb` | Debian and Ubuntu | Debian 12, Ubuntu 22.04, or newer |
| `.rpm` | Fedora and openSUSE | glibc 2.35 or newer |
| `.pkg.tar.zst` | Arch Linux and systems based on it | A system that is up to date |
| `.AppImage` | Other Linux systems, or use without an installation | glibc 2.35 or newer, and the usual desktop libraries |

Three repositories have the same packages, for APT, DNF, and Zypper. With one of them, Midmari updates with the rest of the system. The [install page](https://github.com/MidmariHQ/packages#install) has the commands. [Decision 0032](adr/0032-downloads-on-pages.md) says why Arch has none.

A package brings the libraries that it needs from the system. An AppImage uses the ones that are there, as every desktop has them.

For Windows 11, it has one installer. It installs for one person, without an administrator, and puts the app in the Start menu. Its last page has a checkbox for a shortcut on the desktop. A person who removed the shortcut does not get it back with an update. A newer installer replaces the app and keeps the history. When Midmari runs, the installer asks the person to quit it first. An uninstall also keeps the history, the settings, and the tokens: "Delete everything" in the app removes them.

`SHA256SUMS` has the checksum of each file.

The names of the files have no version, such as `Midmari-macos-arm64.dmg`. So `https://apps.midmari.rekiba.me/` and the name always give the newest file, and the website links to it. `newest.json` beside them has the version and the size of each file.

## Make a release

1. Write what is new for the people who use the app in [What's new](whats-new.md), under the number of the version. Merge it to `main`.
2. Merge the pull request of release-please. It sets the version and writes `CHANGELOG.md`, which is for this repository only.
3. The workflow `Release` builds the files and puts them in a draft of the public repository. The draft becomes public when the files for Windows and Linux are there.
4. The workflow writes the new version and its checksums into `Casks/midmari.rb` of [MidmariHQ/homebrew-tap](https://github.com/MidmariHQ/homebrew-tap), with `scripts/cask.sh`. A trial leaves the cask as it is.
5. The new release starts the workflow `Downloads` of `packages`. It puts the files on `apps.midmari.rekiba.me`, with the signed Linux repositories from the two newest releases. A new text of a release starts it too.

   GitHub Pages ignores new files for a commit that was online before, and still reports success. So `Release` gives the tag of each version a commit of its own, and `Downloads` fails when the files are not online after 12 minutes. This happens when a file for a Mac comes later. Merge any change to `main` of `packages`, and start `Downloads` there by hand.

The same merge starts the workflow `Stores`, which [sends the apps to the App Store](#send-the-app-to-the-app-store).

The file for a Mac also goes to Apple for a check. When Apple does not answer within 15 minutes, or has not set up the account for these checks, the file goes out with its signature only, and the run shows a warning. macOS then stops the first start of a file from the website, and the help page says how to go on. Homebrew and the install command open the app without this step. When Apple finds a problem in the app, the job `mac` fails, and the rest of the release goes out without the file. The text of the release then says that the download for a Mac comes soon.

The job `publish` stops when the version has no text, or when the variable `PUBLIC_REPOSITORY` is empty. Correct it, and run the failed jobs again on GitHub within a day. The builds stay.

**Try it first.** Start the workflow `Release` by hand on `main`. It builds the same files and leaves a draft with the name `trial-` and a number. Only people who can write to the public repository see it. Delete it after the check.

`make installer` builds the same file on your own Mac, `make package` the Linux files on your own Linux, and `make windows` the installer for Windows.

## The licenses

Most libraries ask for their license text beside the app. `make installer`, `make package`, and `make windows` write one list with all of them, with the licenses of Midmari, Slint, the fonts, and the recordings. It is `LICENSES.txt` in the app and in the package, and `Licenses.txt` beside the app in `Midmari.dmg` and on Windows.

`scripts/licenses.sh` writes the list. cargo-about takes the text from the package of each library, and gives the address of its source, which the license of Symphonia requires. Some packages have no text, or a text without the name of the author, so `assets/notices.txt` holds it.

`make check` writes the list too, for every system. It stops when a library has no text:

1. Open the address that it names, at the version in `Cargo.lock`.
2. Copy the license, with the names of the authors, to `assets/notices.txt`, under a line with that address.

After a new version of a library in `assets/notices.txt`, compare its text with the source. The check does not see a change there.

## Sign the app for a Mac

macOS opens a downloaded app without a question only when its maker signed it and Apple checked it. `Release` does both. To do the same on your own Mac, put the keys in `secrets/ios`, as [GitHub](github.md#the-keys-for-apple) says, and run:

```sh
scripts/with-apple-keys.sh make installer
```

`scripts/with-apple-keys.sh` puts the keys into a keychain of its own, runs the command, and takes them away again. `make installer` then signs the app, sends the file to Apple, and adds the answer to it. It waits for 15 minutes at most, and shows the reason when Apple does not accept the file. Without the keys, the app has a signature that only your own computer trusts.

## Send the app to the App Store

The iPhone app and the Mac app are one app in App Store Connect, with the ID `com.midmari.app`. [Decision 0033](adr/0033-app-stores.md) says why.

| Command | What it builds |
|---|---|
| `make store-iphone` | `target/ios/store/Midmari.ipa` |
| `make store-mac` | `target/release/bundle/store/Midmari.pkg` |

Both let Apple check the file, and send nothing.

The workflow `Stores` sends them. `Release` starts it with `draft` for each new version, for the iPhone and the Mac. You can also start it by hand on `main`, for one app or for both:

| `send` | What it does |
|---|---|
| `check` | Builds the app, and lets Apple check the file. It sends nothing |
| `draft` | Sends the build to TestFlight, and waits for Apple to work on it. Then it makes the version of `Cargo.toml` in App Store Connect, or takes the open draft, and puts the build and the text about what is new into it |
| `review` | Does the same with a new build, and sends the version to the review |

1. Merge the pull request of release-please. The builds go to TestFlight, and the versions are ready in App Store Connect.
2. Install the builds from TestFlight, and test them.
3. Send the versions to the review: in App Store Connect with the same builds, or with `review` in `Stores`.
4. Release them in App Store Connect after the review.

Nobody gets the app before step 4, except your testers in TestFlight. Apple copies the texts and the pictures of the page from the version before.

The workflow stops before the builds when a version waits for the review or for its release. When one of the two builds fails, run the failed jobs again on GitHub. Both versions then get their builds.

To do the same without GitHub, give the build a number, and use it twice:

```sh
export MIDMARI_BUILD=$(date -u +%Y%m%d%H%M)
make store-iphone WHAT=upload
scripts/store_version.py draft iphone "$MIDMARI_BUILD"
```

`scripts/store_version.py review iphone "$MIDMARI_BUILD"` also sends a build that is already in the version to the review. For the Mac, write `store-mac` and `mac`.

The app from the Mac App Store runs in a sandbox. `assets/store.plist` lists what it may use, and a feature that needs more of the system needs a line there. Its data is in `~/Library/Containers/com.midmari.app`, apart from the data of the download.

`assets/PrivacyInfo.xcprivacy` tells Apple which parts of the system the app calls, and why. Apple refuses a build that calls a part without its reason, and its mail names the part.

## The page in the App Store

`assets/store` has one file for each language. It holds the name, the subtitle, the promo text, the keywords, and the description, and also the captions and the sample data of the pictures. Apple limits the name and the subtitle to 30 characters, the promo text to 170, the description to 4,000, and the keywords to 100 bytes. One Arabic or Russian letter takes two bytes, and one Hindi or Chinese letter three.

`new` holds what is new, in at most 4,000 characters. `other` is the text for a version with small changes. For a bigger one, add its own text under its number before the release: `"new": { "0.3.0": "…", "other": "…" }`. Apple takes no such text for the first version of an app, and asks for it in each later one.

`node scripts/store-pictures.mjs folder` makes the pictures for each language: seven for an iPhone, of 1320 by 2868 pixels, and seven for a Mac, of 2880 by 1800. Each shows the real app, with the day of a person who uses it. For the iPhone it also makes `header.png`, of 5244 by 2950, with five of these screens in front of Lantern night. The store shows it at the head of the page and in the search results, from iOS 27 on, and cuts its edges. The Mac page has no such picture. Add `phone` or `mac`, and then languages, to make a part of them. The script needs Node.js 22, Chrome, and the simulator of an iPhone 16 Pro Max. For a Mac, it opens windows on your screen, so leave the computer alone for these minutes.

When a screen of the app changes, make the pictures again and look at each one. The texts do not name the routines that come with the app.

## Check a release on macOS

Use a Mac, or a new user on a Mac, that never had Midmari:

1. Download the file from the release page with a browser, because macOS checks only downloaded files.
2. Drag the app into the Applications folder, and open it. The welcome screen opens.
3. Start a routine. macOS asks for the permission for notifications.
4. Pause a video in another app, and start a routine with a scene that sounds. macOS asks for the permission to record the sound of the system. The scene sounds, goes quiet while the video plays, and comes back after it.
5. In Settings, turn on "Open at login", and set a shortcut. Log out and in again.
6. Press the shortcut in another app. The session starts.

## Check a release on Windows

Use a Windows 11 that never had Midmari:

1. Download the file from the release page with a browser. Windows warns about an unknown publisher, because the installer has no certificate. Choose "More info", and then "Run anyway".
2. The installer needs no administrator. At the end, it opens the app and adds a shortcut to the desktop. Midmari is in the Start menu, under "All".
3. Start a routine, and close the window. The tray icon stays, and a click on it opens the window.
4. Let a step end while the window is closed. A notification shows, and a click on it opens the window.
5. In Settings, turn on "Open at login", and set a shortcut. Restart the computer.
6. Install it again. The history is still there.
7. Uninstall it in the settings of Windows. The app leaves the Start menu and the desktop, and nothing opens at login.

## Check a release on Linux

Use a computer that never had Midmari. Do it once on KDE, which shows tray icons, and once on GNOME, which needs an extension for them:

1. Install the package: `sudo apt install ./Midmari-*.deb`, `sudo dnf install ./Midmari-*.rpm` on Fedora, or `sudo pacman -U ./Midmari-*.pkg.tar.zst` on Arch. The app is in the app menu, with its icon. Make the AppImage executable with `chmod +x`, and open it.
2. Open the app, start a routine, and close the window. With a tray icon, the session goes on. Without one, the app ends.
3. With a tray icon, open the app again from the app menu. The same session shows.
4. Let a step end while another app is in front. A notification shows, and a click on it opens the window.
5. Leave the computer alone during a session. The screen stays on.
6. Let the computer sleep during a session. After it wakes, the app asks whether to resume.
7. Change the desktop from dark to light. The app follows.
8. In Settings, turn on "Open at login". Log out and in again. The app opens, and on KDE its tray icon shows.
9. Install the version before this one from the repository. Update the system. It installs this version.
10. On X11, set a shortcut, and press it in another app.
