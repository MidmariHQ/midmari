# Architecture

Midmari is one app in three crates. The rules sit in the center and know nothing about the screen, the database, or the operating system.

## Modules

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="diagrams/modules-dark.svg">
  <img alt="Container diagram for Midmari" src="diagrams/modules.svg">
</picture>

| Crate | Holds | Never holds |
|---|---|---|
| `core` | Routines, sessions, planning, goals, and the ports | Slint, SQL, files, network, threads, clocks |
| `adapters` | Database, sound, notifications, calendars, Slack, treadmill, secrets | Rules of the product, UI |
| `app` | Slint screens, view models, controller, start of the app | Rules of the product, SQL |

`app` depends on `adapters` and `core`. `adapters` depends on `core`. `core` depends on neither. Cargo enforces this, because a crate cannot use what it does not list.

```
crates/
  core/src/
    routine.rs        steps, rounds, presets
    scene.rs          the scenes of the app, and those that a person adds
    sound.rs          the sounds that a person adds, and what plays for a deleted one
    edit.rs           the limits and the changes of a routine
    session.rs        the state machine
    belt/             when the belt may move, and a treadmill without hardware for tests
    treadmills.rs     the treadmills of a person, and which one is the default
    planner.rs        free time, suggestions, conflicts
    repeat.rs         planned routines that come again
    task.rs           tasks, and the time that they got
    status.rs         the Slack status, and the one that comes back
    history.rs        totals, goals, streaks
    language.rs       the languages, and which one a person sees
    shortcut.rs       which keys can start and pause from any app
  adapters/
    migrations/       the tables of the database
    sounds/           the recordings of the scenes
    src/
      storage.rs      the database, in one worker
      table.rs        a table that a spreadsheet opens
      export.sql      the file with all data
      import.rs       reads that file, and adds what the database does not have
      settings.rs     the settings file
      files.rs        the copies of the files that a person adds
      names.rs        the stable words of the choices in files and in the database
      audio.rs        makes the sounds of the app and plays the ones that a person adds, in one worker
      calendar/       the calendar links, the planned routines in a calendar, and the worker for both
      web.rs          the settings that every call over the network shares
      treadmill/      the Bluetooth connection, in one worker
      slack/          the calls and the connection, in one worker
      secrets.rs      what a secret store offers
      platform/       one file for each operating system
        linux_desktop.rs  the calls to a Linux desktop
        phone.rs      what Android and iOS answer in the same way, as computer.rs does for the computers
        unix.rs       what macOS and Linux share
        keys.rs       the shortcut for every app, for all computers
        picker.rs     the window that picks a file. A phone has a page for it, in a file of its own
        store.rs      the secret store
  app/
    src/
      controller.rs   turns commands and events into actions
      connect.rs      each control of a screen, and its command
      connection.rs   the connection to a treadmill, at one stage at a time
      away.rs         who tells the changes, and what stays alive, while a phone shows something else
      show.rs         the session on the timer screen and in the tray
      view_model.rs   ready values for the screens
      keeper.rs       saves the session while it runs, and recovers it
      editor.rs       the list and the editor of routines
      treadmill.rs    the connection, the notices, and the problems of the treadmill
      treadmills.rs   the pages of the treadmills, and the search for new ones
      chooser.rs      the question before a walk: which treadmill, or none
      slack.rs        when the status changes, and the connection in the settings
      data.rs         the export and the import
      day.rs          My day: the timeline, its messages, the detail, and the reminders
      calendars.rs    when the app reads and writes the calendars, and what it shows when one fails
      tasks.rs        the list of tasks, and the task of a session
      stats.rs        the numbers, the goals, and the history
      clock.rs        the day and the time where you are
      settings.rs     the settings panel
      scenes.rs       the scene that shows, the lists of names, and the pages of the scenes
      pictures.rs     the pictures that a person adds, read and resized on their own thread
      sounds.rs       the sound that plays, the lists of names, and the sounds that a person adds
      general.rs      open at login, and the shortcut for every app
      welcome.rs      the welcome screen
      tray.rs         the picture and the time of the tray icon
      window.rs       what only the window of a computer tells; window_android.rs and window_ios.rs are the ones of a phone
    ui/               theme, controls, components, screens, scenes
    examples/         probe.rs, the app with options for measuring and pictures, and store.rs, its screens for the App Store
    tests/            what a screen reader gets from each screen, and the contrast of the words
scripts/              measure.sh for CPU time and memory, recovery.sh for a killed app, pictures.sh and libraries.sh for the Linux check, bundle.sh and installer.sh for the macOS app, package.sh for the Linux packages, windows.sh for the installer for Windows, android.sh for the Android package, ios.sh for the iPhone app, mac-store.sh for the Mac App Store, with-apple-keys.sh, apple-secrets.sh, and app-store.sh to sign the apps and send them to Apple, store-pictures.mjs for the pictures in the App Store, licenses.sh for the list of licenses, cask.sh for Homebrew
android/              the Gradle project that packs the app for a phone, see phones.md
ios/                  the Swift part and the Xcode project of the iPhone app, see phones.md
Makefile              the commands for a person and for GitHub
.github/              checks on macOS, Linux, and Windows, releases, updates of dependencies
assets/               the icon, the list for the Linux packages, the notices for the list of licenses, the page in the App Store in each language, what the app may ask for, what it tells the App Store about privacy, and what macOS and iOS ask the app to say about Bluetooth and the calendar
```

## Session

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="diagrams/session-states-dark.svg">
  <img alt="The states of a session" src="diagrams/session-states.svg">
</picture>

Each state holds only the data that is true in it. A paused session has a time left and no end time, so no code can read a wrong one.

The session takes a command and the current time, and returns events.

## What happens when a step ends

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="diagrams/step-ends-dark.svg">
  <img alt="A focus step ends" src="diagrams/step-ends.svg">
</picture>

The controller is the only part that knows both sides. The session does not know that Slack or a screen exists.

## Patterns

| Pattern | Where | Why |
|---|---|---|
| Ports and adapters | All crates | A new system or service is a new adapter |
| State machine | `core`, session | A wrong state cannot exist |
| Commands and events | Between `core` and `app` | A new reaction does not change the session |
| Rules without I/O | `core` | A test runs a 3-hour routine at once |
| Strategy: one trait, several implementations | Calendar sources | A new source is one new file |
| Composition | Scenes: a picture, a movement, and a sound | A new movement works with every picture at once |
| Repository | `adapters`, storage | All SQL is in one place |
| View model | `app` | The UI shows ready values and holds no rules |
| One place that connects everything | `controller.rs` | The wiring is plain code that a reader can follow |
| Worker thread and channels | `app` | Slow work never blocks the UI |
| Registry | `core`, the list of treadmills | One place holds the rules for the default, for a new one, and for one that goes |
| One owner (actor) | Treadmill connection, Slack, calendars | Two commands never reach the belt at the same time, and only the newest status counts |
| Fake for a test | Secret store, treadmill, server of a calendar | A test never touches the tokens, the hardware, or the calendar of a person |
| Watchdog | Treadmill connection | Silence counts as a lost connection, so a failure is never taken for a still belt |
| Design tokens | `ui/theme` | A color or a size changes in one place |
| Wrapper | `ui/controls` | A screen never names the text input of Slint, so it can change in one file |
| Strategy, chosen when the app is built | The build script, for the style of the menus | The screens are the same on every system |

A port is a trait only when the app needs several implementations, or a test needs a fake. Code for one operating system is chosen when the app is compiled.

## Window

The app has one window. The settings are a panel in it, so they share the theme and the lists of names with every screen. The rows of the panel exist only while it is open. `settings.rs` fills them when it opens, and after each change while it is open.

The app stays in the tray when the window closes. Where the system shows no tray icon, the app ends with its window.

## Time

The app reads two clocks and passes both to `core`: one that never jumps and stops during sleep, and the wall clock. The first counts the session. The second gives times of the day. When the wall clock moves much further than the first, the computer slept, and the session pauses. On a phone, the first clock goes on during sleep, and so does the session. See [decision 0002](adr/0002-session-time.md).

On a computer, the app posts each notification itself, at the moment a step changes. It leaves none with macOS for later, because macOS delivers a planned one that falls due during sleep, although the session is paused. `scripts/alerts.sh` measures how late a timer of the app is with no window open, and what macOS does with planned notifications.

A phone can stop the app as soon as its screen is gone. So the app then hands the alerts of the session to the system, and stays silent until it is in front again. `core` lists the changes ahead, and the words are the same on every system.

## Treadmill

The adapter speaks the Fitness Machine Service, the Bluetooth standard for treadmills. [Treadmill](treadmill.md) lists the commands, the states, and the failures.

- `core` decides the speed for each event of the session, and holds every rule about when the belt may move. The adapter only sends it.
- The belt has its own state machine in `core`, beside the one of the session. The session reports a step, and the belt rules answer with a speed or a stop.
- The settings file holds the treadmills, each with its speeds. The app connects to one at a time, and only for a session or a short test. It lets the treadmill go when no session runs and the belt is still, on the thread of the treadmill. A paused session keeps it for 30 seconds while the app is on the screen. A stop while the app still connects ends that connection too. The next connection waits for that end.
- One worker thread owns the connection. It sends one command at a time, and waits for the answer of the treadmill.
- Before each search and connection, the worker asks the platform whether the app may use Bluetooth, and the radio whether it is on. It waits until both are true, and tells the app what the person has to do.
- A stop goes ahead of every other command, and repeats until the treadmill reports a speed of zero that lasts.
- A watchdog runs while the belt moves. Two seconds without data count as a lost connection.
- The treadmill reports its speed and distance twice a second. The screen draws them once a second.
- The treadmill clears its distance when the belt stops, so the app saves the distance as it arrives. `core` works out the lap from it.
- A test uses a fake treadmill that refuses commands, does not answer, and loses the connection. The Test menu has the same one, so you can try a routine without hardware.

## Data

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="diagrams/records-dark.svg">
  <img alt="The saved records" src="diagrams/records.svg">
</picture>

- A session copies the name of its routine, so history stays complete when the routine is deleted.
- Every record has a unique ID and the time of its last change.
- The running session is saved at each change of state and every 10 seconds. Recovery starts from the last save, and the session comes back paused. `scripts/recovery.sh` checks it with a killed app.
- One session at most is open, and the database refuses a second one.
- A session keeps the day and the time where it started. See [decision 0009](adr/0009-day-of-a-session.md).
- One thread owns the database. It reads everything once after the window opens, and the screens work from memory.
- Planned routines and the meetings that you add by hand belong to one day. The app deletes them after it.
- Meetings of a calendar are in memory only. See [decision 0011](adr/0011-meetings.md).
- A repeat makes the planned routine of a day once. What you start or remove does not come back on that day.
- The file of one routine is an export that holds nothing else, so the same import reads it.
- An import reads the whole file before it saves anything, brings each value into its limits, and saves all of it in one change. A row whose ID is there already stays as it is. See [decision 0027](adr/0027-import-adds-what-is-missing.md).
- When the database does not open, the timer still works, and Stats says that the history could not be read.
- The pictures that a person adds are copies in the data folder, and the database holds their names. See [decision 0014](adr/0014-files-of-a-person.md).
- Settings are in a TOML file in the settings folder of the system.
- Tokens and the addresses of calendar links are in the secret store of the system: Keychain on macOS and iOS, Secret Service on Linux, Credential Manager on Windows. On Android they are in a file that only a key in the Keystore opens. See [decision 0025](adr/0025-secrets-and-certificates-on-android.md).

## Checks and releases

- Before each commit, pre-commit runs the same checks for the files that change. It also looks for secrets, large files, and mistakes in the GitHub workflows, and checks the form of the commit subject.
- For each pull request that changes more than the docs, `make check` runs on Linux, and the code compiles on Windows. The app also starts on a virtual Linux screen, with and without a desktop to ask, and the run keeps pictures of its windows.
- Once a week, `make check` runs on macOS, Linux, and Windows. It also finds new vulnerabilities in the dependencies. Once a month, Dependabot suggests updates in one pull request.
- release-please reads the commit subjects and keeps one pull request open with the next version and `CHANGELOG.md`. Its merge builds the files for macOS, Linux, and Windows, and puts them in a release of the public repository. See [Release](release.md) and [decision 0030](adr/0030-public-repository-for-downloads.md).
- The three crates share one version, in `Cargo.toml`.
- GitHub does not run the checks on the pull request of a release. It changes only the version and the changelog.

## Errors

Each crate has its own error type. A failure outside the app, such as Slack being offline, becomes a warning on the screen and never stops a session. The log holds no tokens and no names of meetings or tasks. The [treadmill has a log of its own](treadmill.md#the-log).

## Languages

- A text stands in a `.slint` file, inside `@tr`. Rust writes `tr!("Added {0} at {1}", name, time)`, and `words.rs` finds the text of the language in the global `Words`.
- `crates/app/translations/` has one catalog for each language but English. The build puts them into the app.
- `core` picks the language from the choice of a person and the language of the system. `adapters` reads the system and saves the choice.
- The code writes a whole sentence, with places for its values. It never joins parts of one.
- `phrases.rs` in the adapters holds the texts that the system shows for the app, such as the buttons of the lasting notification. The app hands them over at each change of the language, and any thread can read them.
- `assets/permissions/` holds the reasons for the questions of macOS and iOS. The system asks in its own language.
- The names that come with the app, such as a preset, are translated when the app shows them. The database keeps the English one. A name that a person typed stays as it is.
- After a change of the language, `use_language` in the controller writes the texts of Rust again on every screen.
- The tests go through `Language::ALL`, so a new language is checked from the start. They fail for a missing text, a missing plural form, a lost value, or a text without a mark. One of them opens every screen in every language, and fails for a word that is not in the catalog.

See [decision 0024](adr/0024-languages.md).

## Performance

| Situation | Target |
|---|---|
| Window hidden, session running | Under 0.5% of one CPU core, no drawing |
| Timer visible during focus | Under 3% of one CPU core |
| Start, change of a step, finish | 60 frames per second |
| Scene visible | Under 10% of one CPU core |
| Memory | Under 150 MB, or 250 MB with a scene |
| Start to usable window | Under 1 second |
| Alert while the computer is awake | Within 0.5 seconds |

These rules keep the app inside the targets:

- Draw only what changes, and nothing while the window is hidden.
- Run at the full frame rate only during the short, big motions.
- Draw the glow as a gradient, not as a live blur.
- Sleep until the next second or alert. Never poll.
- Load a scene only when a step needs it, at the size of the screen. Load the next one shortly before its step, and drop the one before.
- Draw the lap track once for each meter, and only while the belt moves.
- Draw the moving parts of a scene 20 times a second, and the ring and its fine lines about twice a second, also while something else moves.
- Roll the digits in five pictures. An animation of Slint draws the whole window at the full rate of the display.
- Wake once a second while the window is hidden and a session runs. Without a session, wake for the next reminder, the next look at the calendars, and midnight.
- Change the text beside the tray icon once a minute. macOS draws its bar again for each change, which takes about 1.5% of a core at one change a second.
- Close the speakers a few seconds after the last sound.
- Ask once a second what the other apps play, and only while a scene sounds. On macOS, measure them only while one holds the speakers.
- Keep the parts that rarely change, such as the navigation, the tiles, and the cards, as a picture between changes.

## Systems

The UI asks what the system supports. It never checks the name of the system.

- A library that works on every system comes first. The app has its own code for a system only where the systems differ.
- That code is in one file for each system under `platform/`. Each file offers the same functions, and Cargo compiles only the one for the target. A name that ends in `_none` is for a system without that part.
- Each file also reports what the system supports, such as a tray icon or time as text in the tray. The UI hides a control that has no support, or shows the other way to do the same thing.
- The answers of a Linux desktop come over D-Bus, from other apps that can be slow. A window waits 0.3 seconds for one at most, and then counts the feature as missing. When the answer comes later, the app takes it over. See [decision 0013](adr/0013-linux-desktop.md).
- A system has one file, a package, and a run of the checks. `core` and the screens are the same on each.

The pages for [phones](phones.md) and [Windows](windows.md) say how each need works there. For macOS and Linux:

| Need | macOS | Linux |
|---|---|---|
| Notifications | UserNotifications, inside an `.app` bundle | Desktop notifications over D-Bus |
| Tray icon | Shows the time as text | Where the desktop shows one; the mini window has pause and skip |
| Open at login | A service of the system, from macOS 13 | An entry in the autostart folder |
| Shortcut for every app | Yes, without a permission | On X11, and not on Wayland |
| Dark look, less motion | The settings of the system | The settings portal of the desktop |
| Sleep | A message of the system, which waits for the app | A message of logind, which waits for the app |
| One running app | The system opens the running one | A name on D-Bus |
| Screen awake | A power assertion, released when the app ends | An idle inhibitor of the desktop |
| Meetings | Calendar app and calendar links | Calendar links |
| Treadmill | Bluetooth, with permission from the user, and a page to switch it on | Bluetooth through BlueZ |
| What the other apps play | How loud they are, with permission from the user, from macOS 14.2 | What players and browsers say over D-Bus |
| Secrets | Keychain | Secret Service |

## Tests

- Most tests are in `core`, and pass the time in.
- The calls to a Linux desktop run on every system, against a desktop without a screen at the other end of a socket.
- Storage tests use an SQLite database in memory.
- The 16-minute training preset is a permanent acceptance test.
- Checks run on macOS, Linux, and Windows for every change.
