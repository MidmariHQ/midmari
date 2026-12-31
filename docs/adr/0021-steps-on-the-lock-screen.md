# 0021: The lock screen of an iPhone gets its steps ahead of time

## Status

accepted

## Decision

When a session starts or changes, Midmari gives its Live Activity the next eight steps, each with its time. iOS then shows each step at its time, also while the app is stopped. An app that still runs sends more before they end. No server takes part.

## Why

iOS stops an app soon after it leaves the screen, and draws a Live Activity again only when the app or a server asks for it. Two parts move without a new drawing: a countdown, and a bar with a start and an end.

So each step lies over the one before, behind a mask. The mask is a bar that fills in the moment when the step starts, so the step appears then.

A server could send each step through Apple. It would need an account, a connection on the phone, and a machine that runs all the time, and it would learn when a person trains.

## Cost

- The mask uses the bar of iOS in a way that Apple does not describe. A new iOS can change it, so the lock screen needs a look with each one.
- iOS limits the size of the data and of the drawing, and each step makes the drawing slower. When iOS stops the app, a session with more than eight steps ends with a line that asks the person to open Midmari.
- The extension needs an ID of its own, and signs with the app.
- When iOS ends the app by force, the notification goes on although the session is paused.

## Where

- `ios/Lasting/Notification.swift`, `ios/Midmari/Live.swift`, and `ios/Shared/Lasting.swift`
- `crates/adapters/src/platform/lasting.rs` and `ios.rs`
- [Phones](../phones.md#the-lasting-notification-on-an-iphone)
