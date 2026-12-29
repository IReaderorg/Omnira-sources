"""Offline package checks with an optional wasm-opt comparison of both release guests."""

import contextlib
import gzip
import hashlib
import io
import json
import os
import shutil
import struct
import subprocess
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest.mock import patch

import build_repo as repo
import new_source
import source

SOURCE_ID = "org.omnira.testsource"
PACKAGE = "source_en_testsource"
BASE = "https://fixture.invalid"


def wasm(payload):
    # An otherwise empty v1 module with a custom section named x. Use a
    # padded two-byte length to exercise section traversal independently.
    size = len(payload) + 2
    return b"\0asm\1\0\0\0\0" + bytes((128 | (size & 127), size >> 7)) + b"\1x" + payload


def chunk(name, body=b""):
    return struct.pack(">I", len(body)) + name + body + struct.pack(">I", zlib.crc32(name + body))


def png(width=1, height=1, *, extra=b"", pixels=None, interlace=0):
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, interlace)
    if pixels is None:
        pixels = b"\x00" * ((1 + 4 * width) * height)
    return (
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + extra
        + chunk(b"IDAT", zlib.compress(pixels)) + chunk(b"IEND")
    )


class CompiledSizeTests(unittest.TestCase):
    """Run after build_repo.py to compare both guests on identical inputs."""

    def test_cinestream_full_home_pages_fit_discovery_budget(self):
        _, package, sid, folder = source.select("org.omnira.local.cinestream")
        guest = repo.target_directory() / "wasm32-unknown-unknown" / "release" / f"{package}.wasm"
        if not guest.is_file():
            self.skipTest("requires the prebuilt CineStream release guest")
        suite = json.loads(repo.bounded_file(folder / "cases.json", 4 * 1024 * 1024))
        self.assertEqual(suite["source"], sid)
        seeds = {case["name"]: case for case in suite["cases"]}
        cases = []
        for section, size, episodes in (("popular", 131_072, 0), ("series", 566_000, 50)):
            seed = seeds[f"{section}-before-playback-setup"]
            reply, = seed["responses"]
            sample, = json.loads(reply["body"])["metas"]
            book, = seed["expect"]["page"]["books"]
            metas, items = [], []
            for i in range(50):
                key, title = f"tt{9100000 + i}", f"{sample['name']} {i}"
                metas.append({
                    "id": key, "type": sample["type"], "name": title, "description": "",
                    "links": [{"category": "actor", "name": f"Credit {j}"} for j in range(30)],
                    "videos": [{"id": f"{key}:1:{n}", "season": 1, "episode": n,
                                "title": f"Episode {n}", "overview": "x" * 70}
                               for n in range(1, episodes + 1)],
                })
                items.append({"kind": sample["type"], "title": title,
                              "key": f"meta/{sample['type']}/{key}.json",
                              "book_url": book["key"].replace(sample["id"], key)})
            # Exercise nested unused metadata as well as the measured byte volume.
            body = {"metas": metas, "hasMore": True}
            padding, extra = divmod(size - len(json.dumps(body)), len(metas))
            self.assertGreaterEqual(padding, 0)
            for i, row in enumerate(metas):
                row["description"] = "x" * (padding + (i < extra))
            cases.append({
                "name": f"full-home-{section}",
                "request": {"op": "discovery", "version": 1, "operation": "query",
                            "query": {"section": seed["request"]["listing_id"]}},
                "responses": [reply | {"body": json.dumps(body)}],
                "expect": {"kind": "discovery", "version": 1,
                           "page": {"items": items, "next_cursor": f"{section}-50"}},
            })
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "cases.json"
            path.write_text(json.dumps(suite | {"cases": cases}), encoding="utf-8")
            # Source catalogs distribute the optimized module. Use the same
            # release step here and keep the sandbox budget unchanged.
            optimized = Path(directory) / "cinestream.wasm"
            repo.optimize_wasm(guest, optimized)
            self.assertEqual(source.run(["test", sid, "--artifact", str(optimized),
                                         "--cases", str(path)]), 0)

    def test_release_guests_shrink_on_disk_and_over_gzip(self):
        optimizer = shutil.which("wasm-opt")
        target = repo.target_directory() / "wasm32-unknown-unknown" / "release"
        guests = [target / f"{pkg}.wasm" for pkg in (PACKAGE, "source_en_freewebnovel")]
        if optimizer is None or not all(path.is_file() for path in guests):
            self.skipTest("requires wasm-opt and both compiled release guests")
        with tempfile.TemporaryDirectory() as folder:
            for guest in guests:
                with self.subTest(guest=guest.name):
                    base = Path(folder) / "baseline.wasm"
                    candidate = Path(folder) / "candidate.wasm"
                    subprocess.run([optimizer, *repo.WASM_OPT_FLAGS, guest, "-o", base], check=True)
                    repo.optimize_wasm(guest, candidate)
                    before = repo.bounded_file(base, repo.MAX_WASM_BYTES)
                    after = repo.bounded_file(candidate, repo.MAX_WASM_BYTES)
                    self.assertLess(len(after), len(before))
                    self.assertLess(len(repo.precompress(after)), len(repo.precompress(before)))


class CliSetupTests(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.src = root / source.BIN
        self.src.write_bytes(b"synthetic cli")
        self.src.chmod(0o700)
        self.digest = hashlib.sha256(self.src.read_bytes()).hexdigest()
        self.tools = root / "checkout" / "tools"
        self.tools.mkdir(parents=True)
        self.dest = self.tools / "bin" / "linux-x86_64" / source.BIN
        self.enterContext(patch.object(source, "TOOLS", self.tools))
        self.enterContext(patch.object(Path, "home", return_value=root / "user"))
        self.enterContext(patch.object(source, "target", return_value="linux-x86_64"))
        self.enterContext(patch.dict(os.environ, {}, clear=True))
        self.pins = {}
        self.enterContext(patch.dict(source.PINS, {"sha256": self.pins}))
        self.enterContext(patch.object(source.shutil, "which", return_value=None))
        self.launch = self.enterContext(patch.object(source.subprocess, "run"))
        self.report = {"name": "omnira-source", "version": source.PINS["version"],
                       "protocol": 1, "abi": 1, "commands": ["test", "inspect"]}
        self.launch.return_value.stdout = json.dumps(self.report).encode()
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))

    def install(self, *args):
        return source.run(["setup", str(self.src), *args])

    def test_one_time_checkout_install_without_path_or_app(self):
        self.assertEqual(self.install("--sha256", self.digest.upper()), 0)
        self.assertEqual(source.resolve_cli(), (self.dest, self.report, self.digest))
        self.assertEqual(self.dest.read_bytes(), self.src.read_bytes())
        self.assertEqual(source.run(["setup"]), 0)
        self.dest.write_bytes(b"changed")
        self.launch.reset_mock()
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            source.resolve_cli()
        self.launch.assert_not_called()

    def test_release_pin_is_sufficient_and_cannot_be_overridden(self):
        self.pins["linux-x86_64"] = self.digest
        with self.assertRaises(ValueError):
            self.install("--sha256", "a" * 64)
        self.launch.assert_not_called()
        self.assertEqual(self.install(), 0)
        self.assertEqual(source.resolve_cli()[0], self.dest)

    def test_missing_or_wrong_digest_never_executes_or_overwrites(self):
        for args in ((), ("--sha256", "abc"), ("--sha256", "a" * 64)):
            with self.subTest(args=args), self.assertRaises(ValueError):
                self.install(*args)
        self.launch.assert_not_called()
        self.assertFalse(self.dest.exists())

    def test_incompatible_upgrade_preserves_previous_tool_and_pin(self):
        self.install("--sha256", self.digest)
        self.src.write_bytes(b"other binary")
        self.launch.return_value.stdout = json.dumps(self.report | {"abi": 2}).encode()
        with self.assertRaisesRegex(ValueError, "Incompatible CLI"):
            self.install("--sha256", hashlib.sha256(self.src.read_bytes()).hexdigest())
        self.launch.return_value.stdout = json.dumps(self.report).encode()
        self.assertEqual(source.resolve_cli()[2], self.digest)

    def test_local_approval_never_applies_to_ci_another_checkout_or_external_path(self):
        self.install("--sha256", self.digest)
        self.launch.reset_mock()
        with patch.dict(os.environ, {"CI": "true"}):
            with self.assertRaisesRegex(ValueError, "No approved SHA-256"):
                source.resolve_cli()
            with self.assertRaises(ValueError):
                self.install("--sha256", self.digest)
        other = self.tools.parent.parent / "other" / "tools"
        with patch.object(source, "TOOLS", other):
            with self.assertRaisesRegex(ValueError, "No approved SHA-256"):
                source.resolve_cli()
        with patch.dict(os.environ, {"OMNIRA_SOURCE_CLI": str(self.src)}):
            with self.assertRaisesRegex(ValueError, "No approved SHA-256"):
                source.resolve_cli()
        self.launch.assert_not_called()

    def test_symlink_does_not_redirect_checkout_installation(self):
        elsewhere = self.src.parent / "elsewhere"
        elsewhere.mkdir()
        with patch.object(source, "redirected", side_effect=lambda p: p == self.tools / "bin"):
            with self.assertRaises(ValueError):
                self.install("--sha256", self.digest)
        self.assertFalse(self.dest.exists())
        self.launch.assert_not_called()


class CliVersionTests(unittest.TestCase):
    def setUp(self):
        directory = self.enterContext(tempfile.TemporaryDirectory())
        self.binary = Path(directory) / source.BIN
        payload = b"synthetic CLI fixture"
        self.digest = hashlib.sha256(payload).hexdigest()
        self.binary.write_bytes(payload)
        self.binary.chmod(0o700)
        self.enterContext(patch.dict(os.environ, {
            "OMNIRA_SOURCE_CLI": str(self.binary.resolve()),
        }, clear=True))
        self.system = self.enterContext(patch.object(source.platform, "system", return_value="Linux"))
        self.machine = self.enterContext(patch.object(source.platform, "machine", return_value="x86_64"))
        self.pins = {"linux-x86_64": self.digest}
        self.enterContext(patch.dict(source.PINS, {"sha256": self.pins}))
        self.launch = self.enterContext(patch.object(source.subprocess, "run"))
        self.report = {
            "name": "omnira-source", "version": source.PINS["version"],
            "protocol": 1, "abi": 1, "commands": ["inspect", "test"],
        }

    def version(self, **changes):
        self.launch.return_value.stdout = json.dumps(self.report | changes).encode()
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            status = source.main(["version"])
        return status, out.getvalue(), err.getvalue()

    def test_blank_windows_machine_uses_only_the_matching_build_pin(self):
        self.system.return_value = "Windows"
        self.machine.return_value = ""
        os.environ["CI"] = "true"
        for build, target in (("win-amd64", "windows-x86_64"), ("win-arm64", "windows-aarch64")):
            with self.subTest(build=build), patch("sysconfig.get_platform", return_value=build):
                self.launch.reset_mock()
                status, out, err = self.version()
                self.assertEqual((status, out), (2, ""))
                self.assertIn("No approved SHA-256", err)
                self.assertIn(target, err)
                self.assertEqual(self.launch.call_count, 0)
                with patch.dict(self.pins, {target: self.digest}):
                    self.assertEqual(self.version()[0], 0)
                    self.assertEqual(self.launch.call_count, 1)

    def test_windows_machine_aliases_take_precedence_over_build(self):
        self.system.return_value = "Windows"
        for machine, suffix in (("AMD64", "x86_64"), ("x86_64", "x86_64"),
                                ("ARM64", "aarch64"), ("aarch64", "aarch64")):
            with self.subTest(machine=machine), patch("sysconfig.get_platform") as build:
                self.machine.return_value = machine
                self.assertEqual(source.target(), "windows-" + suffix)
                build.assert_not_called()

    def test_unknown_targets_fail_before_launch(self):
        for system, machine, build in (("Windows", "riscv64", "win-amd64"),
                                       ("Windows", "", "win32"), ("Windows", "", "win-unknown"),
                                       ("Linux", "", "win-amd64"), ("Other", "AMD64", "win-amd64")):
            with self.subTest(system=system, machine=machine, build=build), patch(
                "sysconfig.get_platform", return_value=build
            ):
                self.system.return_value = system
                self.machine.return_value = machine
                with self.assertRaisesRegex(ValueError, "No compatible CLI platform"):
                    source.resolve_cli()
                self.assertEqual(self.launch.call_count, 0)

    def test_version_discloses_authenticated_report(self):
        status, out, err = self.version()
        self.assertEqual(status, 0)
        self.assertEqual(err, "")
        self.assertEqual(json.loads(out), self.report)
        self.assertEqual(self.launch.call_count, 1)
        self.assertEqual(self.launch.call_args.args[0][1:], ["--version", "--json"])

    def test_missing_local_cli_reports_trusted_install_locations_without_launch(self):
        os.environ.pop("OMNIRA_SOURCE_CLI")
        with patch.object(source, "TOOLS", self.binary.parent / "tools"), patch.object(
            source.shutil, "which", return_value=None
        ):
            status, out, err = self.version()
        self.launch.assert_not_called()
        self.assertEqual((status, out), (2, ""))
        self.assertEqual(
            err,
            f"source: Place the trusted {source.PINS['version']} tool at tools/bin/linux-x86_64/{source.BIN}, "
            "put it on PATH or set OMNIRA_SOURCE_CLI.\n",
        )

    def test_local_cli_without_development_digest_refuses_before_launch(self):
        self.pins.clear()
        status, out, err = self.version()
        self.launch.assert_not_called()
        self.assertEqual((status, out), (2, ""))
        self.assertEqual(
            err,
            f"source: No approved SHA-256 for omnira-source {source.PINS['version']} on linux-x86_64. "
            "See AUTHORING.md for the trusted prebuilt CLI prerequisites. No file was run.\n",
        )

    def test_digest_mismatch_prevents_launch(self):
        self.binary.write_bytes(b"changed synthetic CLI")
        status, out, err = self.version()
        self.assertEqual(self.launch.call_count, 0)
        self.assertEqual((status, out), (2, ""))
        self.assertIn("CLI digest mismatch", err)

    def test_ci_requires_a_pin_even_with_a_matching_override(self):
        self.pins.clear()
        os.environ["CI"] = "true"
        for override in (False, True):
            with self.subTest(override=override):
                if override:
                    os.environ["OMNIRA_SOURCE_CLI_SHA256"] = self.digest
                status, out, err = self.version()
                self.assertEqual(self.launch.call_count, 0)
                self.assertEqual((status, out), (2, ""))
                self.assertIn("No approved SHA-256", err)

    def test_incompatible_report_is_never_disclosed(self):
        for field, value in (
            ("name", "other"), ("version", "999.0.0"), ("abi", 2), ("protocol", 2),
            ("abi", True), ("abi", 1.0), ("protocol", True), ("protocol", 1.0),
            ("commands", ["inspect", 1]), ("commands", ["test", None]),
            ("commands", [" "]), ("commands", "inspect"),
        ):
            with self.subTest(field=field, value=value):
                status, out, err = self.version(**{field: value})
                self.assertEqual(status, 2)
                self.assertEqual(out, "")
                self.assertIn("Incompatible CLI", err)


class SourceLayoutTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        for owner in (repo, source, new_source):
            self.enterContext(patch.object(owner, "ROOT", self.root))
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))

    def guest(self, label, sid, *, draft=False):
        folder = self.root / "sources" / label
        folder.mkdir(parents=True)
        (folder / "source.toml").write_text(
            f'id="{sid}"\nname="Example"\nlang="en"\nversion=1\norigins=["{BASE}"]\n'
            f'draft={str(draft).lower()}\n', encoding="utf-8",
        )
        (folder / "Cargo.toml").write_text(f'[package]\nname="source_{folder.name}"\n', encoding="utf-8")
        return folder

    def test_author_paths_and_legacy_aliases_keep_their_identity(self):
        paths = ["en/old", "novels/en/testsource", "manga/mul/ink", "audio/es/sound",
                 "universal/en/mixed", "video/movies/en/film", "video/series/en/show",
                 "video/anime/ja/animated", "video/multi/en/both"]
        guests = [self.guest(label, f"test.{n}") for n, label in enumerate(paths)]
        for label in ("video/other/en/x", "video/en/x", "plugins/en/x", "extractors/en/x",
                      "templates/en/x", "novels/en/testsource/nested"):
            self.guest(label, "unlisted")
        trial = self.root / "local-trials" / "private"
        trial.mkdir(parents=True)
        (trial / "source.toml").write_text('id="private"\n', encoding="utf-8")
        self.assertEqual(repo.discover_sources(), sorted(guests))
        for label, folder in zip(paths, guests):
            self.assertEqual(source.select(label)[3], folder)
        for key in ("test.1", "en/testsource", "sources/en/testsource", "source_testsource",
                    "sources/novels/en/testsource", "testsource"):
            self.assertEqual(source.select(key)[3], guests[1])
        self.guest("manga/en/testsource", "test.other")
        with self.assertRaises(ValueError):
            source.select("en/testsource")
        self.assertEqual(source.select("novels/en/testsource")[3], guests[1])

    def test_linked_video_category_is_rejected_before_descent(self):
        folder = self.guest("video/multi/en/series", "test.series")
        for parent in (folder, folder.parent, folder.parents[1], folder.parents[2]):
            with self.subTest(parent=parent), patch.object(repo, "redirected", side_effect=lambda p: p == parent):
                with self.assertRaises(ValueError):
                    repo.discover_sources()

    def test_private_subset_uses_discovery_and_checks_unselected_ids(self):
        selected = self.guest("video/multi/en/example", "test.show")
        other = self.guest("en/other", "TEST.SHOW")
        draft = self.guest("manga/en/draft", "test.draft", draft=True)
        payload = self.root / "module.wasm"
        payload.write_bytes(wasm(b"only selected"))
        def write(name, dirs):
            return repo.write_package(self.root / name, BASE, "Test", gzip_transfer=False, source_dirs=dirs)

        with patch.object(repo, "compile_source", return_value=payload) as compile_guest, patch.object(
            repo.shutil, "which", return_value=None
        ):
            with self.assertRaisesRegex(ValueError, "Duplicate source id"):
                write("collision", [selected])
            meta = other / "source.toml"
            meta.write_text(meta.read_text(encoding="utf-8").replace("TEST.SHOW", "test.other"), encoding="utf-8")
            for number, dirs in enumerate(([], [selected, selected], [self.root / "local-trials"], [draft],
                                           [selected / ".." / selected.name])):
                with self.subTest(dirs=dirs), self.assertRaises(ValueError):
                    write(f"bad-{number}", dirs)
            compile_guest.assert_not_called()
            self.assertEqual(write("chosen", [selected]), 1)
            compile_guest.assert_called_once_with(selected, release=True)
            self.assertEqual([p.name for p in (self.root / "chosen/wasm").iterdir()], ["test.show.wasm"])

    def test_stable_extractor_requires_review_of_the_exact_final_typed_bytes(self):
        original = self.guest("video/multi/en/service", "test.service")
        target = self.root / "extractors" / "service"
        target.parent.mkdir()
        original.rename(target)
        descriptor = target / "source.toml"
        manifest = descriptor.read_text(encoding="utf-8") + 'supported_types=["movie"]\n'
        descriptor.write_text(manifest, encoding="utf-8")
        self.assertEqual(repo.release_packages(repo.author_packages()), [])
        raw = wasm(b"reviewed")
        final = repo.packaged_wasm(raw, [{"id": "test.service", "supported_types": ["movie"]}])
        pin = hashlib.sha256(final).hexdigest()
        descriptor.write_text(manifest + f'extractor_release_sha256="{pin}"\n', encoding="utf-8")
        payload = self.root / "module.wasm"
        payload.write_bytes(raw)
        out = self.root / "catalog"
        with patch.object(repo, "compile_source", return_value=payload), patch.object(
            repo.shutil, "which", return_value=None
        ):
            repo.build_repo(out, BASE, "Public file resolver")
            saved = out / "wasm" / "test.service.wasm"
            self.assertEqual(saved.read_bytes(), final)
            payload.write_bytes(wasm(b"unreviewed replacement"))
            with self.assertRaisesRegex(ValueError, "reviewed release digest"):
                repo.build_repo(out, BASE, "Public file resolver")
            self.assertEqual(saved.read_bytes(), final)
        with (target / "Cargo.toml").open("a", encoding="utf-8") as cargo:
            cargo.write("[workspace]\n")
        with self.assertRaisesRegex(ValueError, "locked workspace"):
            repo.release_packages(repo.author_packages())
        descriptor.write_text(manifest.replace("draft=false", "draft=true")
                              + f'extractor_release_sha256="{pin}"\n', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "stable extractor only"):
            repo.release_packages(repo.author_packages())

    def test_release_plan_groups_whole_primary_packages_with_all_variants(self):
        both = self.guest("video/multi/en/both", "test.one")
        with (both / "source.toml").open("a", encoding="utf-8") as meta:
            meta.write('[[variants]]\nid="test.two"\nname="Second"\nlang="es"\n'
                       f'version=3\norigins=["{BASE}"]\n')
        self.guest("manga/en/other", "test.other")
        self.guest("manga/en/draft", "test.draft", draft=True)
        plan = self.root / "group.toml"
        payload = self.root / "module.wasm"
        payload.write_bytes(wasm(b"selected guests"))
        out = self.root / "catalog"
        with patch.object(repo, "compile_source", return_value=payload) as compile_guest, patch.object(
            repo.shutil, "which", return_value=None
        ):
            for ids in ([], ["test.one", "test.one"], ["test.two"], ["test.draft"], ["unknown"]):
                with self.subTest(ids=ids), self.assertRaisesRegex(ValueError, "primary"):
                    plan.write_text(f"packages = {json.dumps(ids)}", encoding="utf-8")
                    repo.build_repo(out, BASE, "Group", release_plan=plan)
            plan.write_text('packages = ["test.one"]', encoding="utf-8")
            with patch.object(repo, "MAX_RELEASES", 1), self.assertRaisesRegex(ValueError, "total releases"):
                repo.build_repo(out, BASE, "Group", release_plan=plan)
            compile_guest.assert_not_called()
            repo.build_repo(out, BASE, "Group", release_plan=plan)
            compile_guest.assert_called_once_with(both, release=True)
            index = json.loads((out / "index.json").read_bytes())
            self.assertEqual([it["id"] for it in index["sources"]], ["test.one", "test.two"])
            self.assertEqual(len({it["wasm_url"] for it in index["sources"]}), 1)
            self.assertTrue(repo.check_output(out))
            plan.write_text('packages = ["test.other"]', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "fresh"):
                repo.build_repo(out, BASE, "Group", release_plan=plan)
            self.assertEqual(json.loads((out / "index.json").read_bytes()), index)

    def test_selected_catalog_never_orphans_a_dependency(self):
        item = self.guest("video/multi/en/player", "test.player")
        self.guest("video/multi/en/helper", "test.helper")
        with (item / "source.toml").open("a", encoding="utf-8") as meta:
            meta.write('dependencies=["test.helper"]\n')
        plan = self.root / "group.toml"
        plan.write_text('packages = ["test.player"]', encoding="utf-8")
        with patch.object(repo, "compile_source") as compile_guest:
            with self.assertRaisesRegex(ValueError, "dependencies"):
                repo.build_repo(self.root / "output", BASE, "Group", release_plan=plan)
            compile_guest.assert_not_called()

    def split_guests(self):
        self.guest("novels/en/book", "test.book")
        self.guest("manga/en/legacy", "org.omnira.en.flamecomics")
        self.guest("manga/en/new", "test.english")
        self.guest("manga/en/draft", "test.draft", draft=True)
        multi = self.guest("manga/multi/mixed", "test.mixed")
        with (multi / "source.toml").open("a", encoding="utf-8") as meta:
            meta.write('[[variants]]\nid="test.other"\nname="Other"\nlang="es"\nversion=1\norigins=["https://fixture.invalid"]\n')
        self.guest("manga/pt/comic", "test.portuguese")
        payload = self.root / "artifact.wasm"
        payload.write_bytes(wasm(b"catalog"))
        return {f"{rows[0]['id']}.wasm": payload
                for _, rows in repo.release_packages(repo.author_packages())}

    def test_split_catalog_keeps_prior_ids_and_all_variants_with_their_packages(self):
        files = self.split_guests()
        output = self.root / "catalog"
        expected = {"": {"test.book", "org.omnira.en.flamecomics"}, "manga-en": {"test.english"},
                    "manga-asia": {"test.mixed", "test.other"}, "manga-world": {"test.portuguese"}}
        with patch.object(repo, "MAX_RELEASES", 2):
            repo.build_split_catalog(output, BASE + "/", "Example", shards=files)
        for name, ids in expected.items():
            folder = output / name
            index = json.loads((folder / "index.json").read_bytes())
            self.assertEqual(index, json.loads((folder / "index.min.json").read_bytes()))
            self.assertEqual({row["id"] for row in index["sources"]}, ids)
            for row in index["sources"]:
                module = "test.mixed" if row["id"] == "test.other" else row["id"]
                relative = f"wasm/{module}.wasm"
                prefix = f"{BASE}/{name}" if name else BASE
                self.assertEqual(row["wasm_url"], f"{prefix}/{relative}")
                self.assertEqual(row["sha256"], hashlib.sha256((folder / relative).read_bytes()).hexdigest())
        with self.assertRaisesRegex(ValueError, "fresh"):
            repo.build_split_catalog(output, BASE, "Example", shards=files)

    def test_split_discovery_pins_exact_compact_bytes_only_at_the_root(self):
        files = self.split_guests()
        output = self.root / "catalog"
        repo.build_split_catalog(output, BASE + "/subdir/", "Manga \u2606", shards=files)
        expected = []
        for name in ("manga-en", "manga-asia", "manga-world"):
            path = f"{name}/index.min.json"
            data = (output / path).read_bytes()
            expected.append({"path": path, "sha256": hashlib.sha256(data).hexdigest(), "size": len(data)})
            for filename in ("index.json", "index.min.json"):
                self.assertNotIn("source_indexes", json.loads((output / name / filename).read_bytes()))
        for filename in ("index.json", "index.min.json"):
            index = json.loads((output / filename).read_bytes())
            self.assertEqual(index.get("source_indexes"), expected)

    def test_single_catalog_has_no_discovery_metadata(self):
        files = self.split_guests()
        output = self.root / "single"
        repo.build_repo(output, BASE, "Example", shards=files)
        for filename in ("index.json", "index.min.json"):
            index = json.loads((output / filename).read_bytes())
            self.assertNotIn("source_indexes", index)
            self.assertEqual(len(index["sources"]), 6)

    def test_split_rejects_damaged_indexes_before_rename(self):
        files = self.split_guests()
        original = repo.write_package

        def write_and_damage(target, *args, **kwargs):
            count = original(target, *args, **kwargs)
            if target.name == "manga-world":
                compact = target.parent / "manga-en/index.min.json"
                if damage == "missing":
                    compact.unlink()
                elif damage == "root":
                    path = target.parent / "index.json"
                    index = json.loads(path.read_bytes())
                    index["sources"].clear()
                    path.write_text(json.dumps(index), encoding="utf-8")
                elif damage == "stale":
                    # Equal JSON and byte count, different bytes.
                    data = compact.read_bytes()
                    compact.write_bytes(b" " + data[:-1])
                else:
                    for filename in ("index.json", "index.min.json"):
                        path = target / filename
                        index = json.loads(path.read_bytes())
                        index["source_indexes"] = []
                        path.write_text(json.dumps(index), encoding="utf-8")
            return count

        for damage in ("missing", "stale", "nested", "root"):
            output = self.root / damage
            with self.subTest(damage=damage), patch.object(repo, "write_package", write_and_damage):
                with self.assertRaises(ValueError):
                    repo.build_split_catalog(output, BASE, "Example", shards=files)
                self.assertFalse(output.exists())
                self.assertEqual(list(self.root.glob(".source-catalog-*")), [])

    def test_split_counts_discovery_toward_root_byte_limit(self):
        files = self.split_guests()
        output = self.root / "catalog"
        sizes = []
        original = repo.write_package

        def record_group_size(target, *args, **kwargs):
            count = original(target, *args, **kwargs)
            sizes.append((target / "index.json").stat().st_size)
            return count

        with patch.object(repo, "write_package", record_group_size):
            repo.build_split_catalog(self.root / "reference", BASE, "Example", shards=files)
        with patch.object(repo, "MAX_INDEX_BYTES", max(sizes)), self.assertRaisesRegex(ValueError, "size"):
            repo.build_split_catalog(output, BASE, "Example", shards=files)
        self.assertFalse(output.exists())

    def test_split_failure_in_first_catalog_leaves_no_partial_repository(self):
        files = self.split_guests()
        files["test.book.wasm"] = self.root / "missing.wasm"
        output = self.root / "catalog"
        with self.assertRaises((OSError, ValueError)):
            repo.build_split_catalog(output, BASE, "Example", shards=files)
        self.assertFalse(output.exists())
        self.assertEqual(list(self.root.glob(".source-catalog-*")), [])

    def test_split_rejects_extra_missing_oversized_and_cross_group_references(self):
        files = self.split_guests()
        output = self.root / "catalog"
        for incorrect in ({}, {**files, "extra.wasm": next(iter(files.values()))}):
            with self.assertRaisesRegex(ValueError, "Missing"):
                repo.build_split_catalog(output, BASE, "Example", shards=incorrect)
        with patch.object(repo, "MAX_RELEASES", 1), self.assertRaisesRegex(ValueError, "releases"):
            repo.build_split_catalog(output, BASE, "Example", shards=files)
        with (self.root / "sources/manga/en/new/source.toml").open("a", encoding="utf-8") as meta:
            meta.write('dependencies=["test.book"]\n')
        with self.assertRaisesRegex(ValueError, "dependencies"):
            repo.build_split_catalog(output, BASE, "Example", shards=files)
        self.assertFalse(output.exists())

    def test_split_failure_in_last_catalog_leaves_no_partial_repository(self):
        files = self.split_guests()
        output = self.root / "catalog"
        files["test.portuguese.wasm"] = self.root / "missing.wasm"
        with self.assertRaises((OSError, ValueError)):
            repo.build_split_catalog(output, BASE, "Example", shards=files)
        self.assertFalse(output.exists())

    def test_unsplit_catalog_respects_host_limit_and_global_identity(self):
        self.guest("manga/en/one", "test.one")
        second = self.guest("manga/en/two", "test.two")
        target = self.root / "catalog"
        plan = self.root / "group.toml"
        plan.write_text('packages = ["test.one"]', encoding="utf-8")
        with patch.object(repo, "compile_source") as compile_guest, patch.object(repo, "MAX_RELEASES", 1):
            with self.assertRaisesRegex(ValueError, "total releases"):
                repo.build_repo(target, BASE, "All")
            meta = second / "source.toml"
            meta.write_text(meta.read_text(encoding="utf-8").replace("test.two", "TEST.ONE"), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Duplicate source id"):
                repo.build_repo(target, BASE, "Subset", release_plan=plan)
            compile_guest.assert_not_called()

    def test_local_package_passes_the_completed_bundle_to_the_pinned_cli(self):
        folder = self.guest("universal/en/sample", "a")
        with (folder / "source.toml").open("a", encoding="utf-8") as manifest:
            manifest.write('supported_types=["novel"]\n[[variants]]\nid="b"\nversion=2\n'
                           'supported_types=["anime","series"]\n[[variants]]\nid="c"\nversion=3\n')
        artifact = self.root / "raw.wasm"
        raw = wasm(b"omnira.types.v1")  # A string in another section is not a declaration.
        artifact.write_bytes(raw)
        cli = self.root / source.BIN
        body = b'\x0fomnira.types.v1{"a":["novel"],"b":["anime","series"]}'
        expected = raw + b"\0" + bytes([len(body)]) + body
        seen = []
        def invoke(command, **kwargs):
            self.assertEqual(command[:2], [str(cli), "package"])
            self.assertEqual(command[3:], ["--out", "final.wasm", "--source", "b"])
            module = Path(command[2])
            self.assertNotEqual(module, artifact)
            seen.append(module.read_bytes())
            return subprocess.CompletedProcess(command, 0)

        args = ["package", "b", "--artifact", str(artifact), "--out", "final.wasm"]
        with patch.object(source, "resolve_cli", return_value=(cli, {"commands": ["package"]}, "pin")), \
                patch.object(source, "require_binary") as authenticate, \
                patch.object(source.subprocess, "run", side_effect=invoke):
            self.assertEqual(source.run(args), 0)
            self.assertEqual(artifact.read_bytes(), raw)
            artifact.write_bytes(expected)
            with self.assertRaisesRegex(ValueError, "reserved"):
                source.run(args)
            authenticate.assert_called_once_with(cli, "pin")
        self.assertEqual(seen, [expected])

    def test_cross_layout_duplicate_is_rejected_before_compilation_and_drafts_stay_private(self):
        old = self.guest("en/old", "test.one")
        other = self.guest("universal/en/one", "TEST.ONE")
        self.guest("video/series/ko/draft", "test.private", draft=True)
        out = self.root / "repo"
        with patch.object(repo, "compile_source") as compile_guest, patch.object(repo.shutil, "which", return_value=None):
            with self.assertRaisesRegex(ValueError, "Duplicate source id"):
                repo.build_repo(out, BASE, "Test")
            compile_guest.assert_not_called()
            (other / "source.toml").write_text("draft=true\n", encoding="utf-8")
            compile_guest.return_value = old / "payload"
            compile_guest.return_value.write_bytes(wasm(b"one"))
            repo.build_repo(out, BASE, "Test")
            compile_guest.assert_called_once_with(old, release=True)
            self.assertEqual([p.name for p in (out / "wasm").iterdir()], ["test.one.wasm"])

    def test_scaffolds_preserve_direct_and_template_paths_at_each_depth(self):
        templates = self.root / "tools" / "templates"
        templates.mkdir(parents=True)
        for template in ("direct", "simple_html"):
            (templates / f"{template}.rs.in").write_text("const ID: &str = @ID@;", encoding="utf-8")
        for slug, category, template in (("defaultbook", "", "simple_html"), ("book", "novels", "simple_html"),
                                         ("show", "video/multi", "simple_html"), ("ink", "manga", "direct")):
            args = ["new_source.py", "en", slug, "Example", BASE, "--template", template]
            if category:
                args += ["--category", category]
            if slug == "show":
                args += ["--supported-types", "movie,series"]
            with patch("sys.argv", args):
                self.assertEqual(new_source.main(), 0)
            folder = self.root / "sources" / (category or "novels") / "en" / slug
            self.assertEqual(source.select(f"en/{slug}")[3], folder)
            cargo = repo.tomllib.loads((folder / "Cargo.toml").read_text(encoding="utf-8"))
            dependency = cargo["dependencies"].get("omnira_template_simple_html")
            if template == "direct":
                self.assertIsNone(dependency)
            else:
                self.assertEqual((folder / dependency["path"]).resolve(), self.root / "templates/simple_html")
            metadata = repo.tomllib.loads((folder / "source.toml").read_text(encoding="utf-8"))
            self.assertTrue(metadata["draft"])
            if slug == "show":
                self.assertEqual(metadata["supported_types"], ["movie", "series"])
            else:
                self.assertNotIn("supported_types", metadata)


class PackagingTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.src = self.root / "input"
        self.src.mkdir()
        (self.src / "Cargo.toml").write_text(
            f'[package]\nname="{PACKAGE}"\nversion="1.0.0"\n', encoding="utf-8",
        )
        (self.src / "source.toml").write_text(
            f'id="{SOURCE_ID}"\nname="Test Source"\nlang="en"\nversion=1\norigins=["{BASE}"]\n',
            encoding="utf-8",
        )
        self.out = self.root / "repo"
        self.payload = self.root / "opaque.bin"
        self.payload.write_bytes(wasm(b"old payload"))
        self.enterContext(patch.object(repo, "ROOT", self.root))
        self.enterContext(patch.object(repo, "discover_sources", return_value=[self.src]))
        self.enterContext(patch.object(repo.shutil, "which", return_value=None))
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))

    def build(self, **kwargs):
        with patch.object(repo, "compile_source", return_value=self.payload):
            repo.build_repo(self.out, BASE, "Test", **kwargs)

    def version(self, number):
        path = self.src / "source.toml"
        lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
        path.write_text("".join(f"version={number}\n" if line.startswith("version=") else line
                                for line in lines), encoding="utf-8")

    def contents(self):
        return {p.relative_to(self.out): p.read_bytes() for p in self.out.rglob("*") if p.is_file()}

    def entry(self):
        pretty = json.loads((self.out / "index.json").read_bytes())
        self.assertEqual(pretty, json.loads((self.out / "index.min.json").read_bytes()))
        self.assertEqual(pretty["repo_version"], 1)
        return pretty["sources"][0]

    def test_shards_reproduce_catalog_and_reject_incomplete_or_duplicate_inputs(self):
        self.build()
        expected = self.contents()
        batches = self.root / "batches"
        with patch.object(repo, "compile_source", return_value=self.payload):
            repo.build_shard(batches / "guest-0", 0, 2)
        with self.assertRaisesRegex(ValueError, "Incomplete"):
            repo.shard_files(batches, 2)
        other = batches / "guest-1"
        other.mkdir()
        shards = repo.shard_files(batches, 2)
        repo.build_repo(self.out, BASE, "Test", shards=shards)
        self.assertEqual(self.contents(), expected)
        with self.assertRaisesRegex(ValueError, "Missing"):
            repo.build_repo(self.out, BASE, "Test", shards={})
        (other / f"{SOURCE_ID}.wasm").write_bytes(self.payload.read_bytes())
        with self.assertRaisesRegex(ValueError, "duplicate"):
            repo.shard_files(batches, 2)
        self.assertEqual(self.contents(), expected)

    def test_supported_types_are_declared_per_variant_without_inheritance(self):
        self.build()
        original = self.entry()
        self.assertNotIn("supportedTypes", original)
        self.version(2)
        with (self.src / "source.toml").open("a", encoding="utf-8") as manifest:
            manifest.write('supported_types=["manhwa","manga","manhua"]\n')
            for n, types in enumerate((None, ["novel", "audio", "movie", "series", "anime"])):
                manifest.write(f'[[variants]]\nid="testvariant.{n}"\nname="Variant"\nlang="ko"\n'
                               f'version=1\norigins=["{BASE}"]\n')
                if types:
                    manifest.write(f"supported_types={json.dumps(types)}\n")
        self.build()
        packed = (self.out / "wasm" / f"{SOURCE_ID}.wasm").read_bytes()
        digest = hashlib.sha256(packed).hexdigest()
        self.assertNotEqual(digest, original["sha256"])
        self.assertEqual(self.entry(), {**original, "version": 2, "sha256": digest,
                                        "supportedTypes": ["manhwa", "manga", "manhua"]})
        rows = json.loads((self.out / "index.min.json").read_bytes())["sources"]
        self.assertNotIn("supportedTypes", rows[1])
        self.assertEqual(rows[2]["supportedTypes"], ["novel", "audio", "movie", "series", "anime"])
        for row in rows:
            self.assertEqual(row["wasm_url"], original["wasm_url"])
            self.assertEqual(row["sha256"], digest)
        self.assertEqual(self.payload.read_bytes(), wasm(b"old payload"))
        expected = (b'{"org.omnira.testsource":["manhwa","manga","manhua"],'
                    b'"testvariant.1":["novel","audio","movie","series","anime"]}')
        # Keep the section at the two-byte LEB128 boundary.
        body = b"\x0fomnira.types.v1" + expected
        self.assertEqual(packed, self.payload.read_bytes() + b"\0\x80\x01" + body)

    def test_novel_only_and_omitted_types_keep_the_original_shipping_bytes(self):
        original = self.payload.read_bytes()
        self.build()
        before = self.entry()
        with (self.src / "source.toml").open("a", encoding="utf-8") as manifest:
            manifest.write('supported_types=["novel"]\n[[variants]]\nid="test.other"\n'
                           f'name="Other"\nlang="es"\nversion=1\norigins=["{BASE}"]\n')
        self.build()
        self.assertEqual(self.entry(), {**before, "supportedTypes": ["novel"]})
        self.assertEqual((self.out / "wasm" / f"{SOURCE_ID}.wasm").read_bytes(), original)
        self.assertEqual(before["sha256"], hashlib.sha256(original).hexdigest())

    def test_type_section_follows_optimization_and_precedes_release_size_hash_and_gzip(self):
        raw = self.payload.read_bytes()
        with (self.src / "source.toml").open("a", encoding="utf-8") as manifest:
            manifest.write('supported_types=["manga","manhwa"]\n')
        plan = self.root / "release.toml"
        plan.write_text("[head]\n", encoding="utf-8")
        optimized = wasm(b"optimized" * 200)
        body = b'\x0fomnira.types.v1{"org.omnira.testsource":["manga","manhwa"]}'
        expected = optimized + b"\0" + bytes([len(body)]) + body
        with patch.object(repo, "optimize_wasm", side_effect=lambda _, dest: dest.write_bytes(optimized)):
            self.build(gzip_transfer=True, release_plan=plan)
        self.assertEqual(self.payload.read_bytes(), raw)
        output = self.out / "wasm" / f"{SOURCE_ID}.wasm"
        self.assertEqual(output.read_bytes(), expected)
        self.assertEqual(gzip.decompress(output.with_suffix(".wasm.gz").read_bytes()), expected)
        self.assertEqual(self.entry()["size"], len(expected))
        self.assertEqual(self.entry()["sha256"], hashlib.sha256(expected).hexdigest())

    def test_forged_duplicate_or_malformed_custom_sections_cannot_replace_a_package(self):
        self.build()
        previous = self.contents()
        raw = self.payload.read_bytes()
        forged = b"\0\x10\x0fomnira.types.v1"
        for suffix in (forged, forged * 2, b"\0", b"\0\x80\x80\x80\x80\x10",
                       b"\0\x03\x02x", b"\0\x01\x02", b"\0\x01\x80\0\0"):
            self.payload.write_bytes(raw + suffix)
            with self.subTest(suffix=suffix), patch.object(repo, "optimize_wasm") as optimize:
                with self.assertRaises(ValueError):
                    self.build()
                optimize.assert_not_called()
            self.assertEqual(self.contents(), previous)
        self.payload.write_bytes(raw)
        with patch.object(repo, "optimize_wasm", side_effect=lambda _, dest: dest.write_bytes(raw + forged)):
            with self.assertRaisesRegex(ValueError, "reserved"):
                self.build()
        self.assertEqual(self.contents(), previous)

    def test_types_and_final_module_have_separate_byte_limits(self):
        raw = self.payload.read_bytes()
        rows = [{"id": "a", "supported_types": ["movie"]}]
        payload_size = len(b'{"a":["movie"]}')
        with patch.object(repo, "MAX_TYPES_BYTES", payload_size):
            packed = repo.packaged_wasm(raw, rows)
        with patch.object(repo, "MAX_TYPES_BYTES", payload_size - 1), self.assertRaises(ValueError):
            repo.packaged_wasm(raw, rows)
        with patch.object(repo, "MAX_WASM_BYTES", len(packed) - 1), self.assertRaises(ValueError):
            repo.packaged_wasm(raw, rows)

    def test_invalid_types_and_versions_never_reach_cargo(self):
        path = self.src / "source.toml"
        manifest = path.read_text(encoding="utf-8")
        invalid = [manifest + f"supported_types={value}\n" for value in (
            '[]', '"manga"', '["Movie"]', '["unknown"]', '["anime","anime"]', '["novel",1]',
        )]
        invalid += [manifest.replace("version=1", f"version={value}")
                    for value in ("0", "-1", "4294967296", "true", '"1"')]
        invalid.append(manifest + 'supportedTypes=["manga"]\n')
        for text in invalid:
            with self.subTest(text=text), patch.object(repo, "compile_source") as compile_guest:
                path.write_text(text, encoding="utf-8")
                with self.assertRaises(ValueError):
                    repo.build_repo(self.out, BASE, "Test")
                compile_guest.assert_not_called()

    def test_versions_are_independent_and_changed_bytes_need_a_new_version(self):
        other = self.root / "second"
        other.mkdir()
        (other / "source.toml").write_text(
            f'id="test.other"\nname="Other"\nlang="en"\nversion=8\norigins=["{BASE}"]\n', encoding="utf-8"
        )
        unchanged = other / "payload"
        unchanged.write_bytes(wasm(b"other"))
        def build():
            with patch.object(repo, "discover_sources", return_value=[self.src, other]), patch.object(
                repo, "compile_source", side_effect=[self.payload, unchanged]
            ):
                repo.build_repo(self.out, BASE, "Test")

        build()
        original = self.contents()
        self.payload.write_bytes(wasm(b"new"))
        with self.assertRaisesRegex(ValueError, "changed WASM"):
            build()
        self.assertEqual(self.contents(), original)
        self.version(2)
        build()
        self.assertEqual(self.entry()["version"], 2)
        self.assertEqual(self.contents()[Path("wasm/test.other.wasm")], wasm(b"other"))
        self.assertEqual(json.loads((self.out / "index.json").read_bytes())["sources"][1],
                         json.loads(original[Path("index.json")])["sources"][1])
        updated = self.contents()
        self.version(1)
        with self.assertRaisesRegex(ValueError, "decreased"):
            build()
        self.assertEqual(self.contents(), updated)

    def test_shared_change_reports_every_package_needing_a_version(self):
        self.build()
        row = self.entry()
        heads = [dict(row, id=sid) for sid in ("test.first", "test.second")]
        before = {"repo_version": 1, "sources": heads}
        after = {**before, "sources": [dict(head, sha256="0" * 64) for head in heads]}
        with self.assertRaises(ValueError) as caught:
            repo.validate_update(before, after)
        for head in heads:
            self.assertIn(head["id"], str(caught.exception))
        repo.validate_update(before, {**after, "sources": [
            dict(head, version=head["version"] + 1) for head in after["sources"]
        ]})

    def test_fresh_output_checks_previous_index_and_keeps_exact_legacy_rollback(self):
        old = self.root / "old"
        with patch.object(repo, "compile_source", return_value=self.payload):
            repo.build_repo(old, BASE + "/old", "Test")
        prior = old / "index.json"
        old_entry = json.loads(prior.read_bytes())["sources"][0]
        self.payload.write_bytes(wasm(b"replacement"))
        with self.assertRaisesRegex(ValueError, "changed WASM"):
            self.build(previous_index=prior)
        self.assertFalse(self.out.exists())
        self.version(2)
        with (self.src / "source.toml").open("a", encoding="utf-8") as manifest:
            manifest.write('supported_types=["novel"]\n')
        plan = self.root / "plan.toml"
        plan.write_text(f'[[archive]]\nid="{SOURCE_ID}"\nfolder="old"\nchannel="stable"\n', encoding="utf-8")
        self.build(previous_index=prior, release_plan=plan)
        self.assertEqual(self.entry()["supportedTypes"], ["novel"])
        index = json.loads((self.out / "index.json").read_bytes())
        self.assertEqual(index["releases"], [{**old_entry, "channel": "stable", "size": len(wasm(b"old payload"))}])
        for changed in ({"version": 3}, {"sha256": "0" * 64}):
            altered = {**index, "releases": [{**index["releases"][0], **changed}]}
            with self.assertRaises(ValueError):
                repo.validate_update(index, altered)

    def add_plugin(self, **changes):
        item = {
            "id": "test.aurora", "name": "Aurora é", "version": 1, "abi": 1,
            "author": "Fixture", "description": "A voice preset", "kind": "tts",
            "config": {
                "address": BASE, "apiName": "speak", "parameters": ["{text}"],
                "speaker": "", "language": "", "outputIndex": 0,
            },
            **changes,
        }
        directory = self.root / "plugins"
        directory.mkdir(exist_ok=True)
        path = directory / (item["id"] + ".json")
        path.write_text(json.dumps(item, indent=2), encoding="utf-8")
        return path, item

    def test_optional_plugin_can_be_added_updated_and_removed_independently(self):
        self.build()
        original = self.contents()
        source = self.entry()
        self.assertNotIn("plugins", json.loads(original[Path("index.json")]))
        for version in (1, 2):
            path, item = self.add_plugin(version=version)
            self.build()
            self.assertEqual(self.entry(), source)
            index = json.loads((self.out / "index.min.json").read_bytes())
            payload = (self.out / "plugins" / path.name).read_bytes()
            self.assertEqual(json.loads(payload), item)
            self.assertEqual(payload, json.dumps(item, ensure_ascii=False, separators=(",", ":")).encode())
            self.assertEqual(index["plugins"], [{
                **{k: v for k, v in item.items() if k != "config"},
                "package_url": f"{BASE}/plugins/{path.name}",
                "sha256": hashlib.sha256(payload).hexdigest(),
                "size": len(payload),
            }])
        path.unlink()
        self.build()
        self.assertEqual(self.contents(), original)

    def test_selected_crate_matches_full_optimized_bytes_without_unrelated_plugins(self):
        self.add_plugin()
        with (self.src / "source.toml").open("a", encoding="utf-8") as manifest:
            manifest.write('supported_types=["audio"]\n')
        self.build()
        private = self.root / "selected"
        with patch.object(repo, "compile_source", return_value=self.payload):
            repo.write_package(private, BASE, "Test", gzip_transfer=False, source_dirs=[self.src])
        index = json.loads((private / "index.json").read_bytes())
        self.assertEqual(index["sources"], [self.entry()])
        self.assertNotIn("plugins", index)
        module = Path("wasm") / f"{SOURCE_ID}.wasm"
        self.assertEqual((private / module).read_bytes(), (self.out / module).read_bytes())

    def test_invalid_plugin_cannot_replace_the_previous_package(self):
        self.build()
        original = self.contents()
        path, item = self.add_plugin()
        for changes in (
            {"name": ""}, {"abi": 2}, {"kind": "code"}, {"version": True},
            {"version": 0}, {"config": {}}, {"description": "é" * 257},
            {"id": "../escape"}, {"id": "other.plugin"}, {"script": "unsupported"},
            {"config": {**item["config"], "address": "http://bad.invalid"}},
            {"config": {**item["config"], "parameters": ["{text}", {}]}},
            {"config": {**item["config"], "apiKey": "fixture"}},
            {"config": {**item["config"], "parameters": ["{text}", "{text}"]}},
        ):
            with self.subTest(fields=list(changes)):
                path.write_text(json.dumps({**item, **changes}), encoding="utf-8")
                with self.assertRaises(ValueError):
                    self.build()
                self.assertEqual(self.contents(), original)
        for payload in [b"{}", b" " * (32 * 1024) + json.dumps(item).encode(),
                        b'{"version":2,' + json.dumps(item).encode()[1:]]:
            path.write_bytes(payload)
            with self.assertRaises(ValueError):
                self.build()
            self.assertEqual(self.contents(), original)

    def test_reject_edited_or_unlisted_plugin_output_and_preserve_inputs(self):
        path, _ = self.add_plugin()
        for name in (path.name, "extra.json"):
            self.out = self.root / ("test-" + name)
            self.build()
            (self.out / "plugins" / name).write_bytes(b"edited")
            previous = self.contents()
            with self.assertRaises(ValueError):
                self.build()
            self.assertEqual(self.contents(), previous)
        self.out = path.parent / "output"
        with self.assertRaises(ValueError):
            self.build()

    def test_plugin_limits_and_linked_data_fail_before_compilation(self):
        path, _ = self.add_plugin()
        redirected = repo.redirected
        with patch.object(repo, "compile_source") as compile_source:
            for link in (path.parent, path):
                with self.subTest(link=link.name), patch.object(
                    repo, "redirected", lambda p: p == link or redirected(p)
                ), self.assertRaises(ValueError):
                    repo.build_repo(self.out, BASE, "Test")
            self.add_plugin(id="test.second")
            with patch.object(repo, "MAX_PLUGINS", 1), self.assertRaises(ValueError):
                repo.build_repo(self.out, BASE, "Test")
            for kind, config in (
                ("theme", {"light": {}, "dark": {}}),
                ("timer", {"focusMinutes": 25, "shortBreakMinutes": 5, "longBreakMinutes": 15, "rounds": 0}),
                ("timer", {"focusMinutes": 25, "shortBreakMinutes": 9, "longBreakMinutes": 7, "rounds": 4}),
                ("timer", {"focusMinutes": 25, "shortBreakMinutes": True, "longBreakMinutes": 15, "rounds": 4}),
                ("translation", {"provider": "ollama", "endpoint": "http://host.invalid", "model": ""}),
                ("translation", {"provider": "custom", "endpoint": BASE, "model": "demo"}),
            ):
                with self.subTest(kind=kind), self.assertRaises(ValueError):
                    self.add_plugin(kind=kind, config=config)
                    repo.build_repo(self.out, BASE, "Test")
            compile_source.assert_not_called()
        self.assertFalse(self.out.exists())

    def test_shipped_plugin_data_builds_offline(self):
        shutil.copytree(Path(__file__).resolve().parents[1] / "plugins", self.root / "plugins")
        self.build()
        first = self.contents()
        plugins = json.loads(first[Path("index.json")])["plugins"]
        self.assertEqual({row["kind"] for row in plugins}, {"theme", "tts", "translation", "timer"})
        self.assertEqual(len({row["id"] for row in plugins}), len(plugins))
        by_id = {}
        for row in plugins:
            body = first[Path("plugins", row["id"] + ".json")]
            self.assertEqual(row["size"], len(body))
            self.assertLessEqual(len(body), 32 * 1024)
            self.assertEqual(row["sha256"], hashlib.sha256(body).hexdigest())
            by_id[row["id"]] = json.loads(body)["config"]
        prefix = "io.github.ireaderorg.plugins."
        self.assertEqual(by_id[prefix + "ocean-theme"]["dark"]["primary"], "#82B1FF")
        self.assertEqual(by_id[prefix + "gradio-edge-tts"]["parameters"],
                         ["{text}", "{studio.voice}", "{studio.speed}"])
        self.assertEqual(by_id[prefix + "ollama-translate"]["model"], "mistral")
        self.assertEqual(by_id[prefix + "reading-timer"], {
            "focusMinutes": 25, "shortBreakMinutes": 5, "longBreakMinutes": 15, "rounds": 4,
        })
        self.build()
        self.assertEqual(self.contents(), first)

    def test_origins_are_checked_before_a_build(self):
        for invalid in (
            "https://usr@fixture.invalid", "https://fixture.invalid/path",
            "https://fixture.invalid?query", "https://fixture.invalid#frag",
            "https://FiXture.invalid", "https://fixture.invalid:443",
            "https://fixture.invalid:99999", "https://fixture.invalid:0", "http://fixture.invalid",
            "https://fixture.invalid\n", "https://localhost", "https://127.0.0.1",
            "https://[::1]", "https://fixture.invalid\\@other.invalid",
        ):
            with self.subTest(origin=invalid), self.assertRaises(ValueError):
                repo.validate_origin(invalid)
        repo.validate_origin(BASE)
        repo.validate_origin(BASE + ":8443")
        path = self.src / "source.toml"
        manifest = path.read_text(encoding="utf-8")
        for origins, reason in (
            ([BASE, BASE], "duplicate origin"),
            ([f"https://{i}.invalid" for i in range(33)], "at most 32 origins"),
        ):
            with self.subTest(reason=reason), patch.object(repo, "compile_source") as build:
                path.write_text(
                    manifest.replace(f'origins=["{BASE}"]', f"origins={json.dumps(origins)}"),
                    encoding="utf-8",
                )
                with self.assertRaisesRegex(ValueError, reason):
                    repo.build_repo(self.out, BASE, "Test")
                build.assert_not_called()
                self.assertFalse(self.out.exists())

    def test_invalid_later_variant_prevents_every_build(self):
        manifest = (self.src / "source.toml").read_text(encoding="utf-8")
        later = self.root / "later"
        later.mkdir()
        variant = '\n[[variants]]\nid="test.variant"\nname="Variant"\nlang="ar"\nversion=1\n'
        valid = variant + f'origins=["{BASE}"]\n'
        for invalid in (
            variant + 'origins=[]',
            variant + f'origins=["{BASE}/path"]',
            valid + f'cover_origins=["{BASE}", "{BASE}"]',
            valid + 'abi=2',
            valid.replace('name="Variant"\n', ''),
            valid.replace('lang="ar"', 'lang=" "'),
            valid + 'nsfw="false"',
            valid + 'description=1',
            valid + 'supported_types=["movie", "movie"]',
            valid + 'dependencies=["TEST.VARIANT"]',
            valid + 'requirements=[{id="test.media", min_version=0}]',
            valid + 'dependencies=["test.other"]\nrequirements=[{id="test.media", min_version=1}]',
        ):
            (later / "source.toml").write_text(
                manifest.replace(SOURCE_ID, "test.later") + invalid, encoding="utf-8"
            )
            with self.subTest(invalid=invalid), patch.object(
                repo, "discover_sources", return_value=[self.src, later]
            ), patch.object(repo, "compile_source") as build:
                with self.assertRaises(ValueError):
                    repo.build_repo(self.out, BASE, "Test")
                build.assert_not_called()
                self.assertFalse(self.out.exists())

    def artifact(self, filename, folder=None):
        return json.dumps({
            "reason": "compiler-artifact",
            "manifest_path": str((folder or self.src) / "Cargo.toml"),
            "target": {"name": filename.stem, "crate_types": ["cdylib"]},
            "filenames": [str(filename)],
        }).encode() + b"\n"

    def test_custom_library_uses_only_the_current_manifest_artifact(self):
        output = self.root / "target" / "wasm32-unknown-unknown" / "release"
        custom = output / "custom.wasm"
        stale = output / f"{PACKAGE}.wasm"
        dependency = self.artifact(stale, self.root / "dependency")
        with patch.dict(os.environ, {"CARGO_TARGET_DIR": "target"}), patch.object(
            repo.subprocess, "run"
        ) as run, patch.object(Path, "is_file", return_value=True):
            run.return_value.stdout = dependency + self.artifact(custom)
            self.assertEqual(repo.compile_source(self.src, offline=True), custom)
            self.assertIn("--offline", run.call_args.args[0])
            self.assertIn("--message-format=json-render-diagnostics", run.call_args.args[0])
            for records in (dependency, self.artifact(custom) + self.artifact(stale)):
                run.return_value.stdout = records
                with self.assertRaises(ValueError):
                    repo.compile_source(self.src)

    def test_standalone_workspace_requires_unpublished_draft_and_own_lock(self):
        with (self.src / "Cargo.toml").open("a", encoding="utf-8") as f:
            f.write("publish=false\n[workspace]\n")
        with patch.object(repo.subprocess, "run") as run:
            with self.assertRaisesRegex(ValueError, "unpublished draft"):
                repo.compile_source(self.src, offline=True)
            with (self.src / "source.toml").open("a", encoding="utf-8") as f:
                f.write("draft=true\n")
            (self.src / "src").mkdir()
            (self.src / "src/lib.rs").touch()
            with self.assertRaisesRegex(ValueError, "independently reviewed lock"):
                repo.compile_source(self.src, offline=True)
            run.assert_not_called()

    def test_locked_cargo_uses_root_relative_and_absolute_targets(self):
        for target in ["isolated", str(self.root / "separate"), ""]:
            with self.subTest(target=target), patch.dict(os.environ, {"CARGO_TARGET_DIR": target}):
                with patch.object(repo.subprocess, "run") as run, patch.object(
                    Path, "exists", return_value=True
                ), patch.object(Path, "is_file", return_value=True):
                    output = repo.target_directory() / "wasm32-unknown-unknown" / "release"
                    run.return_value.stdout = self.artifact(output / f"{PACKAGE}.wasm")
                    result = repo.compile_source(self.src)
                self.assertIn("--locked", run.call_args.args[0])
                self.assertEqual(run.call_args.kwargs["cwd"], self.root)
                expected = self.root / (target or "target") / "wasm32-unknown-unknown"
                self.assertEqual(result, expected / "release" / f"{PACKAGE}.wasm")

    def test_failed_build_preserves_previous_then_retry_replaces(self):
        self.build()
        original = self.contents()
        self.version(2)
        self.payload.write_bytes(wasm(b"new"))
        with patch.object(repo, "optimize_wasm", side_effect=RuntimeError("test")):
            with self.assertRaises(RuntimeError):
                self.build()
        self.assertEqual(self.contents(), original)
        self.build()
        self.assertNotEqual(self.contents(), original)
        self.assertEqual(self.entry()["id"], SOURCE_ID)

    def test_release_remaps_local_paths_without_splitting_existing_flags(self):
        private = self.root.parent / "private cache"
        target = self.root.parent / "build files"
        controls = [
            ("CARGO_ENCODED_RUSTFLAGS", "-C\x1flink-arg=a b"),
            ("RUSTFLAGS", "-C opt-level=z"),
            ("CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS", "-C debug-assertions=no"),
            ("CARGO_BUILD_RUSTFLAGS", "-C overflow-checks=yes"),
        ]
        for key, value in controls:
            with self.subTest(key=key), patch.dict(os.environ, {
                "CARGO_HOME": str(private), "CARGO_TARGET_DIR": str(target), key: value,
            }), patch.object(repo.subprocess, "run") as run, patch.object(
                Path, "is_file", return_value=True
            ):
                for other, _ in controls:
                    if other != key:
                        os.environ.pop(other, None)
                output = repo.target_directory() / "wasm32-unknown-unknown" / "release"
                run.return_value.stdout = self.artifact(output / f"{PACKAGE}.wasm")
                repo.compile_source(self.src)
                env = run.call_args.kwargs.get("env", {})
                flags = env.get("CARGO_ENCODED_RUSTFLAGS", "").split("\x1f")
                expected = value.split("\x1f" if "\x1f" in value else " ")
                self.assertTrue(flags[:2] == expected)
                for path in (self.root, private, target):
                    self.assertTrue(any(f.startswith(f"--remap-path-prefix={path}=") for f in flags))

    def test_local_path_leak_cannot_replace_the_previous_package(self):
        self.build()
        original = self.contents()
        private = self.root.parent / "private cache"
        target = self.root.parent / "build files"
        with patch.dict(os.environ, {"CARGO_HOME": str(private), "CARGO_TARGET_DIR": str(target)}):
            for root in (self.root, private, repo.target_directory()):
                for raw in {str(root), root.as_posix()}:
                    self.payload.write_bytes(wasm(b"prefix\0" + raw.encode() + b"/source.rs"))
                    with self.assertRaisesRegex(ValueError, "local build path") as error:
                        self.build(gzip_transfer=True)
                    self.assertFalse(raw in str(error.exception))
                    self.assertEqual(self.contents(), original)
        self.payload.write_bytes(wasm(b"clean"))
        self.version(2)
        self.build()
        self.assertNotEqual(self.contents(), original)

    def test_unknown_output_and_extra_files_are_preserved(self):
        self.out.mkdir()
        marker = self.out / "readme.txt"
        marker.write_bytes(b"keep")
        with self.assertRaises(ValueError):
            self.build()
        self.assertEqual(marker.read_bytes(), b"keep")
        self.out = self.root / "valid"
        self.build()
        (self.out / "wasm" / "notes.wasm").write_bytes(b"unlisted")
        previous = self.contents()
        with self.assertRaises(ValueError):
            self.build()
        self.assertEqual(self.contents(), previous)

    def test_edited_index_or_wasm_never_qualifies_as_disposable_output(self):
        for name in ["index.json", f"wasm/{SOURCE_ID}.wasm"]:
            self.out = self.root / Path(name).stem
            self.build()
            (self.out / name).write_bytes(b"edited")
            previous = self.contents()
            with self.assertRaises(ValueError):
                self.build()
            self.assertEqual(self.contents(), previous)

    def test_replacement_failure_rolls_back(self):
        self.build()
        previous = self.contents()
        self.version(2)
        self.payload.write_bytes(wasm(b"new"))
        rename = Path.rename
        failed = False

        def fail_once(path, destination):
            nonlocal failed
            if destination == self.out and not failed:
                failed = True
                raise OSError("test replacement failure")
            return rename(path, destination)

        with patch.object(Path, "rename", fail_once), self.assertRaises(OSError):
            self.build()
        self.assertTrue(failed)
        self.assertEqual(self.contents(), previous)

    def test_icon_metadata_pins_exact_bytes_and_v1_without_hashes_rebuilds(self):
        self.build()
        entry = self.entry()
        self.assertIsNone(entry["icon_url"])
        self.assertNotIn("icon_sha256", entry)
        self.assertNotIn("icon_size", entry)
        data = png(256, 256)
        (self.src / "icon.png").write_bytes(data)
        self.build()
        entry = self.entry()
        self.assertEqual(entry["icon_url"], f"{BASE}/icons/{SOURCE_ID}.png")
        self.assertEqual(entry["icon_sha256"], hashlib.sha256(data).hexdigest())
        self.assertEqual(entry["icon_size"], len(data))
        icon = self.out / "icons" / f"{SOURCE_ID}.png"
        self.assertEqual(icon.read_bytes(), data)
        for name in ("index.json", "index.min.json"):
            index = self.out / name
            old = json.loads(index.read_bytes())
            for key in ("icon_size", "icon_sha256"):
                old["sources"][0].pop(key)
            index.write_text(json.dumps(old), encoding="utf-8")
        self.build()
        self.assertEqual(self.entry(), entry)
        icon.write_bytes(png())
        with self.assertRaises(ValueError):
            self.build()
        self.assertEqual(icon.read_bytes(), png())

    def test_invalid_or_animated_art_never_replaces_a_good_package(self):
        icon = self.src / "icon.png"
        icon.write_bytes(png(interlace=1))
        self.build()
        original = self.contents()
        bad_crc = png()[:-1] + bytes([png()[-1] ^ 1])
        invalid = [
            b"", b"not png", png()[:-1], bad_crc, png() + b"trailing",
            png(0, 1), png(257, 1), png(1, 257), png(extra=chunk(b"acTL", b"\0" * 8)),
            png(extra=chunk(b"fcTL")), png(extra=chunk(b"fdAT")),
            png(extra=chunk(b"tEXt", b"x" * (128 * 1024))),
            png(pixels=b"\x05" + b"x" * 4), png(pixels=b"x" * 100000),
        ]
        for i, data in enumerate(invalid):
            with self.subTest(case=i):
                icon.write_bytes(data)
                with self.assertRaises(ValueError):
                    self.build()
                self.assertEqual(self.contents(), original)
                icon.write_bytes(png(interlace=1))
                self.build()

    def test_precompressed_transfer_is_opt_in_smaller_and_index_invariant(self):
        body = wasm(b"test payload" * 1000)
        self.payload.write_bytes(body)
        self.build()
        original = self.contents()
        index = self.entry()
        self.assertEqual(index["wasm_url"], f"{BASE}/wasm/{SOURCE_ID}.wasm")
        self.assertEqual(index["sha256"], hashlib.sha256(body).hexdigest())
        self.assertEqual(index["abi"], 1)
        sidecar = self.out / "wasm" / f"{SOURCE_ID}.wasm.gz"
        self.assertFalse(sidecar.exists())
        self.build(gzip_transfer=True)
        packed = sidecar.read_bytes()
        self.assertLess(len(packed), len(body))
        self.assertEqual(gzip.decompress(packed), body)
        self.assertEqual(packed[4:8], b"\0" * 4)
        self.assertEqual(self.entry(), index)
        self.build(gzip_transfer=True)
        self.assertEqual(sidecar.read_bytes(), packed)
        self.build()
        self.assertEqual(self.contents(), original)
        self.payload.write_bytes(wasm(b"x"))
        self.version(2)
        self.build(gzip_transfer=True)
        self.assertFalse(sidecar.exists())

    def test_foreign_compressed_sibling_is_never_discarded(self):
        self.payload.write_bytes(wasm(b"x" * 8192))
        self.build(gzip_transfer=True)
        sidecar = self.out / "wasm" / f"{SOURCE_ID}.wasm.gz"
        sidecar.write_bytes(gzip.compress(b"z" * 512000, mtime=0))
        previous = self.contents()
        with self.assertRaises(ValueError):
            self.build()
        self.assertEqual(self.contents(), previous)

    def test_build_target_must_not_write_under_live_output(self):
        self.build()
        previous = self.contents()
        for target in [self.out, self.out / "child", Path("repo") / "nested"]:
            with self.subTest(target=target), patch.dict(os.environ, {"CARGO_TARGET_DIR": str(target)}):
                with patch.object(repo, "compile_source", return_value=self.payload) as compile_source:
                    with self.assertRaises(ValueError):
                        repo.build_repo(self.out, BASE, "Test")
                    compile_source.assert_not_called()
                self.assertEqual(self.contents(), previous)

    def test_if_restore_is_blocked_the_original_remains_recoverable(self):
        self.build()
        original = self.contents()
        self.version(2)
        self.payload.write_bytes(wasm(b"new"))
        rename = Path.rename

        def block_destination(path, destination):
            if destination == self.out:
                raise OSError("test replacement and restore failure")
            return rename(path, destination)

        with patch.object(Path, "rename", block_destination), self.assertRaises(OSError):
            self.build()
        previous, = self.root.glob(".source-build-*/previous")
        self.out = previous
        self.assertEqual(self.contents(), original)

    def test_windows_rename_contention_retries_and_stops_before_rollback(self):
        self.build()
        rename = Path.rename
        self.version(2)
        self.payload.write_bytes(wasm(b"retry"))

        def blocked(path, destination):
            nonlocal attempts
            if path.name == "new":
                attempts += 1
                if attempts <= failures:
                    error = PermissionError("test busy folder")
                    error.winerror = 5
                    raise error
            return rename(path, destination)

        attempts, failures = 0, 1
        with patch.object(Path, "rename", blocked):
            self.build()
        self.assertEqual(attempts, 2)
        previous = self.contents()
        self.version(3)
        self.payload.write_bytes(wasm(b"blocked"))
        attempts, failures = 0, 100
        with patch.object(Path, "rename", blocked), self.assertRaises(PermissionError):
            self.build()
        self.assertLessEqual(attempts, 4)
        self.assertEqual(self.contents(), previous)

    def test_linked_inputs_and_outputs_are_rejected(self):
        # Simulate the filesystem flag on Windows runners without link privileges.
        original = repo.redirected
        linked = self.src / "icon.png"
        linked.write_bytes(png())
        with patch.object(repo, "redirected", lambda path: path == linked or original(path)):
            with self.assertRaises(ValueError):
                self.build()
        self.assertFalse(self.out.exists())
        self.build()
        previous = self.contents()
        linked = self.out / "wasm"
        with patch.object(repo, "redirected", lambda path: path == linked or original(path)):
            with self.assertRaises(ValueError):
                self.build()
        self.assertEqual(self.contents(), previous)
