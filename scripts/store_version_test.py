#!/usr/bin/env python3
"""Tests store_version.py with a store on this computer, and a key that is made for the test."""

import contextlib
import io
import json
import subprocess
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

import store_version as script

BUILD = "202701021200"


class FakeStore(BaseHTTPRequestHandler):
    """Keeps what the script changes, and answers as Apple does."""

    def reset(self=None):
        store = FakeStore
        store.versions, store.states, store.pages = [], ["VALID"], ["en-US", "ar-SA"]
        store.submissions, store.items, store.writes, store.failures = [], {}, [], 0
        store.queries = []

    def log_message(self, *_):
        pass

    def answer(self, data, code=200):
        self.send_response(code)
        self.end_headers()
        self.wfile.write(json.dumps({"data": data}).encode())

    def do_GET(self):
        url = urlsplit(self.path)
        query = {name: values[0] for name, values in parse_qs(url.query).items()}
        FakeStore.queries.append((url.path, query))
        if FakeStore.failures:
            FakeStore.failures -= 1
            return self.answer(None, 503)
        if url.path.endswith("/appStoreVersions"):
            return self.answer(self.versions)
        if url.path == "/builds":
            state = self.states.pop(0) if len(self.states) > 1 else self.states[0]
            return self.answer([{"id": "build", "attributes": {"processingState": state}}] if state else [])
        if url.path.endswith("/appStoreVersionLocalizations"):
            return self.answer([{"id": "page-" + name, "attributes": {"locale": name}} for name in self.pages])
        if url.path == "/reviewSubmissions":
            return self.answer([each for each in self.submissions if each["state"] in query["filter[state]"]])
        return self.answer(self.items[url.path.split("/")[2]])

    def write(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))["data"]
        FakeStore.writes.append((self.command, self.path, body))
        if self.command == "POST":
            return self.answer({"id": "new-" + body["type"]}, 201)
        if self.path.endswith("/relationships/build"):
            self.send_response(204)
            return self.end_headers()
        return self.answer({"id": body["id"]})

    do_POST = do_PATCH = write


def version(number, state, key="version"):
    return {"id": key, "attributes": {"versionString": number, "appVersionState": state}}


class StoreVersion(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        script.KEYS = script.TEXTS = Path(folder.name)
        new = ["openssl", "genpkey", "-algorithm", "EC", "-pkeyopt", "ec_paramgen_curve:P-256"]
        subprocess.run([*new, "-out", script.KEYS / "api-key.p8"], check=True, capture_output=True)
        (script.KEYS / "api-key-id.txt").write_text("key\n")
        (script.KEYS / "api-issuer-id.txt").write_text("issuer\n")
        for locale in ("en-US", "ar-SA"):
            text = {"locale": locale, "new": {"0.3.0": "New in " + locale, "other": "Fixes in " + locale}}
            (script.TEXTS / f"{locale}.json").write_text(json.dumps(text))
        server = HTTPServer(("127.0.0.1", 0), FakeStore)
        cls.addClassCleanup(server.server_close)
        cls.addClassCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        script.HOST = f"http://127.0.0.1:{server.server_port}"
        script.PAUSE = 0

    def setUp(self):
        FakeStore.reset()
        script.WAIT = 60

    def run_script(self, work, *words, platform="IOS"):
        with contextlib.redirect_stdout(io.StringIO()):
            return work(script.Store(platform), *words)

    def stops(self, text, work, *words):
        with self.assertRaises(SystemExit) as end:
            self.run_script(work, *words)
        self.assertIn(text, str(end.exception.code))
        self.assertEqual(FakeStore.writes, [])

    def paths(self):
        return [(method, path) for method, path, _ in FakeStore.writes]

    def test_the_first_version_takes_the_open_draft_and_no_news(self):
        FakeStore.versions = [version("0.1.1", "PREPARE_FOR_SUBMISSION")]
        self.run_script(script.draft, "0.2.0", BUILD)
        self.assertEqual(
            self.paths(),
            [("PATCH", "/appStoreVersions/version"), ("PATCH", "/appStoreVersions/version/relationships/build")],
        )
        fields = FakeStore.writes[0][2]["attributes"]
        self.assertEqual(fields, {"versionString": "0.2.0", "releaseType": "MANUAL"})
        self.assertEqual(FakeStore.writes[1][2], {"type": "builds", "id": "build"})

    def test_a_later_version_is_made_with_its_news_in_each_language(self):
        FakeStore.versions = [version("0.2.0", "READY_FOR_DISTRIBUTION")]
        self.run_script(script.draft, "0.3.0", BUILD, platform="MAC_OS")
        method, path, body = FakeStore.writes[0]
        self.assertEqual((method, path), ("POST", "/appStoreVersions"))
        self.assertEqual(
            body["attributes"], {"platform": "MAC_OS", "versionString": "0.3.0", "releaseType": "MANUAL"}
        )
        self.assertEqual(
            {body["id"]: body["attributes"]["whatsNew"] for _, _, body in FakeStore.writes[2:]},
            {"page-en-US": "New in en-US", "page-ar-SA": "New in ar-SA"},
        )

    def test_it_waits_for_exactly_this_build(self):
        FakeStore.versions = [version("0.2.0", "PREPARE_FOR_SUBMISSION")]
        FakeStore.states = [None, "PROCESSING", "VALID"]
        self.run_script(script.draft, "0.2.0", BUILD, platform="MAC_OS")
        asked = [query for path, query in FakeStore.queries if path == "/builds"]
        self.assertEqual(len(asked), 3)
        self.assertEqual(asked[0]["filter[version]"], BUILD)
        self.assertEqual(asked[0]["filter[preReleaseVersion.version]"], "0.2.0")
        self.assertEqual(asked[0]["filter[preReleaseVersion.platform]"], "MAC_OS")

    def test_it_stops_when_the_build_does_not_come(self):
        FakeStore.versions = [version("0.2.0", "PREPARE_FOR_SUBMISSION")]
        FakeStore.states = ["PROCESSING"]
        script.WAIT = -1
        self.stops("PROCESSING", script.draft, "0.2.0", BUILD)

    def test_it_stops_when_apple_refuses_the_build(self):
        FakeStore.versions = [version("0.2.0", "PREPARE_FOR_SUBMISSION")]
        FakeStore.states = ["INVALID"]
        self.stops("INVALID", script.draft, "0.2.0", BUILD)

    def test_it_changes_nothing_while_a_version_waits(self):
        for state in ("WAITING_FOR_REVIEW", "IN_REVIEW", "PENDING_DEVELOPER_RELEASE", "READY_FOR_REVIEW"):
            FakeStore.versions = [version("0.2.0", state)]
            self.stops(state, script.review, "0.3.0", BUILD)

    def test_it_stops_when_the_version_is_in_the_store(self):
        FakeStore.versions = [version("0.3.0", "READY_FOR_DISTRIBUTION")]
        self.stops("already in the store", script.ready, "0.3.0")

    def test_a_version_without_news_of_its_own_gets_the_text_for_small_ones(self):
        FakeStore.versions = [version("0.2.0", "READY_FOR_DISTRIBUTION")]
        texts = self.run_script(script.ready, "0.4.0")[1]
        self.assertEqual(texts, {"en-US": "Fixes in en-US", "ar-SA": "Fixes in ar-SA"})

    def test_a_short_failure_of_the_store_does_not_stop_it(self):
        FakeStore.versions, FakeStore.failures = [version("0.2.0", "PREPARE_FOR_SUBMISSION")], 2
        self.assertEqual(self.run_script(script.ready, "0.2.0")[0]["id"], "version")

    def test_a_review_gets_a_new_submission(self):
        FakeStore.versions = [version("0.2.0", "PREPARE_FOR_SUBMISSION")]
        self.run_script(script.review, "0.2.0", BUILD, platform="MAC_OS")
        made, item, sent = FakeStore.writes[2:]
        self.assertEqual(made[2]["attributes"], {"platform": "MAC_OS"})
        self.assertEqual(item[2]["relationships"]["appStoreVersion"]["data"]["id"], "version")
        self.assertEqual(sent[:2], ("PATCH", "/reviewSubmissions/new-reviewSubmissions"))
        self.assertEqual(sent[2]["attributes"], {"submitted": True})

    def test_a_refused_version_goes_back_in_its_submission(self):
        FakeStore.versions = [version("0.2.0", "REJECTED")]
        FakeStore.submissions = [{"id": "old", "state": "UNRESOLVED_ISSUES"}]
        linked = {"appStoreVersion": {"data": {"id": "version"}}}
        FakeStore.items = {"old": [{"id": "item", "attributes": {"state": "REJECTED"}, "relationships": linked}]}
        self.run_script(script.review, "0.2.0", BUILD)
        self.assertEqual(
            self.paths()[2:], [("PATCH", "/reviewSubmissionItems/item"), ("PATCH", "/reviewSubmissions/old")]
        )

    def test_only_a_review_sends_the_version(self):
        FakeStore.versions = [version("0.2.0", "PREPARE_FOR_SUBMISSION")]
        self.run_script(script.draft, "0.2.0", BUILD)
        self.assertFalse([path for _, path in self.paths() if "reviewSubmission" in path])


if __name__ == "__main__":
    unittest.main()
