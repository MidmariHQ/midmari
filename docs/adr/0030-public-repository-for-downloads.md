# 0030: A public repository holds the downloads

## Status

accepted

## Decision

The code stays in the private repository `midmari`. Its release workflow builds the files and puts them in a release of the public repository `packages`. Octo STS gives the workflow a token for that one repository, for one hour.

## Why

- Midmari is closed source, and nobody outside can download from a private repository.
- The public repository also gives people one place for the terms of the app and for reports of problems.
- The token is made for each release, so there is no key to store, to renew, or to lose.
- Octo STS checks that the request comes from the release workflow on `main`. Another workflow or branch gets no token.
- A GitHub App of our own needs no outside service, but its key would be one more secret to keep.

## Cost

- A release needs Octo STS. When it is down, the last job fails and must run again.
- The rule for the token is public, and shows the name and the ID of the private repository.
- The notes of release-please link to private commits, so a person writes the text of each release.

## Where

- `.github/workflows/release.yml`
- [GitHub](../github.md) and [Release](../release.md)
