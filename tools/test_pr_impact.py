"""Offline source-PR examples. No GitHub token, checkout, Rust build or host."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import build_repo as repo
import pr_impact as pr


DIRECT = "sources/novels/en/direct"
INK = "sources/manga/en/ink"
SHOW = "sources/video/series/ar/show"
ANIME = "sources/video/anime/ja/film"


class ImpactTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.old = self.root / "base"
        self.new = self.root / "candidate"
        self.old.mkdir()
        (self.old / "Cargo.toml").write_text(
            '[workspace]\n[workspace.dependencies]\n'
            'extract = { package = "frame", path = "extractors/frame" }\n'
            'sdk = { path = "sdk" }\n', encoding="utf-8")
        for folder, name, deps in [
            ("sdk", "sdk", ""),
            ("extractors/frame", "frame", "[dependencies]\nsdk.workspace = true"),
            ("templates/site", "site", '[target.\'cfg(unix)\'.build-dependencies]\nextract.workspace = true'),
            (DIRECT, "direct", "[dependencies]\nsdk.workspace = true"),
            (INK, "ink", '[dependencies]\nfactory={package="site",path="../../../../templates/site"}'),
            (SHOW, "show", "[dependencies]\nsdk.workspace = true"),
        ]:
            path = self.old / folder
            path.mkdir(parents=True)
            (path / "Cargo.toml").write_text(f'[package]\nname="{name}"\n{deps}\n', encoding="utf-8")
        for folder, rows in [
            (DIRECT, self.identity("direct", "en", "novel")),
            (INK, self.identity("ink", "en", "manga") + "\n[[variants]]\n"
             + self.identity("ink.zh", "zh", "manhua") + 'cover_origins=["https://images.example.org"]\n'),
            (SHOW, self.identity("show", "ar", "series")
             + 'requirements=[{id="example.ink.zh",min_version=1}]\n'),
        ]:
            (self.old / folder / "source.toml").write_text(rows, encoding="utf-8")
        shutil.copytree(self.old, self.new)

    @staticmethod
    def identity(name, lang, kind):
        return (f'id="example.{name}"\nname="Fixture"\nlang="{lang}"\n'
                f'version=1\nsupported_types=["{kind}"]\norigins=["https://example.org"]\n')

    def impact(self, *paths):
        return pr.plan(pr.Project(self.old), pr.Project(self.new), list(paths))

    def scaffold(self):
        members = ('"sdk", "templates/*", "extractors/*", "sources/novels/*/*", '
                   '"sources/manga/*/*", "sources/video/series/*/*", "sources/es/classic"')
        lock = 'version=4\n' + ''.join(
            f'[[package]]\nname="{name}"\nversion="0.0.0"\n'
            for name in ("sdk", "frame", "site", "direct", "ink", "show", "classic"))
        for root in (self.old, self.new):
            # An existing untyped guest references the variant by ID. Its
            # own user must follow it into the selection without a file edit.
            legacy = root / "sources/es/classic"
            legacy.mkdir(parents=True)
            (legacy / "Cargo.toml").write_text('[package]\nname="classic"\n', encoding="utf-8")
            (legacy / "source.toml").write_text(
                'id="example.classic"\nname="Classic"\nlang="es"\nversion=1\n'
                'origins=["https://example.org"]\ndependencies=["example.film.zh"]\n', encoding="utf-8")
            with (root / DIRECT / "source.toml").open("a", encoding="utf-8") as manifest:
                manifest.write('dependencies=["example.classic"]\n')
            config = root / "Cargo.toml"
            extra = ', "sources/video/anime/*/*"' if root == self.new else ''
            body = config.read_text(encoding="utf-8").replace(
                "[workspace]", f'[workspace]\nmembers=[{members}{extra}]')
            config.write_text(body + '\n[profile.release]\nlto=true\n', encoding="utf-8")
            (root / "Cargo.lock").write_text(lock, encoding="utf-8")
        folder = self.new / ANIME
        folder.mkdir(parents=True)
        (folder / "Cargo.toml").write_text(
            '[package]\nname="film"\nversion="1.0.0"\n[dependencies]\nsdk.workspace=true\n',
            encoding="utf-8")
        (folder / "source.toml").write_text(
            'draft=true\n' + self.identity("film", "ja", "anime") + '\n[[variants]]\n'
            + self.identity("film.zh", "zh", "movie").replace('["movie"]', '["movie","series"]'),
            encoding="utf-8")
        with (self.new / "Cargo.lock").open("a", encoding="utf-8") as output:
            output.write('[[package]]\nname="film"\nversion="1.0.0"\ndependencies=["sdk"]\n')

    def test_first_category_member_follows_variants_and_untyped_legacy_users(self):
        self.scaffold()
        paths = ("Cargo.toml", "Cargo.lock", f"{ANIME}/Cargo.toml", f"{ANIME}/source.toml")
        impact = self.impact(*paths)
        self.assertFalse(impact["full"] or impact["tools"] or impact["sdk"])
        self.assertEqual(impact["crates"], ["classic", "direct", "film"])
        self.assertEqual(impact["ids"], ["example.classic", "example.direct",
                                         "example.film", "example.film.zh"])
        self.assertEqual(set(impact["labels"]), {
            "lang:en", "lang:es", "lang:ja", "lang:zh", "media:anime", "media:movie",
            "media:series", "media:novel", "media:unspecified", "review:permissions"})
        self.assertTrue(impact["review"])
        sdk = self.impact(*paths, "sdk/src/lib.rs")
        self.assertTrue(sdk["full"] and sdk["sdk"] and sdk["review"])
        self.assertIn("review:sdk", sdk["labels"])

    def test_literal_member_and_multiple_guests_in_a_new_category(self):
        self.scaffold()
        root = self.new / "Cargo.toml"
        config = root.read_text(encoding="utf-8")
        root.write_text(config.replace("sources/video/anime/*/*", ANIME), encoding="utf-8")
        self.assertFalse(self.impact("Cargo.toml", "Cargo.lock")["full"])
        root.write_text(config, encoding="utf-8")
        second = self.new / "sources/video/anime/en/shorts"
        second.mkdir(parents=True)
        (second / "Cargo.toml").write_text(
            '[package]\nname="shorts"\nversion="1.0.0"\n', encoding="utf-8")
        (second / "source.toml").write_text(self.identity("shorts", "en", "anime"), encoding="utf-8")
        self.assertTrue(self.impact("Cargo.toml", "Cargo.lock")["full"])
        with (self.new / "Cargo.lock").open("a", encoding="utf-8") as output:
            output.write('[[package]]\nname="shorts"\nversion="1.0.0"\n')
        impact = self.impact("Cargo.toml", "Cargo.lock")
        self.assertFalse(impact["full"])
        self.assertEqual(impact["crates"], ["classic", "direct", "film", "shorts"])

    def test_membership_cannot_mask_workspace_or_lock_changes(self):
        self.scaffold()
        root, lock = self.new / "Cargo.toml", self.new / "Cargo.lock"
        config = root.read_text(encoding="utf-8")
        records = lock.read_text(encoding="utf-8")
        for candidate in (
            config.replace("lto=true", "lto=1"),
            config.replace("[workspace]", '[workspace]\nexclude=["sdk"]'),
            config.replace("[workspace]", '[workspace]\nunknown=true'),
            config.replace('path = "extractors/frame"', 'path = "sdk"'),
            config.replace('"templates/*", ', ''),
            config.replace("sources/video/anime/*/*", "sources/video/*/*/*"),
            config.replace("sources/video/anime/*/*", "sources/video/../video/anime/*/*"),
            config.replace('"sources/video/anime/*/*"', f'"sources/video/anime/*/*", "{ANIME}"'),
        ):
            with self.subTest(config=candidate):
                root.write_text(candidate, encoding="utf-8")
                self.assertTrue(self.impact("Cargo.toml", "Cargo.lock")["full"])
        root.write_text(config, encoding="utf-8")
        for candidate in (
            records.replace("version=4", "version=3"),
            records.replace('name="site"', 'name="site"\ndependencies=["sdk"]'),
            records.replace('version="1.0.0"', 'version="2.0.0"'),
            records + 'source="registry+fixture"\n',
            records + '[[package]]\nname="film"\nversion="1.0.0"\n',
        ):
            with self.subTest(records=candidate):
                lock.write_text(candidate, encoding="utf-8")
                self.assertTrue(self.impact("Cargo.toml", "Cargo.lock")["full"])

    def test_single_source_case_and_local_only_lock_do_not_select_workspace(self):
        (self.new / "Cargo.lock").write_text('[[package]]\nname="direct"\nversion="1"\n', encoding="utf-8")
        for path in (f"{DIRECT}/src/lib.rs", "tools/cases/direct.json", "Cargo.lock"):
            impact = self.impact(path)
            self.assertEqual(impact["crates"], ["direct"])
            self.assertEqual(impact["ids"], ["example.direct"])
            self.assertEqual(impact["labels"], ["lang:en", "media:novel"])
            self.assertFalse(impact["review"] or impact["full"])
        (self.new / "Cargo.lock").write_text(
            '[[package]]\nname="other"\nversion="1"\nsource="registry+fixture"\n', encoding="utf-8")
        self.assertTrue(self.impact("Cargo.lock")["full"])

    def test_literal_rust_imports_extend_old_and_new_dependency_graphs(self):
        before, after = pr.Project(self.old), pr.Project(self.new)
        def readers(*args):
            self.assertIn("-l", args)
            self.assertIn("--no-textconv", args)
            if args[-3] == "base":
                return f"base:{DIRECT}/src/lib.rs\0".encode()
            return f"proposed:{SHOW}/src/module.rs\0".encode()
        with patch.object(pr, "git", side_effect=readers):
            impact = pr.plan(before, after, ["extractors/frame/src/reference.rs"],
                             revisions=("base", "proposed"))
        self.assertFalse(impact["full"])
        self.assertEqual(impact["crates"], ["direct", "frame", "ink", "show", "site"])

    def test_import_through_an_unowned_shared_module_fails_wide(self):
        with patch.object(pr, "git", return_value=b"base:templates/shared/reader.rs\0"):
            impact = pr.plan(pr.Project(self.old), pr.Project(self.new),
                             ["extractors/frame/src/reference.rs"], revisions=("base", "proposed"))
        self.assertTrue(impact["full"])
        self.assertIn("direct", impact["crates"])

    def test_previous_factory_and_extractor_dependents_include_variant_requirements(self):
        (self.new / INK / "Cargo.toml").write_text('[package]\nname="ink"\n', encoding="utf-8")
        impact = self.impact("extractors/frame/src/lib.rs")
        self.assertEqual(impact["crates"], ["frame", "ink", "show", "site"])
        self.assertEqual(impact["ids"], ["example.ink", "example.ink.zh", "example.show"])
        self.assertEqual(set(impact["labels"]), {"lang:ar", "lang:en", "lang:zh",
                                                 "media:manga", "media:manhua", "media:series"})
        self.assertFalse(impact["review"])
        self.assertEqual(self.impact("templates/site/src/lib.rs")["crates"], ["ink", "show", "site"])

    def test_new_variant_grant_and_cover_to_content_promotion_require_review(self):
        path = f"{INK}/source.toml"
        previous = (self.old / path).read_text(encoding="utf-8")
        primary, variant = previous.split("[[variants]]")
        (self.new / path).write_text(primary + "[[variants]]" + variant.replace(
            'origins=["https://example.org"]', 'origins=["https://images.example.org"]'), encoding="utf-8")
        impact = self.impact(path)
        self.assertTrue(impact["review"])
        self.assertIn("review:permissions", impact["labels"])
        report = "\n".join(pr.describe(pr.Project(self.old), pr.Project(self.new), impact))
        self.assertIn("example.ink.zh: + origins https://images.example.org", report)
        self.assertNotIn("example.ink: + origins", report)
        (self.new / path).write_text(primary, encoding="utf-8")
        self.assertFalse(self.impact(path)["review"])
        (self.new / path).write_text(previous + "\n[[variants]]\n"
                                     + self.identity("new", "ko", "manhwa"), encoding="utf-8")
        self.assertTrue(self.impact(path)["review"])
        self.assertIn("media:manhwa", self.impact(path)["labels"])

    def test_sdk_is_full_and_compatibility_requires_a_trusted_cli(self):
        impact = self.impact("sdk/src/protocol.rs")
        self.assertTrue(impact["full"] and impact["sdk"] and impact["review"])
        self.assertEqual(impact["crates"], ["direct", "frame", "ink", "sdk", "show", "site"])
        with patch.dict(pr.source.PINS, {"sha256": {}}), patch.object(pr, "summary"), \
                patch.object(pr.source, "resolve_cli") as resolve:
            with self.assertRaisesRegex(ValueError, "approved standalone CLI"):
                pr.compatibility(self.new, {}, {}, required=True)
            resolve.assert_not_called()

    @staticmethod
    def inspection(sid, artifact, version, contracts, legacy):
        data = artifact.read_bytes()
        features = [{"id": name, "version": 1, "required": True} for name in contracts]
        report = {"manifest": {"id": sid, "version": version}, "compatible": True,
                  "abi": 1, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest(),
                  "negotiation": {"enabled": features, "skipped": []}}
        if legacy:
            report["target"] = {
                "scope": "declaredContractsOnly", "executedOnTarget": False, "legacy": True,
                "abi": 1, "abiMatches": True, "compatible": not features,
                "sources": [{"source": sid, "compatible": not features, "requiresVariantSelection": False,
                             "missingRequired": features, "needsFallback": [], "enabled": []}]}
        failed = bool(legacy and features)
        return subprocess.CompletedProcess([], int(failed), json.dumps(report).encode(),
                                           pr.LEGACY_REJECTION + b"\n" if failed else b"")

    def test_pre_types_movie_replays_both_pinned_releases_across_folder_move(self):
        sid = "org.omnira.en.internetarchive.movies"
        old, new = self.old / "movie.wasm", self.new / "movie.wasm"
        cases = {}
        for version, artifact in enumerate((old, new), 1):
            artifact.write_bytes(f"fixture{version}".encode())
            base = "sources" if version == 1 else "sources/video/movies"
            folder = artifact.parent / base / "en/internetarchive_movies"
            folder.mkdir(parents=True)
            (folder / "Cargo.toml").write_text('[package]\nname="movie"\n', encoding="utf-8")
            text = (f'id="{sid}"\nname="Movie"\nlang="en"\nversion={version}\n'
                    'origins=["https://example.org"]\n')
            if version == 2:
                text += 'supported_types=["movie"]\n'
            (folder / "source.toml").write_text(text, encoding="utf-8")
            suite = {"version": 1, "source": sid, "cases": [
                {"name": "identity", "request": {"op": "manifest"},
                 "expect": {"kind": "manifest", "manifest": {"id": sid, "version": version}}},
                {"name": "listing", "request": {"op": "listings"},
                 "expect": {"kind": "listings", "listings": []}}]}
            cases[artifact] = folder / "cases.json"
            cases[artifact].write_text(json.dumps(suite), encoding="utf-8")

        generic = ("source.content", "source.resolve")
        movie = (*generic, "source.playback_index")
        hosts = {"commands": ["inspect"], "hostContracts": [
            {"id": name, "version": 1} for name in (*movie, "source.playback_links")]}
        features = {old: movie, new: movie}

        def inspect(args, **kwargs):
            artifact = Path(args[2])
            self.assertEqual(args[3:5], ["--source", sid])
            return self.inspection(sid, artifact, 1 if artifact == old else 2,
                                   features[artifact], args[5:] == ["--target-host", "legacy"])

        seen = []

        def replay(args):
            path = Path(args[args.index("--cases") + 1])
            artifact = Path(args[args.index("--artifact") + 1])
            seen.append((args[0], artifact, path, json.loads(path.read_bytes())))
            return 0

        with pr.checkout(self.old), patch.dict(pr.source.PINS, {"sha256": {"fixture": "pin"}}), \
                patch.object(pr.source, "target", return_value="fixture"), \
                patch.object(pr.source, "resolve_cli", return_value=("cli", hosts, "pin")), \
                patch.object(pr.source, "require_binary") as authenticate, \
                patch.object(pr.subprocess, "run", side_effect=inspect) as process, \
                patch.object(pr.source, "run", side_effect=replay):
            pr.compatibility(self.new, {sid: old}, {sid: new}, required=False)
            self.assertEqual(authenticate.call_count, 4)
            self.assertEqual(process.call_count, 4)
            self.assertEqual([(op, path) for op, path, _, _ in seen],
                             [("test", new), ("test", old), ("compare", new)])
            for _, artifact, path, replayed in seen[:2]:
                self.assertEqual(path, cases[artifact])
                self.assertEqual(replayed, json.loads(path.read_bytes()))
                self.assertEqual(replayed["cases"][0]["expect"]["manifest"]["version"],
                                 1 if artifact == old else 2)
            expected = json.loads(cases[new].read_bytes())
            self.assertEqual(expected["cases"][0]["expect"]["manifest"].pop("version"), 2)
            self.assertEqual(seen[2][3], expected)
            self.assertFalse(seen[2][2].exists())
            for baseline in ((), generic, (*generic, "source.playback_links")):
                features[old] = baseline
                with self.assertRaisesRegex(ValueError, "Legacy compatibility"):
                    pr.compatibility(self.new, {sid: old}, {sid: new}, required=False)
            with self.assertRaisesRegex(ValueError, "Legacy compatibility"):
                pr.compatibility(self.new, {}, {sid: new}, required=False)
            features[old] = features[new] = generic
            with self.assertRaisesRegex(ValueError, "Legacy compatibility"):
                pr.compatibility(self.new, {sid: old}, {sid: new}, required=False)
            self.assertEqual(len(seen), 3)

    def test_pre_move_novel_uses_its_own_tools_fixture(self):
        folder = self.old / "sources/en/direct"
        folder.parent.mkdir(parents=True)
        (self.old / DIRECT).rename(folder)
        for root in (self.old, self.new):
            fixture = root / "tools/cases/direct.json"
            fixture.parent.mkdir(parents=True)
            fixture.write_text('{"source":"example.direct"}', encoding="utf-8")
            self.assertEqual(pr.guest_inputs(root, "example.direct")[1], fixture)

    def test_review_ireader_identity_hints_and_match_the_compiled_guest(self):
        path = f"{DIRECT}/source.toml"
        hints = ["38", "7557029473695664746"]
        with (self.new / path).open("a", encoding="utf-8") as manifest:
            manifest.write(f"ireader_ids={json.dumps(hints)}\n")
        project = pr.Project(self.new)
        row = project.rows["example.direct"]
        change = self.impact(path)
        self.assertTrue(change["review"])
        self.assertIn("ireader_ids", "\n".join(pr.describe(pr.Project(self.old), project, change)))
        guest = self.new / "direct.wasm"
        guest.write_bytes(b"candidate")
        cli = ("cli", {"commands": ["inspect"]}, "pin")
        proc = self.inspection(row["id"], guest, 1, (), True)
        report = json.loads(proc.stdout)
        with patch.object(pr.source, "require_binary"), patch.object(pr.subprocess, "run", return_value=proc):
            for value in [None, [38], hints[:1], [*hints, "99"], hints[::-1]]:
                if value is not None:
                    proc.stdout = json.dumps({**report, "ireaderIds": value}).encode()
                with self.subTest(value=value), self.assertRaisesRegex(ValueError, "IReader"):
                    pr.legacy_outcome(cli, row, guest)
            proc.stdout = json.dumps({**report, "ireaderIds": hints}).encode()
            self.assertIsNone(pr.legacy_outcome(cli, row, guest))
            with self.assertRaisesRegex(ValueError, "IReader"):
                pr.legacy_outcome(cli, pr.Project(self.old).rows["example.direct"], guest)

    def test_invalid_ireader_hint_declarations_are_rejected_even_on_drafts(self):
        for ids in [[], "1", ["03"], [True], [38], ["0"], ["-1"], ["1", "1"],
                    ["9223372036854775808"], [str(i) for i in range(1, 10)]]:
            with self.subTest(ids=ids), self.assertRaisesRegex(ValueError, "ireader_ids"):
                repo.source_manifests({"id": "example.direct", "version": 1, "draft": True, "ireader_ids": ids})

    def test_legacy_failure_requires_exact_report_and_current_success(self):
        guest = self.new / "show.wasm"
        guest.write_bytes(b"candidate")
        row = {"id": "example.show", "version": 2, "supported_types": ["series"]}
        playback = ("source.content", "source.resolve", "source.playback_index")
        cli = ("cli", {"commands": ["inspect"], "hostContracts": [
            {"id": name, "version": 1} for name in playback]}, "pin")
        rejected = self.inspection(row["id"], guest, 2, playback, True)
        current = self.inspection(row["id"], guest, 2, playback, False)
        with patch.object(pr.source, "require_binary"), patch.object(pr.subprocess, "run") as run:
            for key, wrong in [
                ("abi", True), ("bytes", 0), ("sha256", "0" * 64), ("compatible", False),
                ("manifest", {"id": "other", "version": 2}), ("manifest", {"id": row["id"], "version": 1}),
                ("target", {}), ("negotiation", {"enabled": [], "skipped": []}),
            ]:
                data = {**json.loads(rejected.stdout), key: wrong}
                run.side_effect = [subprocess.CompletedProcess([], 1, json.dumps(data).encode(), rejected.stderr),
                                   current]
                with self.subTest(field=key), self.assertRaises(ValueError):
                    pr.legacy_outcome(cli, row, guest)
            for bad in [subprocess.CompletedProcess([], 1, rejected.stdout, b"error: invalid guest\n"),
                        subprocess.CompletedProcess([], 2, rejected.stdout, rejected.stderr),
                        subprocess.CompletedProcess([], 0, rejected.stdout, b"")]:
                run.side_effect = [bad, current]
                with self.assertRaises(ValueError):
                    pr.legacy_outcome(cli, row, guest)
            run.side_effect = [rejected, rejected]
            with self.assertRaises(ValueError):
                pr.legacy_outcome(cli, row, guest)
            for kinds in ([], ["novel"], ["novel", "movie"], ["manga"]):
                run.side_effect = [rejected, current]
                with self.assertRaisesRegex(ValueError, "Legacy compatibility"):
                    pr.legacy_outcome(cli, dict(row, supported_types=kinds), guest)
            run.side_effect = [rejected, current]
            with self.assertRaisesRegex(ValueError, "Legacy compatibility"):
                pr.legacy_outcome(cli, dict(row, supported_types=["novel"]), guest, proposed_types=["movie"])
            for sid in pr.NOVELS:
                run.side_effect = [self.inspection(sid, guest, 2, (), True)]
                self.assertIsNone(pr.legacy_outcome(cli, dict(row, id=sid), guest))
                run.side_effect = [self.inspection(sid, guest, 2, playback, True)]
                with self.assertRaisesRegex(ValueError, "Legacy compatibility"):
                    pr.legacy_outcome(cli, dict(row, id=sid), guest)

    def test_release_projection_refuses_changed_assertions_or_unpinned_manifests(self):
        sid = "example.show"
        first, second = self.old / "cases.json", self.new / "cases.json"
        suite = {"source": sid, "version": 1, "cases": [
            {"name": "id", "request": {"op": "manifest"},
             "expect": {"kind": "manifest", "manifest": {"id": sid, "version": 1, "nsfw": False}}}]}
        first.write_text(json.dumps(suite), encoding="utf-8")
        for replacement in ({"version": True}, {"version": 1}, {}, {"version": 2, "nsfw": True}):
            suite["cases"][0]["expect"]["manifest"] = {"id": sid, "nsfw": False, **replacement}
            second.write_text(json.dumps(suite), encoding="utf-8")
            with self.assertRaises(ValueError):
                pr.comparison_cases(sid, ({"version": 1}, first), ({"version": 2}, second),
                                    self.root / "compare.json")

    def test_docs_only_and_mixed_changes_check_relative_links_without_a_build(self):
        path = "sdk/README.md"
        impact = self.impact(path)
        self.assertTrue(impact["docs"])
        self.assertFalse(impact["sdk"] or impact["review"] or impact["crates"] or impact["full"])
        self.assertEqual(self.impact(path, f"{DIRECT}/src/lib.rs")["crates"], ["direct"])
        page = self.new / path
        page.write_text("[local](../Cargo.toml) [remote](https://fixture.invalid/)", encoding="utf-8")
        pr.check_docs(self.new, [path])
        page.write_text("[broken](not-here.md)", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "Markdown link"):
            pr.check_docs(self.new, [path])

    def test_selected_writer_measures_the_packaged_bytes_once_for_both_variants(self):
        impact = self.impact(f"{INK}/src/lib.rs")
        guest = self.root / "guest.wasm"
        guest.write_bytes(b"\0asm\1\0\0\0")
        with patch.object(repo, "compile_source", return_value=guest) as compile_guest, \
                patch.object(repo, "optimize_wasm", side_effect=shutil.copyfile):
            index, files = pr.packages(self.new, self.root / "output", impact)
        self.assertEqual({call.args[0] for call in compile_guest.call_args_list},
                         {self.new / INK, self.new / SHOW})
        self.assertEqual(compile_guest.call_count, 2)
        self.assertEqual(set(files), set(impact["ids"]))
        self.assertEqual(files["example.ink"], files["example.ink.zh"])
        self.assertEqual(len(index["sources"]), 3)
        size = files["example.ink"].stat().st_size
        self.assertGreater(size, guest.stat().st_size)
        self.assertIn(f"| example.ink | 0 | {size} | +{size} |", list(pr.sizes({}, files)))

    def test_untrusted_metadata_never_materializes_python_or_redirects(self):
        tree = b"100644 blob deadbeef 1\ttools/source.py\0" + b"100644 blob abc 1\tCargo.toml\0"
        with patch.object(pr, "git", side_effect=[tree, b"abc blob 1\nx\n"]) as objects:
            pr.read_manifests("merge", self.root / "inputs")
        self.assertEqual(objects.call_args.kwargs["data"], b"abc\n")
        self.assertEqual((self.root / "inputs/Cargo.toml").read_bytes(), b"x")
        self.assertFalse((self.root / "inputs/tools/source.py").exists())
        with patch.object(pr, "git", return_value=b"120000 blob abc 1\tsources/en/x/source.toml\0"):
            with self.assertRaisesRegex(ValueError, "regular workspace"):
                pr.read_manifests("merge", self.root / "invalid")

    def test_new_push_cannot_reuse_an_earlier_review_plan(self):
        with patch.dict(os.environ, BASE_SHA="base", HEAD_SHA="new"), \
                patch.object(pr, "git", return_value=b"merge base old\n"):
            with self.assertRaisesRegex(ValueError, "PR changed"):
                pr.classify()
