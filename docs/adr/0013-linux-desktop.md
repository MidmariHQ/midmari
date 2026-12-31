# 0013: One library for everything a Linux desktop offers

## Status

accepted

## Decision

The app talks to a Linux desktop over D-Bus, with `zbus` and code of our own: for the look, the tray, an awake screen, notifications, sleep, and a second start. It asks the services that every desktop shares, and never asks which desktop runs.

## Why

Each of these has a library of its own, and all of them are a thin cover over a few calls on the same bus. Slint already brings `zbus` for its tray icon, so the app gets no new dependency. With one connection, a click on a notification and a change of the look arrive in one place. The tests put a desktop at the other end of a socket, so they run on every system, without Linux.

For an awake screen, the app first asks `org.freedesktop.ScreenSaver`, which most desktops have. Then it asks the portal, which also works in a sandbox. Both let go when the app ends, also after a crash.

`cargo-bundle` builds the AppImage, as it builds the macOS app. nfpm packs the same files for Debian, Fedora, and Arch from one list, which `cargo-bundle` cannot do for the last two. A Flatpak needs a permission for Bluetooth, for the bus of the system, and for the tray.

## Cost

- We follow the pages of each service ourselves. A wrong call compiles, and only a run on a real desktop shows it.
- Wayland gives no app the keys of others. The portal for shortcuts can, but it asks the person in a dialog of its own, and not every desktop has it. So the shortcut works on X11 only.
- GNOME shows no tray icon without an extension. There the app ends with its window.
- On Wayland, the desktop decides whether a window comes to the front after a click on a notification.

## Where

- `crates/adapters/src/platform/linux_desktop.rs` and `linux.rs`
- `scripts/package.sh`, `assets/nfpm.yaml`, and the job `package` in `.github/workflows/release.yml`
- [Release](../release.md#check-a-release-on-linux)
