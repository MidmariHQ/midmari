# Phones

How Midmari works on Android and on an iPhone. A phone stops an app soon after its screen is gone, and Midmari counts, plays, and drives a belt for hours. So the system tells the alerts there, and a walk has its own way to stay alive.

`core`, the screens, the database, Slack, and the calendar links are the same as on a computer. These needs differ:

| Need | On a computer | On a phone |
|---|---|---|
| Alerts | The app wakes and posts each one | The app plans the next ones with the system, and plans them again after each pause, skip, or change |
| Session off the screen | A timer in the app | The end time is saved. The app works out the steps when it comes back |
| The time at a glance | Tray icon, mini window | A lasting notification. On iOS it is a Live Activity |
| Settings | A panel at the side | The panel fills the screen |
| Edges of the screen | None | The safe area of Slint keeps buttons away from the camera and the system bar |
| Text fields | A keyboard on the desk | The page scrolls the field above the keyboard |
| Secrets | `keyring` | The Keychain on iOS. On Android, a file that only a key in its Keystore opens |
| Meetings | The Calendar app of macOS | EventKit on iOS, the shared calendars of Android |
| Open at login, shortcut, saving battery, quit | Offered | Not offered |

The alerts come from a function in `core` without I/O, which turns a session into its next alerts. "Left the screen" and "came back" are signals like "the computer sleeps".

## Treadmill

The belt never depends on an app that the phone can stop. Android can keep an app alive, with a lasting notification, so there a walk goes on with a dark screen. iOS wakes an app when a connected device sends something, and a treadmill does so twice a second while its belt moves. So a walk goes on there too. On both, the session pauses and the belt stops when the system did not let the app run for 10 seconds.

## Android

Midmari needs Android 8, and an ARM processor of 64 bits.

### How it is built

`make android` builds `target/android/Midmari.apk`, and `make phone` also opens it on the connected phone. [Development](development.md#android) lists the tools for both. [Decision 0018](adr/0018-android-package.md) says why.

| Part | Where |
|---|---|
| The start of the app | `android_main` in `crates/app/src/lib.rs` |
| What only the window of a phone does | `crates/app/src/window_android.rs` |
| The calls to Android | `crates/adapters/src/platform/android/`. All calls to Java go through `java.rs` there |
| The package: manifest, icon, first color | `android/` |

Android ends the activity whenever it wants, and can start another one in the same process. So each activity gets an app of its own. When the activity ends, the app stops the belt, pauses the session, and saves it. The next one recovers it.

### Bluetooth on Android

The app asks when a person looks for a treadmill, never when it opens.

- From Android 12, the question is about devices nearby. The app does not work out where the person is, so it does not ask for the location. Before Android 12, the system counts a search as the location, and asks for that.
- Android does not say whether it still shows the question. So the app asks, and offers the system settings when the person denied it for good.
- "Turn on" brings Android's own question to switch Bluetooth on.
- `btleplug` always answers "unknown" when asked whether Bluetooth is on. So the app asks Android.
- The Java part of `btleplug` comes from the same version as its Rust part: `scripts/android.sh` finds it through Cargo.

### A treadmill on Android

A walk goes on while the phone is locked or shows another app. The service `Running` makes this possible: Android leaves an app with such a service alone.

- `App::needs_the_app` says when a belt needs the app: it moves, or the session runs with a treadmill. The service then also keeps the processor awake, so each command goes out on time.
- When Midmari leaves the screen and Android did not agree to the service, `Belt::leave` pauses the walk and sends the stop. The same happens when the phone did not let the app run for more than 10 seconds. The next walk then waits for a press.
- When a person swipes Midmari away, the app ends as on a computer: it stops the belt, and the service lives until the belt is still.
- When Android ends the process by force, nobody stops the belt. The app finds its marker at the next start, connects, and stops it.
- A belt that does not stop, or a connection that is lost, shows as a notification while the app is away.
- A search does not clear the list of devices while a connection is open, because `btleplug` shares that list on Android.

[Decision 0019](adr/0019-walk-from-a-phone.md) says why a phone may move a belt, with the times of a real one.

### Notifications on Android

The app asks for the permission when a person starts a session, and in the settings under Sounds. When the person denied it for good, the button opens the Android settings.

- When Midmari leaves the screen, `App::hand_over` gives Android the alerts of the session. When it comes back, `App::take_back` removes them. A session on the screen shows none.
- The class `Alerts` in `android/app/src/main/java` keeps the list on the disk and lets Android wake it for the next alert. It then shows the notification, and asks for the one after it. So the length of a routine has no limit, and the class needs no Rust when Android starts it alone.
- Each notification takes the place of the one before. After a long wait, only the last change appears.
- The class `Lasting` draws the lasting notification, and `view_model::live` says what is in it. It belongs to the service `Running`, which starts when a session leaves the screen.
- Without a belt, the phone may sleep. Android counts down by itself, and each alert carries the step that starts with it, so `Alerts` moves the notification on without Rust. With a belt, the phone stays awake, and Rust tells each change.
- A button goes from `Alerts` to Rust as `Signal::Press`. Pause and resume are two signals, so a late press never does the opposite.
- The bar moves inside a step too, 200 times in a session, and at most once a second. `Running` redraws it only while the screen is on, so it never wakes the phone. A routine of more than ten steps has one bar in the color of its step.
- `Lasting` brings its own layouts, a closed one and an open one, so the card is the same as on an iPhone. [Decision 0028](adr/0028-own-card-on-android.md) says why it is no Live Update. A layout of a notification has no view for the line, so `Lasting` draws that as a picture.
- Each layout has a mirrored twin, because the language of the app can read the other way than the one of the phone.
- With the lasting notification on the screen, the notification of a change goes by itself after 15 seconds. When a person takes the lasting one away, it stays away until the next time that the app leaves the screen.
- The switch "Alert sound" also holds here. Android plays the sound that the person chose for notifications.
- The clock of the session goes on while the phone sleeps, so the timer and the alerts agree.
- The log says how late each alert was, without the name of a step: `adb logcat -s Midmari`.

When Android ends the app by force, the alerts go on, and the lasting notification has no buttons. The app then comes back with the session paused at its last save. A reminder of a meeting comes only while the app runs.

### Files and accounts on Android

| Part | Where |
|---|---|
| The pages for a picture and a sound, a page of the web, and the downloads | `Pages.java`, which `pages.rs` calls |
| The secret store | `Secrets.java`, which `store.rs` calls. [Decision 0025](adr/0025-secrets-and-certificates-on-android.md) says how it works |
| The calendars that the apps of a phone share | `Meetings.java`, which `calendar.rs` calls |
| The certificates that Android trusts | `trust.rs` |
| What the other apps play | `Speakers.java`, which `Others` asks. Android does not say whose a player is, so the app takes away its own |

- Android gives a file only to the activity that opened its page, and the one of the app does not pass it on. So `Pages` is an activity too, without a look of its own.
- A picture comes from the photos, or from the files before Android 13. Android shows the page itself, so the app needs no permission and sees only what the person chose.
- Phones keep photos in formats that the app does not read, and often on their side. So Java gives the app an upright JPG of at most 3000 pixels. Before Android 9, it takes only a JPG or a PNG, as it is.
- The page for an import offers every file, because apps for files often do not know the type of an export.
- An export goes to the downloads. Before Android 10 that needs a permission, so there it stays in the folder of the app.
- One question covers reading and writing the calendars. The app writes only when the person turns that on.
- A log says that a calendar failed. It never holds the name of a meeting.

### Edges of the screen

The picture of a scene goes under the clock of the phone and under the bar for gestures. Everything else keeps away from them: the window reads `safe-area-insets` of Slint once, and gives each screen the part that is free. The menu is not there, because the settings hold every choice.

`--edges top,bottom,left,right` of the probe draws the app on a computer with the edges of a phone.

## iPhone

Midmari needs iOS 17, the first one whose Live Activities have buttons.

### How the iPhone app is built

`make ios` builds `Midmari.app`, and `make iphone` also opens it on the connected phone. [Development](development.md#iphone) lists the tools. [Decision 0020](adr/0020-iphone-app.md) says why.

| Part | Where |
|---|---|
| The start of the app | `midmari_main` in `crates/app/src/lib.rs`. The Swift file `ios/Midmari/main.swift` calls it |
| What only the window of a phone does | `crates/app/src/window_ios.rs`. It follows the free part of the screen when a person turns the phone, and hides the clock of iOS on its side |
| What both phones answer in the same way | `crates/adapters/src/platform/phone.rs` |
| The calls to iOS | `crates/adapters/src/platform/ios.rs`, and `apple.rs` beside it for what macOS shares |
| The package: icon, first color, Info.plist | `ios/` |

- iOS makes the object of the app only when the event loop runs. A call before that has to fail, and the app asks again at the first `Signal::Look`.
- iOS keeps the files of the time zones away from an app. `platform::zone` reads the zone from iOS, so no code asks `jiff` for the one of the system.
- The window stays when the app leaves the screen, so `App::shows` says whether a person sees it. After a return, the app asks for a picture, because Slint can skip the first one.
- The app saves the session when it leaves the screen, because iOS can end it there without a word.
- iOS stops the app soon after it leaves the screen, so `Notifier::plan` hands it the next alerts then, each with its time. iOS shows them and plays their sound.
- While a scene sounds, the app keeps running on a locked phone: `platform::before_sound` picks the playback category, and iOS lets it play in the background. The sound never stops the music of another app, and iOS plays it in silent mode too. While another app plays, the scene goes on in silence, so the app keeps running. See [decision 0026](adr/0026-make-way-for-other-apps.md).
- Three seconds before a change, `Audio::plays` says whether the speakers still take the sound. If they do, the app takes the sound from the next alert, and plays the numbers 3, 2, 1 and the sound of the step itself. If they do not, such as in a call or with a silent scene, the alert keeps its sound.
- After a pause on the lock screen, iOS stops the app. "Resume" starts it and its sound again, because the button is an `AudioPlaybackIntent`.
- iOS keeps 64 waiting notifications of one app. When a session has more alerts, it gets the next 64, and the last one asks the person to open Midmari.
- The app takes its alerts back when it returns and when it starts. The log says how many iOS showed, and how late the latest was. After a swipe away, the alerts go on until the app opens again.
- The first session asks for the permission. Without it, the timer keeps its time and a locked phone says nothing.
- The process never comes back from the event loop, so the last thing that the app hears is `Signal::Quit`.

### A treadmill on an iPhone

A walk goes on while the phone is locked or shows another app. The background mode `bluetooth-central` makes this possible: iOS wakes the app for each word of the treadmill. [Decision 0022](adr/0022-locked-walk-on-an-iphone.md) says why, with the times of a real walk.

- The app asks for Bluetooth when a person looks for a treadmill, never when it opens. When the person denied it, the button opens the page of Midmari in the iOS settings.
- When Bluetooth is off, "Turn on" brings the question of iOS, which leads to its settings. iOS lets no app switch Bluetooth on.
- iOS does not say whether it keeps the app awake. So the app looks at the time since it last ran. A gap of 2 seconds goes to the log. After a gap of 10 seconds, `Belt::leave` pauses the walk and sends the stop, and the next walk waits until Midmari is in front again.
- `StayAlive` also asks iOS for time while a belt needs the app, for a treadmill that says nothing while its belt is still. iOS gives about half a minute.
- During a walk, the app tells each step itself, because the start of a belt can move the steps.
- When a person swipes Midmari away, the app sends the stop before it ends.
- When iOS ends the app by force, nobody stops the belt. The app finds its marker at the next start, connects, and stops it.

### Files and accounts on an iPhone

| Part | Where |
|---|---|
| The photos, the files, and a page of the web | `ios/Midmari/Pages.swift`, which `picker_ios.rs` and `open_page` in the adapters call |
| The Keychain | `store_ios.rs` |
| The calendars | `calendar_apple.rs`, which macOS shares |

- A picture comes from the photos, and a sound from the files. iOS shows both pages itself, so the app needs no permission and sees only what the person chose.
- iOS keeps photos in a format that the app does not read, and often on their side. So Swift gives the app an upright JPG of at most 3000 pixels.
- The Keychain is open to Midmari from the first unlock after a start of the phone. Slack can give a new token during a session on a locked phone, and takes the old one only once. The secrets stay on this phone.
- An export goes to the folder of Midmari, which the app Files shows.
- Slint has no menu for a text field on iOS. So the button beside the field for a calendar link says "Paste" while the field is empty.

### The lasting notification on an iPhone

It is a Live Activity: it stands on the lock screen and in the Dynamic Island. [Decision 0021](adr/0021-steps-on-the-lock-screen.md) says why it works as it does.

| Part | Where |
|---|---|
| What it says | `view_model::live`, as on Android. `lasting.rs` in the adapters turns it and the next alerts into JSON |
| Its start, change, and end | `ios/Midmari/Live.swift`, which Rust calls through `Midmari.h` |
| How it looks | `ios/Lasting/`, an extension that iOS runs in a process of its own |
| Its data and its buttons | `ios/Shared/`, which the app and the extension both build |

- iOS starts a Live Activity only for an app on the screen. So it starts with the session, and iOS hides it while Midmari is in front.
- The notification gets the next eight steps ahead of time, because iOS can stop the app before a step changes. iOS moves the countdown and the bar, and a bar that fills at the time of a step uncovers that step. A second one cuts out the step before, because the card is see-through and cannot hide it. A countdown also runs while its step is hidden: one that starts later can stand still when iOS shows it.
- iOS draws all these steps at once, again for each change that the app sends. That is a lot of work for a phone, and eight steps keep it small. While the app runs, it sends new steps only after a press, or when fewer than three are left. While a person changes the speed on the screen, it waits for one second without a change.
- When iOS stops the app and the session has more steps, the last one asks the person to open Midmari. iOS takes 4096 bytes, so long names can leave room for fewer steps.
- The log of the app says when the notification starts, gets new steps, or goes away. Only an app on the screen can start it again, so it comes back when Midmari is in front.
- iOS refuses a notification whose drawing is too large, and says so only in its own log as `archiveTooLarge`. So the line has only one such bar for each step, and one shape cuts all of them. A routine of more than 24 steps has one bar in one color.
- A bar that iOS moves takes each press on it. So the icon that changes from pause to play lies behind a clear button.
- A press runs in the process of the app, also while the phone is locked. Pause and resume are two numbers, so a late press never does the opposite.
- When the app starts or ends, it removes the notification of the app before it. After iOS ended the app by force, a press starts the app again, with the session paused at its last save.

## Limits

- Android allows exact alarms only after a person agrees. The app asks at the first start of a routine, and says that alerts can be late without it.
- A session does not move between a phone and a computer. That needs an account or a server.
