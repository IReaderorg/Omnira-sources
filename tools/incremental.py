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
        result = impact.plan(impact.Project(root), impact.Project(repo.ROOT), paths,
                             revisions=(base, head))
    return None if result["full"] else set(result["ids"])


def previous_inputs(head):
    if os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch":
        return None, {}
    try:
        meta = json.loads(repo.bounded_file(PREVIOUS / MANIFEST, 8 * 1024 * 1024))
        if isinstance(meta, dict) and meta.get("format") == 1 and isinstance(meta.get("packages"), dict):
            return affected(meta.get("revision"), head), meta["packages"]
    except (ValueError, OSError, subprocess.CalledProcessError, KeyError, TypeError):
        print("Previous build inputs unavailable. Rebuilding all packages.")
    return None, {}


def plan():
    changed, entries = previous_inputs(os.environ["GITHUB_SHA"])
    (PLAN / "reuse").mkdir(parents=True)
    digests = {}
    if PREVIOUS.exists():
        previous = catalog(PREVIOUS)
        (PLAN / "previous.json").write_text(json.dumps(previous))
        digests = {row["id"]: row["sha256"] for row in previous["sources"]}
    selected = []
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
            selected.append(sid)
        else:
            (PLAN / "reuse" / (sid + ".wasm")).write_bytes(raw)
            reused += 1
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
