"""Recover raw WASM from completed batches of an earlier main-branch push."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

import build_repo as repo

WORKFLOW = ".github/workflows/build-and-publish.yml"
MAX_ARCHIVE = 768 * 1024 * 1024
MAX_TRANSFER = 2 * MAX_ARCHIVE
MAX_RUNS = 3
CACHE_ERRORS = (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError,
                zipfile.BadZipFile, NotImplementedError, EOFError)


def metadata(path):
    data = subprocess.check_output(["gh", "api", path], timeout=20, stderr=subprocess.DEVNULL)
    return json.loads(data)


def download(path, output):
    subprocess.run(["gh", "api", path], stdout=output, stderr=subprocess.DEVNULL,
                   timeout=90, check=True)


def trusted(run, repository, current):
    return (isinstance(run, dict) and type(run.get("id")) is int and 0 < run["id"] < current
            and run.get("path") == WORKFLOW and run.get("event") == "push"
            and run.get("head_branch") == "main" and run.get("status") == "completed"
            and run.get("conclusion") == "failure"
            and (run.get("head_repository") or {}).get("full_name") == repository
            and re.fullmatch("[0-9a-f]{40}", run.get("head_sha") or ""))


def usable(item, run):
    origin = item.get("workflow_run") or {}
    return (item.get("expired") is False and type(item.get("id")) is int
            and type(item.get("size_in_bytes")) is int and 0 < item["size_in_bytes"] <= MAX_ARCHIVE
            and re.fullmatch(r"guest-[0-7]|planned", item.get("name") or "")
            and re.fullmatch(r"sha256:[0-9a-f]{64}", item.get("digest") or "")
            and origin.get("id") == run["id"] and origin.get("head_sha") == run["head_sha"]
            and origin.get("head_branch") == "main" and origin.get("repository_id")
            and origin["repository_id"] == origin.get("head_repository_id"))


def verified_archive(api, item, path):
    with path.open("w+b") as file:
        download(f"{api}/artifacts/{item['id']}/zip", file)
        if file.tell() != item["size_in_bytes"]:
            raise ValueError("Incorrect artifact size")
        file.seek(0)
        if "sha256:" + hashlib.file_digest(file, "sha256").hexdigest() != item["digest"]:
            raise ValueError("Incorrect artifact digest")
    return path


def recover_archive(path, item, wanted, destination):
    # Match exact expected names. Never extract a path or load planning metadata.
    prefix = "reuse/" if item["name"] == "planned" else ""
    with zipfile.ZipFile(path) as archive:
        names = set(archive.namelist())
        if len(names) != len(archive.infolist()):
            return
        for sid in sorted(wanted):
            name = prefix + sid + ".wasm"
            if name not in names:
                continue
            info = archive.getinfo(name)
            if info.flag_bits & 1 or not 8 <= info.file_size <= repo.MAX_WASM_BYTES:
                continue
            try:
                data = archive.read(info)
                repo.require_untyped_wasm(data)
            except (ValueError, zipfile.BadZipFile):
                continue
            partial = destination / (sid + ".partial")
            partial.write_bytes(data)
            partial.replace(destination / (sid + ".wasm"))
            wanted.remove(sid)


def recover_batches(api, items, wanted, destination, budget):
    # Overlap network transfers. Only this thread chooses and writes guest files.
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=3) as pool:
        pending = []
        for i, item in enumerate(items):
            if budget < item["size_in_bytes"]:
                continue
            budget -= item["size_in_bytes"]
            task = pool.submit(verified_archive, api, item, Path(tmp) / f"{i}.zip")
            pending.append((task, item))
        for task, item in pending:
            try:
                recover_archive(task.result(), item, wanted, destination)
            except CACHE_ERRORS:
                print(f"Could not restore artifact {item['id']}. Skipping this batch.")
    return budget


def recover(head, packages, destination, affected, published):
    """Return IDs served by verified archives. All misses stay in the build."""
    repository = os.getenv("GITHUB_REPOSITORY")
    if (not packages or not repository or not os.getenv("GH_TOKEN")
            or os.getenv("GITHUB_EVENT_NAME") != "push"
            or os.getenv("GITHUB_REF") != "refs/heads/main"):
        return set()
    api = f"repos/{repository}/actions"
    restored = set()
    budget = MAX_TRANSFER
    try:
        runs = metadata(f"{api}/workflows/{Path(WORKFLOW).name}/runs"
                        f"?branch=main&event=push&status=failure&per_page={MAX_RUNS}")
        for run in runs["workflow_runs"][:MAX_RUNS]:
            if restored == packages.keys():
                break
            if not trusted(run, repository, int(os.environ["GITHUB_RUN_ID"])):
                continue
            # Do not spend time fetching failures superseded by a publication.
            if isinstance(published, str) and re.fullmatch("[0-9a-f]{40}", published) and (
                    published == run["head_sha"] or subprocess.run(
                        ["git", "merge-base", "--is-ancestor", published, run["head_sha"]],
                        cwd=repo.ROOT, stderr=subprocess.DEVNULL).returncode):
                continue
            listing = metadata(f"{api}/runs/{run['id']}/artifacts?per_page=100")
            items = [a for a in listing["artifacts"] if usable(a, run)]
            if not items:
                continue
            changed = affected(run["head_sha"], head)
            if changed is None:
                continue
            wanted = {sid for sid, ids in packages.items()
                      if sid not in restored and changed.isdisjoint(ids)}
            if not wanted:
                continue
            before = wanted.copy()
            # Try newly built shards first. A previous plan may contain a large
            # copy of the published baseline already available in this checkout.
            for planned in (False, True):
                batches = [item for item in items if (item["name"] == "planned") == planned]
                if wanted and batches:
                    budget = recover_batches(api, batches, wanted, destination, budget)
            restored.update(before - wanted)
            print(f"Checked failed run {run['id']}, {len(restored)} total packages recovered")
            if not wanted:
                break
    except CACHE_ERRORS:
        print("Failed-run cache unavailable. Building remaining packages.")
    return restored
