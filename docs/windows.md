# Windows

Midmari runs on Windows 11, and the installer refuses an older version. The screens and `core` are the same as on every system. `platform/windows.rs` holds what only Windows needs.

| Need | On Windows |
|---|---|
| Tray icon | The one of Slint, without the time beside it |
| Secrets | Credential Manager, through `keyring` |
| Treadmill | Bluetooth, through `btleplug` |
| Shortcut for every app | `global-hotkey`, through the shared `keys.rs` |
| Screen awake | `SetThreadExecutionState`, called on a thread that lives as long as the hold |
| Look and less motion | The settings of the system, and their message of a change. The app colors its title bar itself, because its look can differ from the look of the system |
| Open at login | An entry for the person in the registry |
| One running app | A named lock, and a message to the running app |
| Sleep | `PBT_APMSUSPEND`, which gives the app about 2 seconds |
| Notifications | The ones of the system. The app writes its ID and its name in the registry of the person, so they work without an installer |
| Meetings | Calendar links only |
| Time zones | Windows has no files for them, so the app brings its own, through `jiff`. Without them, the day shows the hours of UTC |
| Quiet while another app plays | The meters of the volume mixer, one for each app. They need no permission |

The calls go through the `windows` crate, in the version that Slint brings. A message of the system arrives only at a window, so the app owns a hidden one for sleep and for changes of the look.

## Installer

`make windows` builds `Midmari-Setup.exe`. [Release](release.md) says what it does and how to check it.

The installer has no certificate, so Windows warns about an unknown publisher.

## Limits

- Windows gives the app about 2 seconds before sleep, and a belt needs longer to stand still. The app sends the stop, and cannot wait until the belt stands still.
- With an old graphics driver, Slint draws with the processor, which takes more CPU time.
