# 0025: Secrets and certificates on Android use what the system has

## Status

accepted

## Decision

A secret on Android is a text in a private file of the app, encrypted with AES-GCM. The key is in the Android Keystore and never leaves it. For calls over the network, the app trusts the certificates that Android keeps in its own folders, and `rustls` checks them.

## Why

The Keystore keeps keys and no texts, so a text needs a file. `keyring` has no Android. The library of Google that joined both, `EncryptedSharedPreferences`, is deprecated. One class with the standard calls of Java does the same.

The key does not ask for an unlocked phone. Slack can give a new token during a session on a locked phone, and takes the old one only once. The name of a secret is part of its encryption, so nobody can put one in the place of another.

The check of certificates by Android itself needs a second Java library beside the app, and a call before the first use. The folders need neither, and Android updates them through its store.

## Cost

- Android removes the key when a person deletes the app or its data. Then the person connects Slack again.
- A certificate that a person switched off in the settings still counts, and one that a person or a company added does not.
- The app reads the certificates once. A change counts from its next start.

## Where

- [Phones](../phones.md#files-and-accounts-on-android)
- [Architecture](../architecture.md)
- `android/app/src/main/java/com/midmari/app/Secrets.java`
- `crates/adapters/src/platform/android/store.rs`
- `crates/adapters/src/platform/android/trust.rs`
- `crates/adapters/src/web.rs`
