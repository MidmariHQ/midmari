# 0006: The treadmill follows the Bluetooth standard, and the app may move the belt

## Status

accepted

## Decision

The app talks to a treadmill through the Fitness Machine Service only. It may start the belt, set its speed, and stop it, within the safety rules in [Features](../features.md#treadmill).

## Why

The standard covers treadmills of many makers with one adapter, and it names the commands and their answers. Many treadmills also have a protocol of their own maker, without a public description. Reading alone would be safer, but then the user changes the speed by hand at every step, and a routine is already a list of steps.

## Cost

A treadmill without the standard does not work. The app takes on a duty of care: each change near the belt needs tests with a fake treadmill and a check on a real one. A crash of the app leaves the belt to the treadmill and its safety key.

## Where

[Treadmill](../treadmill.md), [Architecture](../architecture.md#treadmill), the session in `core`, and `treadmill.rs` in `adapters`.
