# 0004: The UserNotifications framework on macOS

## Status

accepted

## Decision

On macOS, the app sends notifications through Apple's UserNotifications framework, with the `objc2-user-notifications` crate.

## Why

UserNotifications is the supported API of macOS, and the system can hold a notification until its time. The default macOS path of the `notify-rust` crate uses an older API that Apple has deprecated.

## Cost

The framework works only inside an `.app` bundle, so development and tests of notifications need one. Each other system has an adapter of its own.

## Where

[Architecture](../architecture.md#systems), the platform code in `adapters`, and the build of the bundle.
