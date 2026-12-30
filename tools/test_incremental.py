import hashlib
import tempfile
import unittest
from pathlib import Path

import incremental as inc


class IncrementalTests(unittest.TestCase):
    def test_current_catalogs_fit_the_reader_before_compiling(self):
        # Count every identity, including variants sharing a single WASM.
        groups = {}
        for folder, rows in inc.repo.release_packages(inc.repo.author_packages()):
            group = inc.repo.catalog_group(folder, rows)
            groups.setdefault(group, {}).update((row["id"], row) for row in rows)
        for group, entries in groups.items():
            self.assertLessEqual(len(entries), inc.repo.MAX_RELEASES, group or "main")
            for sid, row in entries.items():
                for dependency in row.get("dependencies", []):
                    self.assertTrue(dependency in entries, f"{sid} needs {dependency} in {group or 'main'}")
                for requirement in row.get("requirements", []):
                    version = entries[requirement["id"]]["version"]
                    self.assertGreaterEqual(version, requirement["min_version"], sid)
                    if requirement.get("max_version") is not None:
                        self.assertLessEqual(version, requirement["max_version"], sid)
        self.assertIn("org.omnira.local.archive.screen.media", groups[""])

    def test_matrix(self):
        self.assertEqual([inc.workers(n) for n in (0, 1, 5, 6, 30, 31, 100, 101)],
                         [1, 1, 1, 2, 2, 4, 4, 8])

    def test_reuse_recovers_untyped_bytes_only_for_matching_package(self):
        raw = b"\0asm\x01\0\0\0"
        rows = [{"id": "org.example.reader", "supported_types": ["manga"]}]
        data = inc.repo.packaged_wasm(raw, rows)
        entry = {"size": len(raw), "sha256": hashlib.sha256(data).hexdigest()}
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "guest.wasm"
            self.assertIsNone(inc.restore(path, rows, entry))
            path.write_bytes(data)
            self.assertEqual(inc.restore(path, rows, entry), raw)
            self.assertIsNone(inc.restore(path, rows, dict(entry, size=len(data))))
            self.assertIsNone(inc.restore(path, rows, [{"bad": True}]))
            self.assertIsNone(inc.restore(path, [dict(rows[0], supported_types=["novel"])], entry))
            path.write_bytes(data + b"x")
            self.assertIsNone(inc.restore(path, rows, entry))
    def test_one_edit_retains_verified_sibling_and_drops_removed_package(self):
        import json
        import os
        from contextlib import chdir
        from unittest.mock import patch
        raw = b"\0asm\x01\0\0\0"
        ids = ["org.example.one", "org.example.two", "org.example.three"]
        guests = [(Path("/source"), [{"id": sid, "supported_types": ["manga"]}]) for sid in ids]
        with tempfile.TemporaryDirectory() as tmp, chdir(tmp), patch.dict(
                os.environ, GITHUB_SHA="a"*40, GITHUB_OUTPUT="outputs", GITHUB_EVENT_NAME="push"), \
                patch.object(inc.repo, "author_packages", return_value=[]), \
                patch.object(inc.repo, "release_packages", return_value=guests) as packages, \
                patch.object(inc.repo, "catalog_group", return_value=""), \
                patch.object(inc, "affected", return_value={ids[0]}):
            Path("repo/wasm").mkdir(parents=True)
            Path("batches/guest-0").mkdir(parents=True)
            Path("planned").mkdir()
            rows = []
            for _, meta in guests:
                sid = meta[0]["id"]
                body = inc.repo.packaged_wasm(raw, meta)
                Path(f"repo/wasm/{sid}.wasm").write_bytes(body)
                Path(f"batches/guest-0/{sid}.wasm").write_bytes(raw)
                rows.append({"id": sid, "version": 1, "sha256": hashlib.sha256(body).hexdigest()})
            Path("repo/index.min.json").write_text(json.dumps({"repo_version": 1, "sources": rows}))
            inc.record(1)
            Path("repo").rename("previous")
            Path("planned").rmdir()
            Path("batches").rename("old")
            packages.return_value = guests[:2]
            inc.plan()
            self.assertEqual(json.loads(Path("planned/build.json").read_text()), ids[:1])
            Path("batches/guest-0").mkdir(parents=True)
            inc.merge()
            self.assertEqual(list(inc.repo.shard_files(Path("batches"), 1)), [ids[1] + ".wasm"])
            with self.assertRaises(FileExistsError):
                inc.merge()
