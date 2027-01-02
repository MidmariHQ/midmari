# 0032: Linux repositories on GitHub Pages

## Status

superseded by 0034

## Decision

The public repository `packages` builds repositories for APT, DNF, and Zypper from its three newest releases. It signs them with its own key, and GitHub Pages serves them. Arch has the package file only.

## Why

- A person adds the repository once, and Midmari updates with the rest of the system.
- The packages are already in the release, so the repositories need no other build and no server.
- The signature covers the list of packages, and the list has the checksum of each package. So the packages need no signature of their own, and the key stays out of the private repository.
- Three releases stay under the limit of GitHub Pages, which is 1 GB for a site and 100 MB for a file. A system that read the list before an update still finds its file.
- pacman asks each person to add and trust the key by hand, in several steps. The package file is simpler.

## Cost

- The owner keeps a key. With a new key, every person has to add the repository again.
- GitHub Pages has a soft limit of 100 GB of downloads a month.
- On Arch, a person installs each new version by hand.

## Where

- `scripts/repository.sh` and `.github/workflows/repository.yml` in `packages`
- [GitHub](../github.md) and [Release](../release.md)
