# 0028: The lasting notification on Android has a layout of its own

## Status

accepted

## Decision

On Android, the lasting notification brings its own layouts and has the design of the one on an iPhone. It is not a Live Update.

## Why

A session looks the same on both phones: the countdown in the center, the line of the steps, and three round buttons.

Android draws a Live Update itself and refuses one with a layout of the app. It decides the place of the words, the ground, and, up to Android 16, that the buttons are words.

## Cost

- There is no countdown beside the clock of the phone.
- Android shows the card closed at first, in 48 dp, and an app cannot open it. The closed layout has smaller buttons than the 44 dp of the app.
- Android still draws the icon and the name of the app around the card, and each maker of phones gives it a ground of its own.

## Where

- `android/app/src/main/java/com/midmari/app/Lasting.java` and `android/app/src/main/res/layout/`
- [Design](../design.md#lasting-notification)
- [Plan for phones](../phones.md)
