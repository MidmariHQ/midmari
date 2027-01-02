# 0034: Downloads and Linux repositories on a site of their own

## Status

accepted

## Decision

GitHub Pages serves the downloads at `apps.midmari.rekiba.me`, from the public repository `packages`. The site has each file of the newest release, such as `apps.midmari.rekiba.me/Midmari-windows-x86_64.exe`, and signed repositories for APT, DNF, and Zypper from the two newest releases. Arch has the package file only.

## Why

- A person adds the repository once, and Midmari updates with the rest of the system.
- Each link of the website stays on the domain of Midmari. The files can move to another server, and the links stay.
- GitHub Pages allows 1 GB for a site and 100 MB for a file. The downloads fill most of it, so the website has a site of its own, and a release cannot break it.
- With two releases, a system that read the list before an update still finds its file.
- The packages are already in the release, so the site needs no other build and no server.
- The signature covers the list of packages, and the list has the checksum of each package. So the packages need no signature of their own, and the key stays out of the private repository.
- pacman asks each person to add and trust the key by hand, in several steps. The package file is simpler.

## Cost

- The owner keeps a key. With a new key, every person has to add the repository again.
- The address is in the settings of each Linux system that uses a repository, so it has to stay.
- GitHub Pages has a soft limit of 100 GB of downloads a month.
- On Arch, a person installs each new version by hand.

## Where

- `scripts/repository.sh` and `.github/workflows/repository.yml` in `packages`
- `src/catalog.js` and `src/downloads.js` in `midmarihq.github.io`
- [GitHub](../github.md) and [Release](../release.md)
