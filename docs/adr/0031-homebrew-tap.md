# 0031: A Homebrew tap installs the app on a Mac and on Linux

## Status

accepted

## Decision

The public repository `homebrew-tap` holds one cask for Midmari. It installs the app on a Mac and the AppImage on Linux. The release workflow writes it after each release, with a token from Octo STS for that repository.

## Why

- Many people on a Mac install and update their apps with Homebrew, and some do on Linux. The command is the same.
- Homebrew puts an AppImage into `~/Applications` and into the app menu, so Linux needs no other file.
- A tap of our own gets a new version at once. The official casks of Homebrew take only an app that many people know.
- Homebrew compares the file with the checksum in the cask before it installs it.
- A script writes the whole file, so the version and the checksum always fit the release.

## Cost

- The workflow writes to `main` of `homebrew-tap`, so that branch has no rule for pull requests.

## Where

- `scripts/cask.sh` and `.github/workflows/release.yml`
- [GitHub](../github.md) and [Release](../release.md)
