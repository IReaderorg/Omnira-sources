import hashlib
import io
import json
import os
import tempfile
import unittest
import zipfile
from contextlib import chdir
from pathlib import Path
from unittest.mock import patch

import incremental as inc
import guest_reuse as reuse


RAW = b"\0asm\x01\0\0\0"
REPO = "sample/sources"
BASE, HEAD = "a" * 40, "b" * 40
RUN = dict(id=12, head_sha=BASE, status="completed", conclusion="failure", event="push",
           head_branch="main", path=".github/workflows/build-and-publish.yml",
           head_repository={"full_name": REPO})


def artifact(files, name="guest-1"):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as archive:
        for path, data in files.items():
            archive.writestr(path, data)
    raw = out.getvalue()
    return dict(id=13, name=name, size_in_bytes=len(raw), expired=False,
                digest="sha256:" + hashlib.sha256(raw).hexdigest(),
                workflow_run=dict(id=12, head_sha=BASE, head_branch="main",
                                  repository_id=1, head_repository_id=1)), raw


class RecoveryTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.enterContext(chdir(tmp.name))
        self.enterContext(patch.dict(os.environ, GITHUB_REPOSITORY=REPO, GITHUB_RUN_ID="14",
                                     GITHUB_SHA=HEAD, GITHUB_OUTPUT="outputs", GITHUB_EVENT_NAME="push",
                                     GITHUB_REF="refs/heads/main", GH_TOKEN="synthetic"))
        self.run_data = dict(RUN)
        self.item, self.data = artifact({"local.one.wasm": RAW, "local.two.wasm": RAW})
        self.enterContext(patch.object(reuse, "metadata", side_effect=self.metadata))
        self.fetch = self.enterContext(patch.object(reuse, "download", side_effect=self.download))
        self.affected = self.enterContext(patch.object(inc, "affected", return_value={"local.changed"}))

    def metadata(self, path):
        if "/runs/12/artifacts" in path:
            return {"artifacts": [self.item]}
        return {"workflow_runs": [self.run_data]}

    def download(self, path, output):
        output.write(self.data)

    def plan(self):
        rows = [(Path("sources") / name, [{"id": "local." + name}]) for name in ("one", "two", "three")]
        rows[1][1].append({"id": "local.changed"})
        with patch.object(inc.repo, "author_packages", return_value=[]), \
             patch.object(inc.repo, "release_packages", return_value=rows):
            inc.plan()
        return json.loads(Path("planned/build.json").read_text())

    def test_partial_failure_skips_only_unchanged_complete_package(self):
        self.assertEqual(self.plan(), ["local.two", "local.three"])
        self.assertEqual(Path("planned/reuse/local.one.wasm").read_bytes(), RAW)
        self.assertFalse(Path("planned/previous.json").exists())
        self.affected.assert_called_once_with(BASE, HEAD)

    def test_digest_mismatch_rebuilds(self):
        self.item["digest"] = "sha256:" + "0" * 64
        self.assertEqual(len(self.plan()), 3)

    def test_untrusted_or_expired_metadata_is_not_used(self):
        for changed in ({"head_branch": "other"}, {"event": "pull_request"},
                        {"path": "other.yml"}, {"head_repository": {"full_name": "fork/sources"}},
                        {"conclusion": "success"}, {"id": 14}):
            self.assertFalse(reuse.trusted(dict(RUN, **changed), REPO, 14))
        self.item["expired"] = True
        self.assertEqual(len(self.plan()), 3)
        self.fetch.assert_not_called()

    def test_incompatible_or_non_ancestor_rebuilds(self):
        self.affected.return_value = None
        self.assertEqual(len(self.plan()), 3)
        self.fetch.assert_not_called()

    def test_network_failure_falls_back_to_compilation(self):
        self.fetch.side_effect = OSError("unavailable")
        self.assertEqual(len(self.plan()), 3)

    def test_never_extract_paths_or_invalid_wasm(self):
        self.item, self.data = artifact({"../local.one.wasm": RAW, "local.one.wasm": b"bad"})
        self.assertEqual(len(self.plan()), 3)
        self.assertFalse(Path("local.one.wasm").exists())

    def test_planned_reuse_survives_another_catalog_failure(self):
        self.item, self.data = artifact({"reuse/local.one.wasm": RAW, "previous.json": b"{}"}, "planned")
        self.assertEqual(self.plan(), ["local.two", "local.three"])
        self.assertFalse(Path("planned/previous.json").exists())

    def test_partial_batch_failure_keeps_verified_siblings(self):
        valid, data = artifact({"local.three.wasm": RAW}, "guest-2")
        valid["id"] = 99
        self.item["digest"] = "sha256:" + "0" * 64
        def fetch(path, out):
            out.write(data if path.endswith("/99/zip") else self.data)
        self.fetch.side_effect = fetch
        def pages(path):
            if "/artifacts?" in path:
                return {"artifacts": [self.item, valid]}
            return {"workflow_runs": [self.run_data]}
        with patch.object(reuse, "metadata", side_effect=pages):
            self.assertEqual(self.plan(), ["local.one", "local.two"])
        self.assertEqual(Path("planned/reuse/local.three.wasm").read_bytes(), RAW)

    def test_failures_before_last_publication_are_skipped(self):
        with patch.object(inc, "previous_inputs", return_value=(set(), {}, BASE)):
            self.assertEqual(len(self.plan()), 3)
        self.fetch.assert_not_called()

    def test_published_input_takes_priority(self):
        rows = [{"id": "local.one"}]
        original = RAW + b"\x00\x02\x01x"
        body = inc.repo.packaged_wasm(original, rows)
        digest = hashlib.sha256(body).hexdigest()
        Path("previous/wasm").mkdir(parents=True)
        Path("previous/wasm/local.one.wasm").write_bytes(body)
        Path("previous/index.min.json").write_text(json.dumps({
            "repo_version": 1, "sources": [dict(rows[0], version=1, sha256=digest)]}))
        entries = {"local.one": {"sha256": digest, "size": len(original)}}
        with patch.object(inc, "previous_inputs", return_value=(set(), entries, None)):
            self.assertEqual(self.plan(), ["local.two", "local.three"])
        self.assertEqual(Path("planned/reuse/local.one.wasm").read_bytes(), original)

    def test_manual_rebuild_never_fetches_artifacts(self):
        with patch.dict(os.environ, GITHUB_EVENT_NAME="workflow_dispatch"):
            self.assertEqual(len(self.plan()), 3)
        self.fetch.assert_not_called()

    def test_published_baseline_survives_later_failure(self):
        old = {"repo_version": 1, "sources": [{"id": "local.one", "version": 1,
                                               "sha256": "a" * 64}]}
        Path("previous").mkdir()
        Path("previous/index.min.json").write_text(json.dumps(old))
        self.plan()
        baseline = json.loads(Path("planned/previous.json").read_text())
        self.assertEqual(baseline["sources"], old["sources"])
        changed = dict(old["sources"][0], sha256="b" * 64)
        with self.assertRaisesRegex(ValueError, "changed WASM"):
            inc.repo.validate_update(baseline, dict(old, sources=[changed]))

    def test_wrong_run_and_forked_artifact_are_rejected(self):
        for mismatch in ({"head_repository_id": 77}, {"id": 99}, {"head_sha": HEAD}):
            origin = dict(self.item["workflow_run"], **mismatch)
            self.assertFalse(reuse.usable(dict(self.item, workflow_run=origin), RUN))

    def test_reference_guests_always_rebuild(self):
        sid = sorted(inc.repo.REFERENCE_GUESTS)[0]
        self.item, self.data = artifact({sid + ".wasm": RAW})
        with patch.object(inc.repo, "author_packages", return_value=[]), \
             patch.object(inc.repo, "release_packages", return_value=[(Path("book"), [{"id": sid}])]):
            inc.plan()
        self.assertEqual(json.loads(Path("planned/build.json").read_text()), [sid])
        self.fetch.assert_not_called()


class BuildInputTests(unittest.TestCase):
    def test_only_plan_edits_can_reuse_earlier_workflow(self):
        before = b"name: release\n  plan:\n    old\n  guests:\n    rust: 1"
        for other, expected in [(before.replace(b"old", b"new"), []),
                                (before.replace(b"rust: 1", b"rust: 2"), [reuse.WORKFLOW])]:
            with patch.object(inc.impact, "git", side_effect=[before, other]):
                self.assertEqual(inc._build_paths([reuse.WORKFLOW], BASE, HEAD, set()), expected)

    def test_changed_reader_includes_old_and_new_consumers(self):
        files = ["templates/family/reader.rs", "tools/build_repo.py"]
        old = BASE + ":sources/en/first/src/lib.rs\0"
        new = HEAD + ":sources/en/second/src/lib.rs\0"
        with patch.object(inc.impact, "git", side_effect=[old.encode(), new.encode()]):
            self.assertEqual(inc._build_paths(files, BASE, HEAD, set()),
                             ["sources/en/first/src/lib.rs", "sources/en/second/src/lib.rs",
                              "tools/build_repo.py"])
