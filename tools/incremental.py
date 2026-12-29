"""Reuse unchanged release guests from the last successful repo publication."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

import build_repo as repo
import pr_impact as impact

PREVIOUS = Path("previous")
OUTPUT = Path("repo")
PLAN = Path("planned")
MANIFEST = "build-manifest.json"


def workers(count):
    # Shard zero always runs the mandatory raw reference guest and size checks.
    return 1 if count <= 5 else 2 if count <= 30 else 4 if count <= 100 else 8


def restore(path, rows, entry):
    if not isinstance(entry, dict) or type(entry.get("size")) is not int:
        return None
    try:
        data = repo.bounded_file(path, repo.MAX_WASM_BYTES)
        if hashlib.sha256(data).hexdigest() != entry.get("sha256"):
            return None
        size = entry["size"]
        if 8 <= size <= len(data) and repo.packaged_wasm(data[:size], rows) == data:
            return data[:size]
    except (OSError, ValueError):
        pass
    return None


def affected(base, head):
    if not isinstance(base, str) or not re.fullmatch("[0-9a-f]{40}", base):
        return None
    if subprocess.run(["git", "merge-base", "--is-ancestor", base, head]).returncode:
        return None
    paths = impact.changes(repo.ROOT, base, head)
    if not paths:
        return set()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        impact.read_manifests(base, root)
        old, new = impact.Project(root), impact.Project(repo.ROOT)
        paths = _build_paths(paths, base, head, old.crates.keys() | new.crates.keys())
        result = impact.plan(old, new, paths, revisions=(base, head))
    return None if result["full"] else set(result["ids"])


def _same_build_code(base, head, path, start, end):
    """Only planning may differ. Changes to the compiler job still invalidate all guests."""
    def parts(revision):
        data = impact.git("show", f"{revision}:{path}", cwd=repo.ROOT)
        if data.count(start) != 1 or data.count(end) != 1 or data.index(start) >= data.index(end):
            raise ValueError("Unknown release planner layout")
        return data.split(start)[0], data.split(end)[1]
    return parts(base) == parts(head)


def _build_paths(paths, base, head, folders):
    from guest_reuse import WORKFLOW
    # The PR checker must still review tooling. Only the release build can
    # skip changes that cannot affect the raw, optimized guest.
    inputs = set()
    for path in paths:
        if path in {"tools/guest_reuse.py", "tools/test_guest_reuse.py", "tools/test_incremental.py"}:
            continue
        if path == WORKFLOW and _same_build_code(base, head, path, b"\n  plan:\n", b"\n  guests:\n"):
            continue
        if path == "tools/incremental.py" and _same_build_code(
                base, head, path, b"\ndef affected(", b"\ndef catalog("):
            continue
        # Standalone reader templates are included directly by guest crates.
        # They have no Cargo.toml, so Cargo's dependency graph cannot see them.
        match = re.fullmatch(r"templates/([a-z0-9_]+)/reader\.rs", path)
        if match and path.rsplit("/", 1)[0] not in folders:
            for revision in (base, head):
                data = impact.git("grep", "--no-textconv", "--no-color", "-l", "-z", "-F",
                                  "-e", path.removeprefix("templates/"), revision, "--", "*.rs",
                                  cwd=repo.ROOT)
                for row in data.split(b"\0"):
                    if row:
                        rev, sep, user = row.decode().partition(":")
                        if not sep or rev != revision:
                            raise ValueError("Unknown reader include")
                        inputs.add(user)
            continue
        inputs.add(path)
    return sorted(inputs)


def previous_inputs(head):
    if os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch":
        return None, {}, None
    try:
        meta = json.loads(repo.bounded_file(PREVIOUS / MANIFEST, 8 * 1024 * 1024))
        if isinstance(meta, dict) and meta.get("format") == 1 and isinstance(meta.get("packages"), dict):
            revision = meta.get("revision")
            return affected(revision, head), meta["packages"], revision
    except (ValueError, OSError, subprocess.CalledProcessError, KeyError, TypeError):
        print("No usable published build manifest. Checking for recoverable batches.")
    return None, {}, None


def plan():
    changed, entries, published = previous_inputs(os.environ["GITHUB_SHA"])
    (PLAN / "reuse").mkdir(parents=True)
    digests = {}
    if PREVIOUS.exists():
        previous = catalog(PREVIOUS)
        (PLAN / "previous.json").write_text(json.dumps(previous))
        digests = {row["id"]: row["sha256"] for row in previous["sources"]}
    selected = {}
    reused = 0
    for folder, rows in repo.release_packages(repo.author_packages()):
        sid = rows[0]["id"]
        raw = None
        if changed is not None and sid not in repo.REFERENCE_GUESTS and not any(r["id"] in changed for r in rows):
            path = PREVIOUS / repo.catalog_group(folder, rows) / "wasm" / (sid + ".wasm")
            entry = entries.get(sid)
            if isinstance(entry, dict) and entry.get("sha256") == digests.get(sid):
                raw = restore(path, rows, entry)
        if raw is None:
            selected[sid] = {r["id"] for r in rows}
        else:
            (PLAN / "reuse" / (sid + ".wasm")).write_bytes(raw)
            reused += 1
    from guest_reuse import recover
    missing = {sid: ids for sid, ids in selected.items() if sid not in repo.REFERENCE_GUESTS}
    recovered = recover(os.environ["GITHUB_SHA"], missing, PLAN / "reuse", affected, published)
    selected = [sid for sid in selected if sid not in recovered]
    reused += len(recovered)
    (PLAN / "build.json").write_text(json.dumps(selected))
    count = workers(len(set(selected) - repo.REFERENCE_GUESTS))
    print(f"Building {len(selected)} packages including references, reusing {reused}")
    with open(os.environ["GITHUB_OUTPUT"], "a") as out:
        print("matrix=" + json.dumps(list(range(count))), file=out)
        print(f"count={count}", file=out)


def catalog(root):
    result = {"repo_version": 1, "sources": [], "releases": []}
    for path in [root / "index.min.json", *sorted(root.glob("manga-*/index.min.json"))]:
        index = json.loads(repo.bounded_file(path, repo.MAX_INDEX_BYTES))
        repo.catalog_versions(index)
        for key in ("sources", "releases"):
            result[key].extend(index.get(key, []))
    repo.catalog_versions(result)
    return result


def record(count):
    shards = repo.shard_files(Path("batches"), count)
    current = catalog(OUTPUT)
    if (PLAN / "previous.json").exists():
        repo.validate_update(json.loads((PLAN / "previous.json").read_text()), current)
    entries = {}
    for folder, rows in repo.release_packages(repo.author_packages()):
        sid = rows[0]["id"]
        path = OUTPUT / repo.catalog_group(folder, rows) / "wasm" / (sid + ".wasm")
        data = repo.bounded_file(path, repo.MAX_WASM_BYTES)
        entries[sid] = {"sha256": hashlib.sha256(data).hexdigest(),
                        "size": shards[path.name].stat().st_size}
    (OUTPUT / MANIFEST).write_text(json.dumps(
        {"format": 1, "revision": os.environ["GITHUB_SHA"], "packages": entries},
        sort_keys=True, separators=(",", ":")) + "\n")


def merge():
    for path in (PLAN / "reuse").glob("*.wasm"):
        with (Path("batches/guest-0") / path.name).open("xb") as out:
            out.write(repo.bounded_file(path, repo.MAX_WASM_BYTES))


if __name__ == "__main__":
    if sys.argv[1] == "plan":
        plan()
    elif sys.argv[1] == "build":
        selected = set(json.loads((PLAN / "build.json").read_text()))
        repo.build_shard(Path("batch"), int(sys.argv[2]), int(sys.argv[3]), selected=selected)
    elif sys.argv[1] == "merge":
        merge()
    elif sys.argv[1] == "record":
        record(int(sys.argv[2]))
    else:
        raise SystemExit("Expected plan, build, merge or record")
