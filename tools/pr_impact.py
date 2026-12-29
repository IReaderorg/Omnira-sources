"""Select PR checks from trusted tooling and compare offline guest builds."""
from __future__ import annotations

from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import posixpath
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from urllib.parse import unquote, urlsplit

import build_repo as repo
import source


@contextmanager
def checkout(root: Path):
    """Keep the tool implementations and CLI pins from the trusted base."""
    previous = repo.ROOT, source.ROOT
    repo.ROOT = source.ROOT = root
    try:
        yield
    finally:
        repo.ROOT, source.ROOT = previous


def metadata(path: Path) -> dict:
    return tomllib.loads(repo.bounded_file(path, 128 * 1024).decode())


def path_dependencies(manifest, folder, workspace):
    for group in (manifest, *manifest.get("target", {}).values()):
        for key in ("dependencies", "build-dependencies", "dev-dependencies"):
            for alias, spec in group.get(key, {}).items():
                if not isinstance(spec, dict):
                    continue
                root = folder
                if spec.get("workspace"):
                    root, spec = ".", workspace[alias]
                if isinstance(spec, dict) and "path" in spec:
                    path = posixpath.normpath(posixpath.join(root, spec["path"]))
                    if path.startswith(("../", "/")) or path == ".." or "\\" in path:
                        raise ValueError("Local dependency outside the workspace")
                    yield path


class Project:
    def __init__(self, root: Path):
        self.crates = {}
        self.manifests = set()
        self.versions = {}
        self.deps = {}
        self.rows = {}
        self.owners = {}
        self.drafts = set()
        self.candidates = set()
        self.independent = set()
        self.lock = {}
        self.lock_header = {}
        if (root / "Cargo.lock").exists():
            lock = tomllib.loads(repo.bounded_file(root / "Cargo.lock", repo.MAX_INDEX_BYTES).decode())
            rows = lock.pop("package")
            self.lock = {(p["name"], p["version"], p.get("source")): p for p in rows}
            self.lock_header = lock if len(self.lock) == len(rows) else None
        self.config = metadata(root / "Cargo.toml")
        self.members = self.config["workspace"].pop("members", [])
        workspace = self.config["workspace"].get("dependencies", {})
        for path in root.rglob("Cargo.toml"):
            folder = path.parent.relative_to(root).as_posix()
            if folder == "." or folder.split("/")[0] in {"local-trials", "target", ".git"}:
                continue
            self.manifests.add(folder)
            manifest = metadata(path)
            if "package" not in manifest:
                continue
            name = manifest["package"]["name"]
            if not re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_-]*", name):
                raise ValueError("Invalid Cargo package name")
            self.crates[folder] = name
            self.versions[folder] = manifest["package"].get("version")
            self.deps[folder] = set(path_dependencies(manifest, folder, workspace))

        with checkout(root):
            folders = repo.author_packages()
        seen = set()
        for directory in folders:
            folder = directory.relative_to(root).as_posix()
            if folder not in self.crates:
                raise ValueError("Source manifest without a Cargo package")
            if repo.standalone_draft(directory):
                if folder not in self.config["workspace"].get("exclude", []):
                    raise ValueError("Isolated draft must be excluded explicitly from the root workspace")
                self.independent.add(folder)
            first = metadata(directory / "source.toml")
            stage = repo.source_stage(first)
            with checkout(root):
                repo.extractor_release(directory, first, stage)
            first.pop("draft", None)
            first.pop("release_candidate", None)
            for row in repo.source_manifests(first, seen):
                sid = row["id"]
                repo.release_references(row)
                if (type(row.get("abi", 1)) is not int or row.get("abi", 1) != repo.SUPPORTED_ABI
                        or type(row.get("nsfw", False)) is not bool):
                    raise ValueError("Unsupported manifest field or ABI")
                if not re.fullmatch(r"multi|[a-z]{2,3}(?:-[a-z0-9]{2,8}){0,2}", row["lang"].lower()):
                    raise ValueError("Invalid source language")
                for group in ("origins", "cover_origins"):
                    origins = row.get(group, [])
                    if (not isinstance(origins, list) or len(origins) > 32
                            or len(set(origins)) != len(origins) or (group == "origins" and not origins)):
                        raise ValueError("Invalid source permissions")
                    for origin in origins:
                        repo.validate_origin(origin)
                if stage == "draft":
                    self.drafts.add(sid)
                elif stage == "candidate":
                    self.candidates.add(sid)
                self.rows[sid], self.owners[sid] = row, folder
        for sid, row in self.rows.items():
            for dep in row.get("dependencies", []):
                if dep in self.owners:
                    self.deps[self.owners[sid]].add(self.owners[dep])


def permissions(row):
    return {f"{name} {origin}" for name in ("origins", "cover_origins")
            for origin in row.get(name, [])}


def documentation(path):
    return path.endswith(".md") or path.startswith("docs/")


def same_toml(a, b):
    # In Python, true, 1 and 1.0 compare equal. Cargo distinguishes them.
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same_toml(v, b[k]) for k, v in a.items())
    if isinstance(a, list):
        return len(a) == len(b) and all(same_toml(x, y) for x, y in zip(a, b))
    return a == b


def added_guests(old: Project, new: Project) -> set[str]:
    """Recognize only unambiguous guest additions. Empty means run the workspace."""
    if not same_toml(old.config, new.config) or not old.manifests <= new.manifests:
        return set()
    # A fixed list of existing standalone guests does not affect a new
    # workspace member. Any glob, unknown exclusion or draft transition
    # still needs the full run, as does a change to the exclusions above.
    excluded = new.config["workspace"].get("exclude", [])
    if (not isinstance(excluded, list)
            or any(not isinstance(p, str)
                   or not re.fullmatch(r"[\w-]+(?:/[\w-]+)*", p, re.ASCII) for p in excluded)
            or len(set(excluded)) != len(excluded)
            or set(excluded) != old.independent
            or set(excluded) != new.independent):
        return set()
    globs = {f"sources/{category}/*/*" for category in repo.SOURCE_CATEGORIES}
    globs.update({"sources/*/*", "templates/*", "extractors/*"})
    for members in (old.members, new.members):
        if (not isinstance(members, list)
                or any(not isinstance(p, str)
                       or (p not in globs and not re.fullmatch(r"[\w-]+(?:/[\w-]+)*", p, re.ASCII))
                       for p in members)
                or len({p.lower() for p in members}) != len(members)):
            return set()
    before, after = set(old.members), set(new.members)
    if not before < after or [p for p in new.members if p in before] != old.members:
        return set()
    added = after - before
    guests = set(new.owners.values())
    selected, covered = set(), set()
    # Match whole path segments only. Never expand PR-supplied filesystem globs.
    for folder in new.manifests:
        pattern = f"{PurePosixPath(folder).parent.parent}/*/*"
        matches = {folder, pattern} & after
        if folder in old.manifests:
            if matches & added:
                return set()
            continue
        if (folder not in guests or len(matches) != 1
                or any(folder.startswith(path + "/") for path in excluded)
                or not re.fullmatch(r"[\w-]+", PurePosixPath(folder).name, re.ASCII)
                or not new.deps[folder] <= new.crates.keys()):
            return set()
        covered.update(matches)
        selected.add(folder)
    if (not added <= covered or len({p.lower() for p in new.manifests}) != len(new.manifests)
            or len({n.lower().replace("-", "_") for n in new.crates.values()}) != len(new.crates)):
        return set()

    # A scaffold appends one local lock record per crate. Existing packages,
    # registry pins and all other lock metadata must be untouched.
    if (old.lock_header is None or not same_toml(old.lock_header, new.lock_header)
            or any(not same_toml(row, new.lock.get(key)) for key, row in old.lock.items())):
        return set()
    existing = {name for name, _, _ in old.lock}
    expected = set()
    for folder in selected:
        name, version = new.crates[folder], new.versions[folder]
        if name in existing or not isinstance(version, str):
            return set()
        key = name, version, None
        row = new.lock.get(key)
        if (not row or row.keys() - {"name", "version", "dependencies"}
                or not isinstance(row.get("dependencies", []), list)
                or any(not isinstance(dep, str) for dep in row.get("dependencies", []))):
            return set()
        expected.add(key)
    return selected if new.lock.keys() - old.lock.keys() == expected else set()


def rust_module_users(revisions, folders):
    """Find literal cross-package #[path] and include! consumers in both Git trees.

    Only names come back from Git. Nothing in the PR runs or is checked out.
    A reference in a comment may conservatively add a package to the plan.
    """
    patterns = [arg for folder in sorted(folders) for arg in ("-e", folder + "/")]
    for rev in revisions:
        try:
            names = git("grep", "--no-textconv", "--no-color", "-l", "-z", "-F",
                        *patterns, rev, "--", "*.rs")
        except subprocess.CalledProcessError as error:
            if error.returncode != 1:
                raise
            continue
        for name in names.split(b"\0"):
            if name:
                prefix, sep, path = name.decode().partition(":")
                if not sep or prefix != rev:
                    raise ValueError("Expected a revision-qualified Rust path")
                if not path.startswith("local-trials/"):
                    yield path


def plan(old: Project, new: Project, changed: list[str], *, revisions=()) -> dict:
    folders = old.crates.keys() | new.crates.keys()
    touched = set()
    labels = set()
    sdk = full = tools = False
    docs = any(map(documentation, changed))
    for path in changed:
        if documentation(path) or path.startswith("local-trials/"):
            continue
        if path.startswith("sdk/") or path == "tools/cli.toml":
            sdk = full = True
        elif path == "Cargo.toml":
            if old.config["workspace"].get("dependencies", {}).get("omnira_source_sdk") != new.config["workspace"].get("dependencies", {}).get("omnira_source_sdk"):
                sdk = full = True
            guests = added_guests(old, new)
            touched.update(guests)
            full |= not guests
        elif path == "Cargo.lock":
            # A new in-tree crate also changes the lockfile. External dependency
            # changes or an unrecognized lockfile change require the full run.
            delta = {k for k in old.lock.keys() | new.lock.keys() if old.lock.get(k) != new.lock.get(k)}
            local = {name for name, _, origin in delta if origin is None}
            for graph in (old, new):
                touched.update(p for p, name in graph.crates.items() if name in local)
            full |= (not delta or old.lock_header is None or not same_toml(old.lock_header, new.lock_header)
                     or any(origin is not None for _, _, origin in delta)
                     or not local <= (set(old.crates.values()) | set(new.crates.values())))
            if "sdk" in touched:
                sdk = full = True
        elif path in {"tools/pr_impact.py", "tools/test_pr_impact.py", ".github/workflows/source-pr.yml"}:
            tools = True
        elif path.startswith("tools/cases/") and path.endswith(".json"):
            matches = {p for p in folders if p.startswith("sources/") and PurePosixPath(p).name == PurePosixPath(path).stem}
            touched.update(matches)
            full |= not matches
        else:
            owning = next((p.as_posix() for p in PurePosixPath(path).parents if p.as_posix() in folders), None)
            if owning:
                touched.add(owning)
            else:
                # Unknown shared inputs, workspace pins and release tooling fail wide.
                full = True
    if full:
        touched.update(folders)
    else:
        # Keep both graphs: a removed dependency or a moved crate can affect
        # users of the old path as well as users of the replacement.
        reverse = {}
        for project in (old, new):
            for folder, deps in project.deps.items():
                for dep in deps:
                    reverse.setdefault(dep, set()).add(folder)
        work = list(touched)
        scanned = set()
        while work:
            while work:
                for user in reverse.get(work.pop(), ()):
                    if user not in touched:
                        touched.add(user)
                        work.append(user)
            shared = {p for p in touched - scanned if p.startswith(("extractors/", "templates/"))}
            if not shared or not revisions:
                break
            # Bound the argument list and number of Git passes for long chains.
            # Fall back to the complete workspace on any unknown shared owner.
            scanned.update(shared)
            if len(scanned) > 64 or sum(map(len, scanned)) > 8192:
                full = True
            else:
                for path in rust_module_users(revisions, shared):
                    owner = next((p.as_posix() for p in PurePosixPath(path).parents
                                  if p.as_posix() in folders), None)
                    if owner is None:
                        full = True
                        break
                    if owner not in touched:
                        touched.add(owner)
                        work.append(owner)
            if full:
                touched.update(folders)
                break
    ids = sorted({sid for project in (old, new)
                  for sid, folder in project.owners.items() if folder in touched})
    if sdk:
        labels.add("review:sdk")
    if docs:
        labels.add("source:docs")
    for sid in ids:
        before, after = old.rows.get(sid, {}), new.rows.get(sid, {})
        if (permissions(after) - permissions(before)
                or before.get("ireader_ids") != after.get("ireader_ids")
                or before.get("extractor_release_sha256") != after.get("extractor_release_sha256")
                or before.get("public_preview", False) != after.get("public_preview", False)
                or (sid in (old.drafts | old.candidates) and sid in new.rows and sid not in (new.drafts | new.candidates))
                or (before and after and before.get("nsfw", False) != after.get("nsfw", False))):
            labels.add("review:permissions")
        row = after or before
        labels.add("lang:" + row["lang"].lower())
        for kind in row.get("supported_types", ["unspecified"]):
            labels.add("media:" + kind)
    # Cargo -p from the root cannot select another workspace. Keep its IDs,
    # dependencies, permission review and own locked commands in the same plan.
    isolated = sorted(new.independent & touched)
    crates = sorted({new.crates[p] for p in touched if p in new.crates and p not in new.independent})
    return {"full": full, "sdk": sdk, "docs": docs, "tools": tools or full,
            "crates": crates, "isolated": isolated, "ids": ids, "labels": sorted(labels),
            "review": sdk or "review:permissions" in labels}


def describe(old, new, impact):
    yield "### Source review"
    yield "Scope: " + ("workspace" if impact["full"] else ", ".join(impact["crates"]) or "no Rust packages")
    if impact["review"]:
        yield "A maintainer must approve this exact head revision."
    for sid in impact["ids"]:
        before, after = old.rows.get(sid, {}), new.rows.get(sid, {})
        changes = []
        for sign, grants in (("+", permissions(after) - permissions(before)),
                             ("−", permissions(before) - permissions(after))):
            changes.extend(f"{sign} {grant}" for grant in sorted(grants))
        for name in ("dependencies", "requirements", "nsfw", "ireader_ids",
                     "public_preview", "extractor_release_sha256"):
            if before.get(name) != after.get(name):
                changes.append(f"{name}: {before.get(name, '—')} → {after.get(name, '—')}")
        if sid in (old.drafts | old.candidates) and sid in new.rows and sid not in (new.drafts | new.candidates):
            changes.append("unpublished → release catalog")
        if not after:
            changes.append("removed")
        if changes:
            yield f"- {sid}: " + "; ".join(changes)
    for folder, name in sorted(new.crates.items()):
        if name not in impact["crates"] and folder not in impact.get("isolated", []):
            continue
        previous = {old.crates.get(p, "unknown") for p in old.deps.get(folder, ())}
        proposed = {new.crates.get(p, "unknown") for p in new.deps[folder]}
        if previous != proposed:
            yield f"- {name} local dependencies: {sorted(previous)} → {sorted(proposed)}"
        elif proposed:
            yield f"- {name} uses {', '.join(sorted(proposed))}"


def git(*args, cwd=None, data=None):
    return subprocess.check_output(["git", *args], cwd=cwd, input=data)


def changes(root, base, revision):
    data = git("diff", "--no-ext-diff", "--no-textconv", "--name-only", "--no-renames",
               "-z", base, revision, "--", cwd=root)
    return [name.decode() for name in data.split(b"\0") if name]


def read_manifests(revision, destination):
    """Materialize only bounded, regular TOML data. Never check out a PR in a trusted job."""
    files = []
    total = 0
    for record in git("ls-tree", "-rlz", revision).split(b"\0"):
        if not record:
            continue
        info, name = record.split(b"\t", 1)
        path = PurePosixPath(name.decode())
        if path.parts[0] == "local-trials" or path.name not in {"Cargo.toml", "source.toml", "Cargo.lock"}:
            continue
        mode, kind, digest, size = info.split()
        limit = repo.MAX_INDEX_BYTES if name == b"Cargo.lock" else 128 * 1024
        if (kind != b"blob" or mode not in {b"100644", b"100755"} or int(size) > limit
                or path.is_absolute() or ".." in path.parts or b"\\" in name):
            raise ValueError("Expected regular workspace manifests")
        total += int(size)
        if total > 32 * 1024 * 1024:
            raise ValueError("Workspace manifests exceed the review budget")
        files.append((destination / path, digest, int(size)))
    data = git("cat-file", "--batch", data=b"".join(digest + b"\n" for _, digest, _ in files))
    offset = 0
    for path, digest, size in files:
        end = data.index(b"\n", offset)
        if data[offset:end].split() != [digest, b"blob", str(size).encode()]:
            raise ValueError("Unexpected manifest object")
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as output:
            output.write(data[end + 1:end + 1 + size])
        offset = end + size + 2


def summary(lines):
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as output:
        for line in lines:
            print(line, file=output)


def classify():
    revision, *parents = git("rev-list", "--parents", "-n", "1", "FETCH_HEAD").decode().split()
    if parents != [os.environ["BASE_SHA"], os.environ["HEAD_SHA"]]:
        raise ValueError("The PR changed. Review its latest merge revision.")
    paths = changes(repo.ROOT, parents[0], revision)
    if paths and all(map(documentation, paths)):
        impact = {"full": False, "sdk": False, "docs": True, "tools": False,
                  "crates": [], "ids": [], "labels": ["source:docs"], "review": False}
        summary(["Documentation only. Checking local links and merge conflicts."])
    else:
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            read_manifests(revision, root)
            old, new = Project(repo.ROOT), Project(root)
            impact = plan(old, new, paths, revisions=(parents[0], revision))
        summary(describe(old, new, impact))
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        print(f"revision={revision}", file=output)
        print("impact=" + json.dumps(impact, separators=(",", ":")), file=output)
        print("rust=" + json.dumps(bool(impact["crates"] or impact["ids"] or impact["full"])), file=output)


def check_docs(root, paths):
    """Check changed local Markdown without following remote links."""
    for path in paths:
        page = root / path
        if not documentation(path) or not page.exists():
            continue
        if not page.resolve().is_relative_to(root) or page.is_symlink():
            raise ValueError("Documentation outside the checkout")
        if page.suffix != ".md":
            continue
        contents = repo.bounded_file(page, repo.MAX_INDEX_BYTES).decode()
        if re.search(r"^(?:<<<<<<< |>>>>>>> )", contents, re.M):
            raise ValueError("Unresolved documentation conflict")
        for link in re.findall(r"\]\(([^()\s]+)\)", contents):
            url = urlsplit(link)
            if url.scheme or url.netloc or not url.path:
                continue
            name = unquote(url.path)
            target = ((root if name.startswith("/") else page.parent) / name.lstrip("/")).resolve()
            if not target.is_relative_to(root) or not target.exists():
                raise ValueError("Broken local Markdown link")


def packages(root, output, impact):
    """Use the real catalog writer, including its variant and draft rules."""
    with checkout(root):
        if impact["full"]:
            subprocess.run([sys.executable, "-B", "tools/build_repo.py", "--out-dir", str(output),
                            "--base-url", repo.DEFAULT_BASE_URL, "--repo-name", repo.DEFAULT_REPO_NAME],
                           cwd=root, check=True)
        else:
            ids = set(impact["ids"])
            selected = sorted({folder for _, _, sid, folder in source.packages() if sid in ids})
            selected = [folder for folder in selected if repo.source_stage(metadata(folder / "source.toml")) in ("released", "preview")]
            if any(not (folder.resolve().is_relative_to(root / "sources") or
                        folder.resolve().parent == root / "extractors") for folder in selected):
                raise ValueError("Source selection outside the checkout")
            if not selected:
                return {"repo_version": 1, "sources": []}, {}
            repo.write_package(output, repo.DEFAULT_BASE_URL, repo.DEFAULT_REPO_NAME,
                               gzip_transfer=False, source_dirs=selected)
        if not repo.check_output(output):
            raise ValueError("No package output")
        index = json.loads(repo.bounded_file(output / "index.json", repo.MAX_INDEX_BYTES))
        if index != json.loads(repo.bounded_file(output / "index.min.json", repo.MAX_INDEX_BYTES)):
            raise ValueError("Package indexes disagree")
        repo.catalog_versions(index)
        files = {}
        for row in index["sources"]:
            sid = row["id"]
            name = PurePosixPath(urlsplit(row["wasm_url"]).path).name
            path = output / "wasm" / name
            data = repo.bounded_file(path, repo.MAX_WASM_BYTES)
            if not data or hashlib.sha256(data).hexdigest() != row["sha256"]:
                raise ValueError("Packaged guest does not match the index")
            files[sid] = path
        return index, files


def sizes(previous, proposed):
    yield "### Optimized WASM"
    yield "| Source | Base bytes | Proposed bytes | Change |"
    yield "| --- | ---: | ---: | ---: |"
    for sid in sorted(previous.keys() | proposed.keys()):
        before = previous[sid].stat().st_size if sid in previous else 0
        after = proposed[sid].stat().st_size if sid in proposed else 0
        yield f"| {sid} | {before} | {after} | {after-before:+d} |"


NOVELS = {"org.omnira.testsource", "org.omnira.en.freewebnovel"}
LEGACY_REJECTION = (b"error: target host lacks the selected ABI, package selection or a required "
                    b"capability. Review target.sources and retain a compatible previous build")


def unique_fields(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("Duplicate JSON field in compatibility input")
    return fields


def guest_inputs(root, sid):
    with checkout(root):
        _, _, selected, folder = source.select(sid)
    if selected != sid:
        raise ValueError("Expected the exact source ID")
    rows = repo.source_manifests(metadata(folder / "source.toml"))
    row = next(item for item in rows if item["id"] == sid)
    for path in (folder / "cases.json", root / "tools" / "cases" / f"{folder.name}.json"):
        if repo.redirected(path) or not path.resolve().is_relative_to(root.resolve()):
            raise ValueError("Unsafe offline fixture path")
        if path.exists():
            if not path.is_file():
                raise ValueError("Expected a regular fixture")
            return row, path
    return row, None


def legacy_outcome(cli, row, artifact, *, proposed_types=None):
    """Allow only the pinned CLI's explicit, capability-only legacy rejection."""
    binary, info, pin = cli
    sid = row["id"]
    if "inspect" not in info["commands"] or artifact.suffix.lower() != ".wasm":
        raise ValueError("Expected the approved inspector and a WASM package")
    data = repo.bounded_file(artifact, repo.MAX_WASM_BYTES)

    def inspect(*args):
        source.require_binary(binary, pin)
        proc = subprocess.run([str(binary), "inspect", str(artifact), "--source", sid, *args],
                              cwd=repo.ROOT, stdin=subprocess.DEVNULL, capture_output=True, timeout=90)
        if proc.returncode and not (args and proc.returncode == 1
                                    and proc.stderr.rstrip(b"\r\n") == LEGACY_REJECTION):
            raise ValueError("Guest inspection failed")
        report = json.loads(proc.stdout, object_pairs_hook=unique_fields)
        if not isinstance(report, dict):
            raise ValueError("Invalid inspection report")
        return report, proc.returncode

    report, status = inspect("--target-host", "legacy")
    target = report.pop("target", None)
    manifest = report.get("manifest")
    identity = {"abi": repo.SUPPORTED_ABI, "compatible": True, "bytes": len(data),
                "sha256": hashlib.sha256(data).hexdigest()}
    if (not isinstance(manifest, dict) or manifest.get("id") != sid
            or not same_toml(manifest.get("version"), row["version"])
            or any(not same_toml(report.get(k), v) for k, v in identity.items())):
        raise ValueError("Guest inspection does not match the selected release")

    if not same_toml(report.get("ireaderIds", []), row.get("ireader_ids", [])):
        raise ValueError("Compiled IReader identity hints do not match source.toml")

    negotiation = report.get("negotiation", {"enabled": [], "skipped": []})
    if not isinstance(negotiation, dict) or set(negotiation) != {"enabled", "skipped"}:
        raise ValueError("Invalid current host negotiation")
    enabled, skipped = negotiation["enabled"], negotiation["skipped"]
    if (not isinstance(enabled, list) or not isinstance(skipped, list)
            or any(not isinstance(c, dict) or set(c) != {"id", "version", "required"}
                   or not isinstance(c["id"], str) or not c["id"]
                   or type(c["version"]) is not int or c["version"] < 1
                   or type(c["required"]) is not bool for c in enabled + skipped)
            or len({c["id"] for c in enabled + skipped}) != len(enabled + skipped)
            or any(c["required"] for c in skipped)):
        raise ValueError("Invalid current host capability report")
    # The legacy target advertises no extensions. Bind its descriptors to
    # the actual current host negotiation, never to a PR-supplied allowlist.
    missing = [c for c in enabled if c["required"]]
    expected = {"scope": "declaredContractsOnly", "executedOnTarget": False, "legacy": True,
                "abi": repo.SUPPORTED_ABI, "abiMatches": True, "compatible": not missing,
                "sources": [{"source": sid, "compatible": not missing, "requiresVariantSelection": False,
                             "missingRequired": missing, "enabled": [],
                             "needsFallback": skipped + [c for c in enabled if not c["required"]]}]}
    if status != int(bool(missing)) or not same_toml(target, expected):
        raise ValueError("Unexpected legacy target assessment")
    if missing:
        if not all(any(host.get("id") == cap["id"] and same_toml(host.get("version"), cap["version"])
                       for host in info.get("hostContracts", [])) for cap in missing):
            raise ValueError("Missing requirement is not supported by the approved CLI")
        # A pre-types base may have no labels. Both binaries must still require
        # an explicit matching media operation, not just content or resolution.
        declared = row.get("supported_types", [])
        kinds = set(declared if proposed_types is None else proposed_types)
        required = {cap["id"] for cap in missing}
        media = set()
        if required & {"source.playback_index", "source.playback_links"}:
            media.update(("movie", "series", "anime", "audio"))
        if "source.illustrated" in required:
            media.update(("manga", "manhwa", "manhua"))
        if sid in NOVELS or "novel" in declared or not kinds or not kinds <= media:
            raise ValueError("Legacy compatibility is required for this guest")
        current, _ = inspect()
        if not same_toml(report, current):
            raise ValueError("Current and target inspections disagree")
        return target
    return None


def comparison_cases(sid, before, after, destination):
    """Both original fixture files have already passed against their own release."""
    old, old_cases = before
    new, new_cases = after
    if old["version"] == new["version"] or old_cases is None:
        return new_cases

    def without_release(row, path):
        suite = json.loads(repo.bounded_file(path, 4 * 1024 * 1024), object_pairs_hook=unique_fields)
        if suite["source"] != sid:
            raise ValueError("Wrong fixture source")
        pins = []
        for case in suite["cases"]:
            if case["request"] != {"op": "manifest"}:
                continue
            expected = case.get("expect", {}).get("manifest", {})
            if "version" in expected:
                if not same_toml(expected.pop("version"), row["version"]):
                    raise ValueError("Fixture release differs from the reviewed artifact")
                pins.append(case["name"])
        return pins, suite

    prior, original = without_release(old, old_cases)
    pins, candidate = without_release(new, new_cases)
    if not prior and not pins:
        return new_cases
    if new["version"] <= old["version"] or prior != pins or not same_toml(original, candidate):
        raise ValueError("Only the expected manifest release may differ in a versioned comparison")
    with destination.open("xb") as output:
        output.write(json.dumps(candidate, ensure_ascii=False, separators=(",", ":")).encode())
    return destination


def compatibility(root, previous, proposed, required):
    base = repo.ROOT
    with checkout(root):
        if not source.PINS["sha256"].get(source.target()):
            summary(["Runtime replay unavailable. A trusted platform CLI pin is required in tools/cli.toml."])
            if required:
                raise ValueError("SDK compatibility requires the approved standalone CLI")
            return
        cli = source.resolve_cli()
        if required and not NOVELS <= previous.keys() & proposed.keys():
            raise ValueError("Expected both existing ABI 1 guests")
        for sid, artifact in proposed.items():
            current = guest_inputs(root, sid)
            row, cases = current
            outcome = legacy_outcome(cli, row, artifact)
            prior = guest_inputs(base, sid) if sid in previous else None
            baseline = (legacy_outcome(cli, prior[0], previous[sid],
                                       proposed_types=row.get("supported_types", [])) if prior else None)
            if not same_toml(baseline, outcome):
                raise ValueError("Legacy compatibility or required features changed")
            compare = required or outcome is not None
            args = ["--artifact", str(artifact)]
            if cases is None:
                if outcome or (required and sid in NOVELS) or (prior and prior[1]):
                    raise ValueError("Missing ABI 1 regression fixture")
                summary([f"- {sid}: offline replay fixture unavailable."])
                continue
            if source.run(["test", sid, *args, "--cases", str(cases)]):
                raise ValueError("Offline guest replay failed")
            if compare and prior:
                if prior[1] is None and (outcome or sid in NOVELS):
                    raise ValueError("Missing previous ABI 1 regression fixture")
                with checkout(base):
                    if source.run(["test", sid, "--artifact", str(previous[sid]),
                                   "--cases", str(prior[1] or cases)]):
                        raise ValueError("Previous offline guest replay failed")
                with tempfile.TemporaryDirectory() as scratch:
                    fixture = comparison_cases(sid, prior, current, Path(scratch) / "compare.json")
                    if source.run(["compare", sid, str(previous[sid]), *args, "--cases", str(fixture)]):
                        raise ValueError("Offline SDK compatibility comparison failed")


def check(root, impact):
    def run(*args):
        subprocess.run(args, cwd=root, check=True)

    if impact["docs"]:
        check_docs(root, changes(root, os.environ["BASE_SHA"], "HEAD"))
    if impact["tools"]:
        run(sys.executable, "-B", "-m", "unittest", "discover", "-s", "tools", "-p", "test_pr_impact.py", "-v")
    if not impact["full"] and not (impact["crates"] or impact["ids"] or impact.get("isolated")):
        return
    if os.environ.get("CARGO_NET_OFFLINE") != "true" or not shutil.which("wasm-opt"):
        raise ValueError("PR checks require offline Cargo and the pinned Binaryen installation")
    target = "wasm32-unknown-unknown"
    if impact["full"] or impact["crates"]:
        flags = [arg for name in impact["crates"] for arg in ("-p", name)]
        run("cargo", "fmt", *(["--all"] if impact["full"] else flags), "--", "--check")
        scope = ["--workspace"] if impact["full"] else flags
        run("cargo", "test", "--locked", "--offline", *scope)
        run("cargo", "clippy", "--locked", "--offline", *scope, "--target", target, "--all-targets", "--", "-D", "warnings")
        if impact["sdk"]:
            run("cargo", "check", "--locked", "--offline", "-p", "omnira_source_sdk", "--target", target)
    for folder in impact.get("isolated", []):
        guest = root / folder
        if (not guest.resolve().is_relative_to(root) or repo.redirected(guest)
                or not repo.standalone_draft(guest)):
            raise ValueError("Unexpected isolated draft path")
        # A partial port used to live outside the project. Keep it visible in
        # review without generating locks, binaries or a publishable guest.
        required = ("src/lib.rs", "Cargo.lock")
        missing = []
        for name in required:
            path = guest / name
            if repo.redirected(path.parent) or repo.redirected(path):
                raise ValueError("Independent draft inputs must be regular files")
            if path.is_file():
                continue
            # Relocated partial drafts can be blocked, but removing an existing
            # input must never turn a locked check into a successful skip.
            if (repo.ROOT / folder / name).is_file():
                raise ValueError(f"Restore the existing {name} for {folder}")
            missing.append(name)
        if missing:
            summary([f"Unverified draft {folder} is blocked by missing {', '.join(missing)}."])
            continue
        manifest = ["--manifest-path", str(guest / "Cargo.toml")]
        run("cargo", "fmt", *manifest, "--", "--check")
        run("cargo", "test", "--locked", "--offline", *manifest)
        run("cargo", "clippy", "--locked", "--offline", *manifest, "--target", target,
            "--all-targets", "--", "-D", "warnings")
        run("cargo", "build", "--locked", "--offline", *manifest, "--target", target, "--release")
    if not impact["ids"] and not impact["full"]:
        return
    with tempfile.TemporaryDirectory() as scratch:
        before, previous = packages(repo.ROOT, Path(scratch) / "base", impact)
        after, proposed = packages(root, Path(scratch) / "proposed", impact)
        if previous or proposed:
            summary(sizes(previous, proposed))
        else:
            summary(["No published modules in this selection. Drafts stay outside the index."])
        if before["sources"] and after["sources"]:
            repo.validate_update(before, after)
        if impact["full"]:
            with checkout(root):
                release = repo.target_directory() / target / "release"
                for slug in ("testsource", "freewebnovel"):
                    if not (release / f"source_en_{slug}.wasm").stat().st_size:
                        raise ValueError("Missing release guest")
            run(sys.executable, "-B", "-m", "unittest", "discover", "-s", "tools", "-p", "test_build_repo.py", "-v")
        if proposed or impact["sdk"]:
            compatibility(root, previous, proposed, impact["sdk"])


if __name__ == "__main__":
    if sys.argv[1:] == ["plan"]:
        classify()
    elif len(sys.argv) == 3 and sys.argv[1] == "check":
        check(Path(sys.argv[2]).resolve(strict=True), json.loads(os.environ["IMPACT"]))
    else:
        sys.exit("Use pr_impact.py plan or pr_impact.py check <proposed checkout>.")
