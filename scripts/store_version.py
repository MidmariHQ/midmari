#!/usr/bin/env python3
"""Gives a sent build its version in App Store Connect. People get a version only after the owner releases it there.

Usage: scripts/store_version.py ready iphone|mac            stops when this version cannot go to the store now
       scripts/store_version.py draft iphone|mac <build>    waits for the build, and puts it into the version
       scripts/store_version.py review iphone|mac <build>   does the same, and sends the version to the review

The version is the one of Cargo.toml. <build> is the number that the build got as MIDMARI_BUILD.
Needs the three files of the API key in secrets/ios. It never shows them.
"""

import base64
import json
import subprocess
import sys
import time
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEYS = ROOT / "secrets/ios"
TEXTS = ROOT / "assets/store"
HOST = "https://api.appstoreconnect.apple.com/v1"
APP = "6855180762"
PLATFORMS = {"iphone": "IOS", "mac": "MAC_OS"}
# Apple needs a few minutes for most builds.
WAIT = 45 * 60
PAUSE = 60

# In these states, a version can change and get another build.
OPEN = {"PREPARE_FOR_SUBMISSION", "DEVELOPER_REJECTED", "REJECTED", "METADATA_REJECTED", "INVALID_BINARY"}
RELEASED = {"READY_FOR_DISTRIBUTION", "REPLACED_WITH_NEW_VERSION"}


def encode(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=")


class Store:
    """The API of App Store Connect, for one platform."""

    def __init__(self, platform):
        self.platform = platform
        self.token = b""
        self.made = 0

    def sign(self):
        now = int(time.time())
        head = {"alg": "ES256", "kid": (KEYS / "api-key-id.txt").read_text().strip(), "typ": "JWT"}
        issuer = (KEYS / "api-issuer-id.txt").read_text().strip()
        body = {"iss": issuer, "iat": now, "exp": now + 900, "aud": "appstoreconnect-v1"}
        text = encode(json.dumps(head).encode()) + b"." + encode(json.dumps(body).encode())
        sign = ["openssl", "dgst", "-sha256", "-sign", str(KEYS / "api-key.p8")]
        der = subprocess.run(sign, input=text, capture_output=True, check=True).stdout
        # openssl puts the two numbers of the signature in DER, and the token wants 32 bytes for each.
        numbers, at = b"", 2
        for _ in range(2):
            end = at + 2 + der[at + 1]
            numbers += der[at + 2 : end].lstrip(b"\0").rjust(32, b"\0")
            at = end
        self.token, self.made = text + b"." + encode(numbers), now

    def call(self, method, path, kind=None, tries=3, **data):
        # Apple takes a token for 20 minutes at most, and a build can need longer.
        if time.time() - self.made > 600:
            self.sign()
        request = urllib.request.Request(
            HOST + path,
            method=method,
            data=json.dumps({"data": {"type": kind, **data}}).encode() if kind else None,
            headers={"Authorization": "Bearer " + self.token.decode(), "Content-Type": "application/json"},
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as answer:
                text = answer.read()
                return json.loads(text)["data"] if text else None
        except urllib.error.HTTPError as error:
            with error:
                reason = error.read().decode(errors="replace")[:2000]
            if error.code < 500 or method != "GET" or tries == 1:
                stop(f"{method} {path}: {error.code} {reason}")
        except urllib.error.URLError as error:
            if method != "GET" or tries == 1:
                stop(f"{method} {path}: {error.reason}")
        time.sleep(PAUSE / 6)
        return self.call(method, path, tries=tries - 1)

    def get(self, path):
        return self.call("GET", path)

    def versions(self):
        return self.get(f"/apps/{APP}/appStoreVersions?filter[platform]={self.platform}&limit=200")

    def submissions(self, states):
        return self.get(
            f"/reviewSubmissions?filter[app]={APP}&filter[platform]={self.platform}&filter[state]={states}&limit=10"
        )


def stop(message):
    sys.exit(f"::error::{message}")


def link(kind, key):
    return {"data": {"type": kind, "id": key}}


def news(number):
    """What is new in this version, for each language that has a text about it."""
    texts = [json.loads(file.read_text(encoding="utf-8")) for file in sorted(TEXTS.glob("*.json"))]
    return {text["locale"]: text.get("new", {}).get(number) for text in texts}


def ready(store, number):
    """Returns the open version, if there is one, and the texts about what is new."""
    versions = store.versions()
    opened = None
    for version in versions:
        state, name = version["attributes"]["appVersionState"], version["attributes"]["versionString"]
        if state in OPEN:
            opened = version
        elif state not in RELEASED:
            stop(f"Version {name} is {state}. Release it, or take it out of the review, in App Store Connect.")
        elif name == number:
            stop(f"Version {number} is already in the store.")
    # Apple refuses this text for the first version of an app, and asks for it in each later one.
    if not any(version["attributes"]["appVersionState"] in RELEASED for version in versions):
        return opened, {}
    texts = news(number)
    missing = [locale for locale, text in texts.items() if not text]
    if missing:
        stop(f'assets/store says nothing under "new" about {number} for: {", ".join(missing)}')
    return opened, texts


def wait_for_build(store, number, build):
    path = (
        f"/builds?filter[app]={APP}&filter[version]={build}&filter[preReleaseVersion.version]={number}"
        f"&filter[preReleaseVersion.platform]={store.platform}&limit=1"
    )
    end = time.time() + WAIT
    while True:
        found = store.get(path)
        state = found[0]["attributes"]["processingState"] if found else "not there yet"
        if state == "VALID":
            return found[0]["id"]
        if state in ("FAILED", "INVALID"):
            stop(f"Apple refuses the build {build}: {state}. Its mail says why.")
        if time.time() > end:
            stop(f"The build {build} of {number} is {state}. Run this again when Apple's mail is there.")
        print(f"The build {build} is {state}", flush=True)
        time.sleep(PAUSE)


def draft(store, number, build):
    """Puts the build into the version, and returns the ID of the version."""
    ready(store, number)
    found = wait_for_build(store, number, build)
    # Someone can change the version while Apple works on the build.
    version, texts = ready(store, number)
    # Only the owner gives a version to people.
    fields = {"versionString": number, "releaseType": "MANUAL"}
    if version:
        key = version["id"]
        store.call("PATCH", f"/appStoreVersions/{key}", "appStoreVersions", id=key, attributes=fields)
    else:
        key = store.call(
            "POST",
            "/appStoreVersions",
            "appStoreVersions",
            attributes={"platform": store.platform, **fields},
            relationships={"app": link("apps", APP)},
        )["id"]
    store.call("PATCH", f"/appStoreVersions/{key}/relationships/build", "builds", id=found)
    if texts:
        for page in store.get(f"/appStoreVersions/{key}/appStoreVersionLocalizations?limit=50"):
            locale = page["attributes"]["locale"]
            if locale not in texts:
                stop(f"assets/store has no file for {locale}, and the page in the store has this language.")
            store.call(
                "PATCH",
                f"/appStoreVersionLocalizations/{page['id']}",
                "appStoreVersionLocalizations",
                id=page["id"],
                attributes={"whatsNew": texts[locale]},
            )
    print(f"Version {number} has the build {build}")
    return key


def refused(store, version):
    """Finds the submission that a reviewer refused with this version in it."""
    for submission in store.submissions("UNRESOLVED_ISSUES"):
        for item in store.get(f"/reviewSubmissions/{submission['id']}/items?include=appStoreVersion&limit=50"):
            linked = item["relationships"].get("appStoreVersion", {}).get("data")
            if linked and linked["id"] == version:
                return submission["id"], item
    return None, None


def review(store, number, build):
    version = draft(store, number, build)
    submission, item = refused(store, version)
    if item:
        # Apple keeps a refused version in its submission, and takes it in no other one.
        if item["attributes"]["state"] == "REJECTED":
            store.call(
                "PATCH",
                f"/reviewSubmissionItems/{item['id']}",
                "reviewSubmissionItems",
                id=item["id"],
                attributes={"resolved": True},
            )
    else:
        opened = store.submissions("READY_FOR_REVIEW") or [
            store.call(
                "POST",
                "/reviewSubmissions",
                "reviewSubmissions",
                attributes={"platform": store.platform},
                relationships={"app": link("apps", APP)},
            )
        ]
        submission = opened[0]["id"]
        store.call(
            "POST",
            "/reviewSubmissionItems",
            "reviewSubmissionItems",
            relationships={
                "reviewSubmission": link("reviewSubmissions", submission),
                "appStoreVersion": link("appStoreVersions", version),
            },
        )
    store.call(
        "PATCH",
        f"/reviewSubmissions/{submission}",
        "reviewSubmissions",
        id=submission,
        attributes={"submitted": True},
    )
    print(f"Version {number} is on its way to the review")


def main(words):
    match words:
        case ["ready", app] if app in PLATFORMS:
            work = ready
        case ["draft", app, build] if app in PLATFORMS and build.isdigit():
            work = draft
        case ["review", app, build] if app in PLATFORMS and build.isdigit():
            work = review
        case _:
            sys.exit(__doc__)
    number = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    work(Store(PLATFORMS[app]), number, *words[2:])


if __name__ == "__main__":
    main(sys.argv[1:])
