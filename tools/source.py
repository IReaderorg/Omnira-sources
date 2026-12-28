#!/usr/bin/env python3
"""Select a local source and delegate to a digest-pinned NextReader CLI."""
from __future__ import annotations

import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import sysconfig
import tempfile
from pathlib import Path

try:
    import tomllib
except ImportError:
    raise SystemExit("Use Python 3.11 or newer for tools/source.py.") from None

from build_repo import (
    MAX_WASM_BYTES, ROOT, bounded_file, cargo_package_name, compile_source, compiler_environment,
    author_packages, packaged_wasm, redirected, source_manifests, source_stage, standalone_draft, target_directory,
)

TOOLS = ROOT / "tools"
PINS = tomllib.loads((TOOLS / "cli.toml").read_text(encoding="utf-8"))
BIN = "nextreader-source" + (".exe" if os.name == "nt" else "")
USAGE = """Run from the nextreader-sources root.
  python tools/source.py list
  python tools/source.py version
  python tools/source.py new LANG SLUG NAME ORIGIN [--template direct|simple_html] [--nsfw]
                             [--category FOLDER] [--supported-types TYPE,TYPE]
  python tools/source.py build SOURCE [--wasm-only | --watch]
  python tools/source.py watch SOURCE [--case NAME] [--trace]
  python tools/source.py test SOURCE [--cases FILE] [--case NAME] [--trace]
  python tools/source.py run SOURCE [--cases FILE] [--case NAME] [--trace]
  python tools/source.py inspect SOURCE [--target-host legacy|FILE]
  python tools/source.py docs SOURCE
  python tools/source.py compare SOURCE PREVIOUS.wasm [--previous-source OLD_ID] [--cases FILE [--case NAME]]
  python tools/source.py package SOURCE --out FILE [--index FILE --repo-url HTTPS_URL]
  python tools/source.py validate SOURCE [--index FILE --repo-url HTTPS_URL] [--target-host legacy|FILE]
  python tools/source.py selector PAGE.html [CSS] [--attr NAME]
SOURCE accepts an exact source ID, Cargo package, category/language/slug,
language/slug or unique slug. A source path can include the sources/ prefix.
New sources default to the novels category.
build SOURCE --wasm-only uses locked offline Cargo without a native CLI.
Add --artifact FILE to test, run, docs, inspect, compare, package or validate to
skip rebuilding. Package takes untagged input and embeds the selected crate's
declared types in the output. Runtime operations need the pinned CLI.
"""


def target() -> str:
    architecture = platform.machine().lower()
    architecture = {"amd64": "x86_64", "arm64": "aarch64"}.get(architecture, architecture)
    system = {"Darwin": "macos", "Windows": "windows", "Linux": "linux"}.get(platform.system())
    if system == "windows" and not architecture:
        # WMI can time out in restricted sessions without PROCESSOR_* variables.
        # Use the interpreter build only when Windows supplied no machine type.
        architecture = {"win-amd64": "x86_64", "win-arm64": "aarch64"}.get(sysconfig.get_platform())
    if not system or architecture not in ("x86_64", "aarch64"):
        raise ValueError("No compatible CLI platform. See AUTHORING.md.")
    return f"{system}-{architecture}"


def require_binary(path: Path, expected: str) -> None:
    if (path.name.lower() != BIN or not path.is_file() or redirected(path)
            or not os.access(path, os.X_OK) or path.stat().st_size > 256 * 1024 * 1024):
        raise ValueError(f"Expected an executable named {BIN} for {target()}.")
    with path.open("rb") as binary:
        digest = hashlib.file_digest(binary, "sha256").hexdigest()
    if digest != expected:
        raise ValueError(f"CLI digest mismatch. Obtain the approved {PINS['version']} binary for {target()}.")


def resolve_cli() -> tuple[Path, dict, str]:
    """Never download a CLI, run an unpinned file or fall back to a sibling host."""
    system = target()
    version = PINS["version"]
    expected = PINS["sha256"].get(system)
    if not expected and not os.getenv("CI"):
        expected = os.getenv("NEXTREADER_SOURCE_CLI_SHA256")
    if not isinstance(expected, str) or not re.fullmatch(r"[a-f0-9]{64}", expected):
        raise ValueError(
            f"No approved SHA-256 for nextreader-source {version} on {system}. "
            "See AUTHORING.md for the trusted prebuilt CLI prerequisites. No file was run."
        )
    explicit = os.getenv("NEXTREADER_SOURCE_CLI")
    if explicit and not Path(explicit).is_absolute():
        raise ValueError("NEXTREADER_SOURCE_CLI must point to an absolute executable path.")
    local = TOOLS / "bin" / system / BIN
    candidate = explicit or (local if local.is_file() else shutil.which(BIN))
    if not candidate:
        raise ValueError(
            f"Place the trusted {version} tool at tools/bin/{system}/{BIN}, "
            "put it on PATH or set NEXTREADER_SOURCE_CLI."
        )
    path = Path(candidate).resolve(strict=True)
    require_binary(path, expected)
    try:
        info = subprocess.run(
            [str(path), "--version", "--json"], cwd=ROOT, stdin=subprocess.DEVNULL,
            capture_output=True, timeout=10, check=True,
        )
        report = json.loads(info.stdout)
    except (subprocess.SubprocessError, ValueError, UnicodeError) as error:
        raise ValueError("CLI did not report its version. Install the compatible prebuilt CLI.") from error
    # JSON true and 1.0 compare equal to 1 in Python. Neither is a version.
    if (not isinstance(report, dict) or report.get("name") != "nextreader-source"
            or report.get("version") != version
            or any(type(report.get(key)) is not int or report[key] != PINS[key]
                   for key in ("protocol", "abi"))
            or not isinstance(report.get("commands"), list)
            or any(not isinstance(name, str) or not name.strip() for name in report["commands"])):
        raise ValueError(
            f"Incompatible CLI. Use nextreader-source {version}, protocol {PINS['protocol']}, "
            f"ABI {PINS['abi']} for {system}."
        )
    return path, report, expected


def packages():
    for folder in author_packages():
        entry = tomllib.loads(bounded_file(folder / "source.toml", 128 * 1024).decode("utf-8"))
        package = cargo_package_name(folder)
        if not re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_-]*", package):
            raise ValueError("Use a named Cargo source package.")
        label = folder.relative_to(ROOT).as_posix().removeprefix("sources/")
        for row in [entry, *entry.get("variants", [])]:
            yield label, package, row["id"], folder


def select(name: str):
    rows = list(packages())
    by_id = [row for row in rows if name == row[2]]
    path = name.removeprefix("sources/")
    matches = by_id or [
        row for row in rows
        if name in (row[1], row[3].name) or path in (row[0], "/".join(row[3].parts[-2:]))
    ]
    if len(matches) != 1:
        raise ValueError("Choose one exact ID from 'python tools/source.py list'.")
    return matches[0]


def run(args: list[str]) -> int:
    if not args or args[0] in ("help", "--help", "-h"):
        print(USAGE)
        return 0
    operation, *args = args
    if operation == "list":
        for label, package, source, _ in packages():
            print(f"{label}\t{package}\t{source}")
        return 0
    if operation not in {"version", "new", "selector", "build", "watch", "inspect",
                         "test", "run", "package", "validate", "docs", "compare"}:
        raise ValueError(USAGE)
    if operation == "build" and "--wasm-only" in args:
        if len(args) != 2 or args[1] != "--wasm-only" or args[0].startswith("--"):
            raise ValueError(USAGE)
        _, _, source, folder = select(args[0])
        if not shutil.which("cargo"):
            raise ValueError("Install the Rust toolchain and wasm32-unknown-unknown target from AUTHORING.md.")
        try:
            built = compile_source(folder, offline=True)
        except subprocess.CalledProcessError:
            print("Cargo failed. See AUTHORING.md for the pinned target and locked dependency setup.",
                  file=sys.stderr)
            return 1
        if redirected(built) or not built.is_file():
            raise ValueError("Cargo did not produce the expected regular WASM file.")
        print(f"{source}: {built.name} ({built.stat().st_size} bytes). Guest build only. No runtime validation.")
        return 0
    cli, info, expected = resolve_cli()
    if operation == "version":
        print(json.dumps(info, ensure_ascii=False))
        return 0
    env = compiler_environment()
    output = target_directory().resolve()
    env["CARGO_TARGET_DIR"] = str(output)
    env["CARGO_NET_OFFLINE"] = "true"

    def invoke(command: str, *argv: str) -> int:
        if command not in info["commands"]:
            raise ValueError(f"This CLI lacks {command}. Install the compatible version in tools/cli.toml.")
        # A previous invocation may have run a Cargo build script. Authenticate
        # the executable again immediately before every new process.
        require_binary(cli, expected)
        return subprocess.run([str(cli), command, *argv], cwd=ROOT, env=env).returncode

    if operation == "new" and not any(
            arg == "--category" or arg.startswith("--category=") for arg in args):
        args.extend(("--category", "novels"))
    if operation in ("new", "selector"):
        return invoke(operation, *args)
    if not args or "--source" in args or "--live" in args:
        raise ValueError(USAGE)
    _, package, source, folder = select(args.pop(0))
    isolated = standalone_draft(folder)
    if isolated and (operation == "watch" or "--watch" in args):
        raise ValueError("Watch requires a root workspace guest. Use a one-shot build for this draft.")
    artifact = None
    if "--artifact" in args:
        if operation in ("build", "watch") or args.count("--artifact") != 1:
            raise ValueError(USAGE)
        index = args.index("--artifact")
        if index + 1 >= len(args) or args[index + 1].startswith("--"):
            raise ValueError("Pass --artifact followed by a local compiled .wasm file.")
        candidate = ROOT / args[index + 1]
        del args[index:index + 2]
        if redirected(candidate) or not candidate.is_file() or candidate.suffix.lower() != ".wasm":
            raise ValueError("Use a regular .wasm file. Decompress transport archives before use.")
        artifact = candidate.resolve(strict=True)
    if operation == "build":
        if not isolated:
            return invoke("build", package, *args)
        if args:
            raise ValueError(USAGE)
        built = compile_source(folder, offline=True)
        return invoke("inspect", str(built), "--source", source)
    if operation in ("watch", "run", "test") and "--cases" not in args:
        cases = folder / "cases.json"
        if not cases.is_file():
            cases = TOOLS / "cases" / f"{folder.name}.json"
        if cases.is_file():
            args += ["--cases", str(cases)]
    if operation == "watch":
        if "--cases" not in args:
            raise ValueError("Provide --cases FILE for watch or use build SOURCE --watch.")
        return invoke("build", package, "--watch", *args, "--source", source)
    previous = None
    if operation == "compare":
        if "compare" not in info["commands"]:
            raise ValueError("Install a pinned CLI that supports offline comparison.")
        if not args or args[0].startswith("--") or len(args) % 2 == 0:
            raise ValueError(USAGE)
        baseline = ROOT / args.pop(0)
        flags = args[::2]
        if (len(flags) != len(set(flags)) or
                set(flags) - {"--previous-source", "--cases", "--case"} or
                any(not value or value.startswith("--") for value in args[1::2]) or
                ("--case" in flags and "--cases" not in flags)):
            raise ValueError(USAGE)
        if redirected(baseline) or not baseline.is_file():
            raise ValueError("Provide a regular, archived previous WASM module.")
        previous = baseline.resolve(strict=True)
    if operation == "package":
        metadata = tomllib.loads(bounded_file(folder / "source.toml", 128 * 1024).decode("utf-8"))
        release_options = {"--index", "--repo-url"}
        stage = source_stage(metadata)
        if isolated and stage not in ("candidate", "preview"):
            raise ValueError("Independent drafts cannot be packaged. Use inspect, test or validate.")
        if stage == "candidate" and any(arg.partition("=")[0] in release_options for arg in args):
            raise ValueError("Release candidates support local package output only.")
        if stage == "draft" and any(
                arg.partition("=")[0] in release_options for arg in args):
            raise ValueError("Draft sources cannot appear in release indexes.")
        manifests = source_manifests(metadata)
        if not any(row["id"] == source for row in manifests):
            raise ValueError("Source selection changed. Select the package again.")
    filename = package.replace("-", "_") + ".wasm"
    module = artifact or output / "wasm32-unknown-unknown" / "release" / filename
    if previous is not None and (previous == module.resolve() or
                                 (module.exists() and previous.samefile(module))):
        raise ValueError("Save distinct previous and proposed modules before comparing.")
    if artifact is None and isolated:
        module = compile_source(folder, offline=True)
    elif artifact is None:
        code = invoke("build", package)
        if code:
            return code
    if redirected(module) or not module.is_file():
        raise ValueError("Cargo did not produce the expected cdylib WASM artifact.")
    if previous is not None:
        return invoke("compare", str(previous), str(module), "--source", source, *args)
    if operation == "package":
        # The native CLI validates, hashes and exclusively creates --out from
        # these exact bytes. Never append metadata to its output afterwards.
        data = packaged_wasm(bounded_file(module, MAX_WASM_BYTES), manifests)
        with tempfile.TemporaryDirectory(prefix="source-package-") as temp:
            final = Path(temp) / "package.wasm"
            final.write_bytes(data)
            return invoke("package", str(final), *args, "--source", source)
    return invoke(operation, str(module), *args, "--source", source)


def main(args: list[str]) -> int:
    try:
        return run(args)
    except KeyboardInterrupt:
        return 130
    except subprocess.CalledProcessError:
        print("Cargo failed. Check the draft entry point, local lock and offline SDK cache.", file=sys.stderr)
        return 1
    except (OSError, KeyError, TypeError, ValueError) as error:
        message = str(error) if type(error) is ValueError else "Check local package metadata and tool paths."
        print(f"source: {message}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
