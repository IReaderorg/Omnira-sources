#!/usr/bin/env python3
"""Build released Rust WASM sources under sources/ into a Omnira repository.

Produces:
  <out-dir>/wasm/<source-id>.wasm
  <out-dir>/wasm/<source-id>.wasm.gz (opt in with --gzip, only when smaller)
  <out-dir>/icons/<source-id>.png   (when icon.png is present)
  <out-dir>/plugins/<plugin-id>.json (when optional plugin data is present)
  <out-dir>/index.json
  <out-dir>/index.min.json

For static servers supporting precompressed assets, serve the .gz sibling
only for clients accepting gzip, on the same .wasm URL with Content-Encoding:
gzip and Vary: Accept-Encoding. Keep the uncompressed fallback and verify the
decoded .wasm bytes against the original index digest.
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import ipaddress
import json
import os
import re
import shutil
import stat
import struct
import subprocess
import sys
import tempfile
import time
import tomllib
import zlib
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parent.parent
SUPPORTED_ABI = 1
DEFAULT_BASE_URL = "https://raw.githubusercontent.com/IReaderorg/Omnira-sources/repo"
DEFAULT_REPO_NAME = "Omnira Official Sources"
SOURCE_ID_RE = re.compile(r"^[A-Za-z0-9._-]{1,120}$")
SOURCE_CATEGORIES = (
    "novels", "manga", "video/movies", "video/series", "video/anime", "video/multi",
    "audio", "universal",
)
SUPPORTED_TYPES = frozenset(("novel", "manga", "manhwa", "manhua", "movie", "series", "anime", "audio"))
MAX_INDEX_BYTES = 2 * 1024 * 1024
MAX_RELEASES = 500  # v1 host limit across current identities and archived versions
MAX_WASM_BYTES = 8 * 1024 * 1024
TYPES_SECTION = b"omnira.types.v1"
MAX_TYPES_BYTES = 32 * 1024
MAX_ICON_BYTES = 128 * 1024
MAX_ICON_SIDE = 256
MAX_PLUGIN_BYTES = 32 * 1024
MAX_PLUGINS = 128
PLUGIN_ID_RE = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9._-]{0,119}")
PLUGIN_FIELDS = {"id", "name", "version", "abi", "kind", "author", "description", "config"}
THEME_FIELDS = {
    "primary", "onPrimary", "primaryContainer", "onPrimaryContainer",
    "secondary", "onSecondary", "secondaryContainer", "onSecondaryContainer",
    "tertiary", "onTertiary", "tertiaryContainer", "onTertiaryContainer",
    "error", "onError", "errorContainer", "onErrorContainer",
    "background", "onBackground", "surface", "onSurface", "surfaceVariant", "onSurfaceVariant",
    "outline", "outlineVariant", "scrim", "inverseSurface", "inverseOnSurface", "inversePrimary",
}


def source_base(category: str) -> Path:
    """Only use known category directories inside this checkout."""
    if category and category not in SOURCE_CATEGORIES:
        raise ValueError("Unknown source category")
    base = ROOT
    for part in ("sources", *Path(category).parts):
        base = base / part
        if redirected(base):
            raise ValueError("Use source directories inside this checkout.")
    return base


def discover_sources() -> list[Path]:
    """Visit the legacy language roots and the named categories, never trial trees."""
    found = []
    for category in ("", *SOURCE_CATEGORIES):
        base = source_base(category)
        if not base.is_dir():
            continue
        for language in base.iterdir():
            if not re.fullmatch(r"[a-z]{2,3}|multi", language.name):
                continue
            if redirected(language):
                raise ValueError("Use source directories inside this checkout.")
            if not language.is_dir():
                continue
            for folder in language.iterdir():
                if redirected(folder):
                    raise ValueError("Use source directories inside this checkout.")
                if folder.is_dir() and (folder / "source.toml").is_file():
                    found.append(folder)
    return sorted(found)


def author_packages() -> list[Path]:
    """Discover independent extractors as well as source packages."""
    found = discover_sources()
    root = ROOT / "extractors"
    if redirected(root):
        raise ValueError("Use extractor directories inside this checkout.")
    if root.is_dir():
        for folder in sorted(root.iterdir()):
            if redirected(folder):
                raise ValueError("Use extractor directories inside this checkout.")
            if folder.is_dir() and (folder / "source.toml").is_file():
                found.append(folder)
    return found


def source_stage(meta: dict) -> str:
    """Only explicit public previews may ship before stable acceptance."""
    draft = meta.get("draft", False)
    candidate = meta.get("release_candidate", False)
    if type(draft) is not bool:
        raise ValueError("Source draft must be a boolean")
    preview = meta.get("public_preview", False)
    if type(candidate) is not bool or type(preview) is not bool or sum((draft, candidate, preview)) > 1:
        raise ValueError("Expected a single boolean source stage")
    if preview:
        return "preview"
    return "draft" if draft else "candidate" if candidate else "released"


def extractor_release(folder: Path, meta: dict, stage: str) -> str | None:
    """Only a reviewed, integrated extractor may enter the stable channel."""
    pin = meta.get("extractor_release_sha256")
    if pin is not None and (folder.parent != ROOT / "extractors" or stage != "released"
                            or not isinstance(pin, str) or not re.fullmatch(r"[0-9a-f]{64}", pin)):
        raise ValueError("Use a lowercase release SHA-256 on a stable extractor only")
    if pin is not None:
        manifest = tomllib.loads(bounded_file(folder / "Cargo.toml", 128 * 1024).decode())
        if "workspace" in manifest:
            raise ValueError("Move the extractor into the shared locked workspace before release")
    return pin


def standalone_draft(folder: Path) -> bool:
    """A nested workspace cannot become a release package by flipping a flag."""
    cargo = tomllib.loads(bounded_file(folder / "Cargo.toml", 128 * 1024).decode())
    if "workspace" not in cargo:
        return False
    meta = tomllib.loads(bounded_file(folder / "source.toml", 128 * 1024).decode())
    if source_stage(meta) == "released" or cargo["package"].get("publish") is not False:
        raise ValueError("An independent workspace must remain an unpublished draft or local release candidate.")
    return True


def validate_source_metadata(row: dict, types_key: str) -> None:
    version = row.get("version")
    if type(version) is not int or not 1 <= version <= 0xFFFFFFFF:
        raise ValueError("Use a positive integer source version within the ABI 1 range")
    if types_key not in row:
        return
    kinds = row[types_key]
    if (not isinstance(kinds, list) or not 1 <= len(kinds) <= len(SUPPORTED_TYPES)
            or any(not isinstance(kind, str) or kind not in SUPPORTED_TYPES for kind in kinds)
            or len(set(kinds)) != len(kinds)):
        raise ValueError(f"Use a nonempty list of distinct supported source types in {types_key}")


def source_manifests(meta: dict, seen_ids: set[str] | None = None) -> list[dict]:
    """An extra identity has its own metadata, never the primary row's defaults."""
    extra = meta.get("variants", [])
    if (not isinstance(extra, list) or len(extra) > 31
            or any(not isinstance(it, dict) or set(it) & {
                "draft", "release_candidate", "public_preview", "extractor_release_sha256"
            } for it in extra)):
        raise ValueError("Expected at most 31 additional variant tables")
    manifests = [meta, *extra]
    if seen_ids is None:
        seen_ids = set()
    for row in manifests:
        sid = row.get("id")
        if not isinstance(sid, str) or not SOURCE_ID_RE.fullmatch(sid):
            raise ValueError("Invalid source package id")
        if sid.lower() in seen_ids:
            raise ValueError(f"Duplicate source id {sid!r}")
        seen_ids.add(sid.lower())
        if "supportedTypes" in row:
            raise ValueError("Use supported_types in source.toml")
        validate_source_metadata(row, "supported_types")
        # Strings preserve large i64s in web tools. Two sites may share an ID.
        if "ireaderIds" in row:
            raise ValueError("Use ireader_ids in source.toml")
        if "ireader_ids" in row:
            ids = row["ireader_ids"]
            if (not isinstance(ids, list) or not 1 <= len(ids) <= 8
                    or any(not isinstance(item, str) or not re.fullmatch(r"[1-9][0-9]{0,18}", item)
                           or int(item) > 2**63 - 1 for item in ids)
                    or len(set(ids)) != len(ids)):
                raise ValueError("Expected distinct positive decimal strings in ireader_ids")
    return manifests


def validate_origin(origin: str) -> None:
    """Reject inconsistent declarations before compiling. DNS stays with the host."""
    invalid = "Expected a canonical public https://host[:port] origin"
    if not isinstance(origin, str) or not origin.isascii() or len(origin) > 267:
        raise ValueError(invalid)
    parsed = urlsplit(origin)
    host = parsed.hostname or ""
    port = parsed.port
    try:
        address = ipaddress.ip_address(host)
    except ValueError:
        if (len(host) > 253 or not host[-1:].isalpha()
                or any(not re.fullmatch(r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?", label)
                       for label in host.split("."))
                or host == "localhost" or host.endswith((".localhost", ".local", ".lan",
                                                         ".home", ".internal", ".home.arpa", ".onion"))):
            raise ValueError(invalid) from None
    else:
        if not address.is_global or address.is_multicast or "%" in host:
            raise ValueError(invalid)
        host = f"[{address}]" if address.version == 6 else str(address)
    suffix = f":{port}" if port is not None else ""
    if port in (0, 443) or origin != f"https://{host}{suffix}":
        raise ValueError(invalid)


def cargo_package_name(source_dir: Path) -> str:
    cargo_toml = source_dir / "Cargo.toml"
    data = tomllib.loads(bounded_file(cargo_toml, 128 * 1024).decode("utf-8"))
    return data["package"]["name"]


def target_directory() -> Path:
    return ROOT / (os.getenv("CARGO_TARGET_DIR") or "target")


def build_roots() -> list[tuple[Path, str]]:
    home = Path.home()
    cargo = ROOT / (os.getenv("CARGO_HOME") or home / ".cargo")
    roots = {}
    for path, label in (
        (home, "home"), (ROOT, "src"), (cargo, "cargo"), (target_directory(), "target"),
    ):
        for prefix in (path, path.resolve()):
            if prefix.parent != prefix:
                roots[prefix] = label
    # rustc applies the last matching prefix. Prefer the most specific one.
    return sorted(roots.items(), key=lambda item: len(str(item[0])))


def compiler_environment() -> dict[str, str]:
    env = os.environ.copy()
    existing = env.get("CARGO_ENCODED_RUSTFLAGS")
    if existing is None:
        # Preserve Cargo's environment precedence. Use encoded flags so a
        # workspace or dependency cache containing spaces stays one argument.
        keys = ("RUSTFLAGS", "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS")
        flags = next((env[key] for key in keys if key in env), "")
        existing = "\x1f".join(flags.split())
    flags = [existing] if existing else []
    flags.extend(f"--remap-path-prefix={path}={label}" for path, label in build_roots())
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    return env


def compile_source(source_dir: Path, release: bool = True, *, offline: bool = False) -> Path:
    pkg_name = cargo_package_name(source_dir)
    manifest = (source_dir / "Cargo.toml").resolve()
    cmd = [
        "cargo",
        "build",
        "--locked",
        "--message-format=json-render-diagnostics",
        "--target",
        "wasm32-unknown-unknown",
        "-p",
        pkg_name,
    ]
    if standalone_draft(source_dir):
        if not (source_dir / "src/lib.rs").is_file() or not (source_dir / "Cargo.lock").is_file():
            raise ValueError("Draft requires its guest entry point and an independently reviewed lock.")
        cmd.extend(("--manifest-path", str(manifest), "--target-dir", str(target_directory().resolve())))
    if offline:
        cmd.append("--offline")
    if release:
        cmd.append("--release")
    print(f"==> Compiling {pkg_name} ({' '.join(cmd)})")
    result = subprocess.run(cmd, cwd=ROOT, check=True, env=compiler_environment(),
                            stdout=subprocess.PIPE)
    profile = "release" if release else "debug"
    output = target_directory() / "wasm32-unknown-unknown" / profile
    # Cargo can rename a cdylib via [lib].name. Only use this build's
    # artifact for the selected manifest, never a leftover package filename.
    matches = []
    for line in result.stdout.splitlines():
        event = json.loads(line)
        if (event.get("reason") != "compiler-artifact"
                or "cdylib" not in event["target"]["crate_types"]
                or Path(event["manifest_path"]).resolve() != manifest):
            continue
        for filename in event["filenames"]:
            path = Path(filename)
            if path.suffix == ".wasm" and path.parent.resolve() == output.resolve():
                matches.append(path)
    if len(matches) != 1 or redirected(matches[0]) or not matches[0].is_file():
        raise ValueError("Expected one regular WASM cdylib from the selected Cargo manifest.")
    return matches[0]


WASM_OPT_FLAGS = [
    "-Oz",
    "--enable-bulk-memory",
    "--enable-nontrapping-float-to-int",
    "--enable-sign-ext",
    "--enable-multivalue",
    "--enable-mutable-globals",
    "--enable-reference-types",
]

# Fold common instruction sequences exposed by -Oz, simplify the result,
# then assign shorter indices to frequently called functions.
WASM_FINAL_PASSES = ["--code-folding", "--optimize-instructions", "--reorder-functions"]


def optimize_wasm(src: Path, dst: Path) -> None:
    wasm_opt = shutil.which("wasm-opt")
    if wasm_opt:
        print(f"    Optimizing with wasm-opt -Oz -> {dst.name}")
        subprocess.run(
            [wasm_opt, *WASM_OPT_FLAGS, *WASM_FINAL_PASSES, str(src), "-o", str(dst)],
            check=True,
        )
    else:
        shutil.copy2(src, dst)


def _wasm_size(value: int) -> bytes:
    encoded = bytearray()
    while value >= 128:
        encoded.append(128 | (value & 127))
        value >>= 7
    encoded.append(value)
    return bytes(encoded)


def _read_size(data: bytes, offset: int, end: int) -> tuple[int, int]:
    """Read one bounded WebAssembly varuint32, including legal padded encodings."""
    value = 0
    for shift in range(0, 35, 7):
        if offset >= end:
            break
        byte = data[offset]
        offset += 1
        if shift == 28 and byte > 15:
            break
        value |= (byte & 127) << shift
        if byte < 128:
            return value, offset
    raise ValueError("Invalid WASM section length")


def require_untyped_wasm(data: bytes) -> None:
    """Inspect section framing only. The native host owns guest validation."""
    if not data.startswith(b"\0asm\x01\0\0\0"):
        raise ValueError("Expected a WebAssembly v1 module")
    offset = 8
    while offset < len(data):
        kind = data[offset]
        length, start = _read_size(data, offset + 1, len(data))
        offset = start + length
        if offset > len(data):
            raise ValueError("Truncated WASM section")
        if kind == 0:
            size, name = _read_size(data, start, offset)
            if name + size > offset:
                raise ValueError("Truncated WASM custom section name")
            if size == len(TYPES_SECTION) and data.startswith(TYPES_SECTION, name):
                raise ValueError("Use untagged WASM input. omnira.types.v1 is reserved for packaging.")


def packaged_wasm(data: bytes, manifests: list[dict]) -> bytes:
    """Append a single author-derived section to the final copy before hashing."""
    require_untyped_wasm(data)
    types = {row["id"]: row["supported_types"] for row in manifests if "supported_types" in row}
    if all(kinds == ["novel"] for kinds in types.values()):
        return data
    payload = json.dumps(types, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")
    if len(payload) > MAX_TYPES_BYTES:
        raise ValueError("Source type metadata exceeds 32 KiB")
    body = _wasm_size(len(TYPES_SECTION)) + TYPES_SECTION + payload
    section = b"\0" + _wasm_size(len(body)) + body
    if len(data) + len(section) > MAX_WASM_BYTES:
        raise ValueError("Packaged WASM exceeds the module size limit")
    return data + section


def precompress(data: bytes) -> bytes:
    output = io.BytesIO()
    with gzip.GzipFile(fileobj=output, filename="", mode="wb", mtime=0, compresslevel=9) as stream:
        stream.write(data)
    return output.getvalue()


def inflate_exact(data: bytes | bytearray, expected: int, *, gzip_file: bool = False) -> bytes:
    decoder = zlib.decompressobj(zlib.MAX_WBITS + (16 if gzip_file else 0))
    try:
        decoded = decoder.decompress(data, expected + 1)
    except zlib.error as exc:
        raise ValueError("Invalid compressed data") from exc
    if len(decoded) != expected or not decoder.eof or decoder.unused_data:
        raise ValueError("Unexpected compressed payload length")
    return decoded


def redirected(path: Path) -> bool:
    try:
        info = path.lstat()
    except FileNotFoundError:
        return False
    return stat.S_ISLNK(info.st_mode) or bool(
        getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
    )


def bounded_file(path: Path, limit: int) -> bytes:
    if redirected(path) or not path.is_file():
        raise ValueError(f"Expected a regular file: {path.name}")
    with path.open("rb") as f:
        data = f.read(limit + 1)
    if not data or len(data) > limit:
        raise ValueError(f"Invalid file size: {path.name}")
    return data


def icon_bytes(path: Path) -> bytes:
    """Check one bounded static PNG without transcoding its packaged bytes."""
    data = bounded_file(path, MAX_ICON_BYTES)
    invalid = "Expected a static PNG up to 256 pixels per side"
    if not data.startswith(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR") or len(data) < 33:
        raise ValueError(invalid)
    w, h, depth, color, compression, filtering, interlace = struct.unpack_from(">IIBBBBB", data, 16)
    depths = {0: (1, 2, 4, 8, 16), 2: (8, 16), 3: (1, 2, 4, 8), 4: (8, 16), 6: (8, 16)}
    if (not 0 < w <= MAX_ICON_SIDE or not 0 < h <= MAX_ICON_SIDE
            or depth not in depths.get(color, ()) or compression or filtering or interlace > 1):
        raise ValueError(invalid)

    encoded = bytearray()
    palette = seen_data = closed = False
    offset = 8
    while offset + 12 <= len(data):
        size, tag = struct.unpack_from(">I4s", data, offset)
        end = offset + 8 + size
        if end + 4 > len(data) or not tag.isalpha():
            raise ValueError(invalid)
        if zlib.crc32(data[offset + 4:end]) != struct.unpack_from(">I", data, end)[0]:
            raise ValueError(invalid)
        if tag == b"IEND":
            if size or end + 4 != len(data) or not encoded:
                raise ValueError(invalid)
            break
        if tag == b"PLTE":
            if (palette or seen_data or color in (0, 4) or size % 3 or not 0 < size <= 768
                    or (color == 3 and size // 3 > 1 << depth)):
                raise ValueError(invalid)
            palette = True
        elif tag == b"IDAT":
            if closed or (color == 3 and not palette):
                raise ValueError(invalid)
            seen_data = True
            encoded.extend(data[offset + 8:end])
        elif offset != 8:
            if tag[0:1].isupper() or tag in (b"acTL", b"fcTL", b"fdAT"):
                raise ValueError(invalid)
            closed = seen_data
        offset = end + 4
    else:
        raise ValueError(invalid)

    # One filter byte per scanline, including each nonempty Adam7 pass.
    passes = ((0, 0, 1, 1),) if not interlace else (
        (0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4),
        (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2),
    )
    bits = depth * {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color]
    rows = []
    for x, y, dx, dy in passes:
        columns = len(range(x, w, dx))
        if columns:
            rows.extend([1 + (columns * bits + 7) // 8] * len(range(y, h, dy)))
    pixels = inflate_exact(encoded, sum(rows))
    cursor = 0
    for length in rows:
        if pixels[cursor] > 4:
            raise ValueError(invalid)
        cursor += length
    return data


def plugin_fields(pairs):
    item = dict(pairs)
    if len(item) != len(pairs):
        raise ValueError("Duplicate plugin field")
    return item


def plugin_config(kind: str, config: dict) -> None:
    """Check packaging shape. Runtime validation and permission decisions stay in the app."""
    invalid = "Invalid plugin configuration"
    if not isinstance(config, dict):
        raise ValueError(invalid)
    if kind == "theme":
        if set(config) != {"light", "dark"}:
            raise ValueError(invalid)
        for scheme in config.values():
            if (not isinstance(scheme, dict) or set(scheme) != THEME_FIELDS
                    or any(not isinstance(value, str) or not re.fullmatch(r"#[a-fA-F0-9]{6}", value)
                           for value in scheme.values())):
                raise ValueError(invalid)
    elif kind == "timer":
        limits = {
            "focusMinutes": (5, 60), "shortBreakMinutes": (1, 15),
            "longBreakMinutes": (5, 30), "rounds": (1, 12),
        }
        if config.keys() != limits.keys() or any(
            type(config[key]) is not int or not low <= config[key] <= high
            for key, (low, high) in limits.items()
        ) or config["longBreakMinutes"] < config["shortBreakMinutes"]:
            raise ValueError(invalid)
    elif kind == "tts":
        if set(config) != {"address", "apiName", "parameters", "speaker", "language", "outputIndex"}:
            raise ValueError(invalid)
        validate_origin(config["address"])
        params = config["parameters"]
        if (not all(isinstance(config[k], str) for k in ("apiName", "speaker", "language"))
                or not re.fullmatch(r"[a-zA-Z0-9_-]{1,128}", config["apiName"])
                or type(config["outputIndex"]) is not int or not 0 <= config["outputIndex"] < 32
                or not isinstance(params, list) or len(params) > 32 or params.count("{text}") != 1
                or any(isinstance(v, (list, dict)) for v in params)):
            raise ValueError(invalid)
    elif kind == "translation":
        if (set(config) != {"provider", "endpoint", "model"}
                or not all(isinstance(v, str) for v in config.values())
                or config["provider"] not in {"openAi", "deepSeek", "libreTranslate", "huggingFace", "ollama"}):
            raise ValueError(invalid)
        if config["provider"] != "ollama" or config["endpoint"] != "http://127.0.0.1:11434":
            validate_origin(config["endpoint"])
    elif kind == "source":
        if (set(config) != {"sourceId"} or not isinstance(config["sourceId"], str)
                or not PLUGIN_ID_RE.fullmatch(config["sourceId"])):
            raise ValueError(invalid)
    elif kind in ("dictionary", "textProcessing"):
        key, fields = (("entries", {"term", "definition"}) if kind == "dictionary"
                       else ("replacements", {"from", "to"}))
        if (set(config) != {key} or not isinstance(config[key], list)
                or not config[key] or any(
                    not isinstance(row, dict) or set(row) != fields
                    or any(not isinstance(value, str) for value in row.values())
                    for row in config[key])):
            raise ValueError(invalid)
    elif kind in ("imports", "exports", "subtitles"):
        formats = ("vtt", "srt", "txt") if kind == "subtitles" else ("txt", "md", "json")
        if set(config) != {"format"} or config["format"] not in formats:
            raise ValueError(invalid)
    elif kind in ("tracking", "metadata", "cloud", "recommendations", "ocr", "imageTranslation", "ai"):
        if set(config) != {"endpoint"} or not isinstance(config["endpoint"], str):
            raise ValueError(invalid)
        url = urlsplit(config["endpoint"])
        validate_origin(f"{url.scheme}://{url.netloc}")
        if (url.query or url.fragment or not url.path.startswith("/")
                or "%" in url.path or len(config["endpoint"].encode()) > 512):
            raise ValueError(invalid)
    else:
        raise ValueError("Unsupported plugin kind")


def package_plugins(folder: Path, base_url: str, *, destination: Path | None = None) -> list[dict]:
    """Build compact data packages, or reconstruct the index for a previous output."""
    if redirected(folder) or not folder.is_dir():
        raise ValueError("Expected a plugin directory")
    entries, seen = [], set()
    for path in sorted(folder.iterdir(), key=lambda p: p.name):
        if destination is not None and path.name == "NOTICE.md":
            continue
        if (len(entries) == MAX_PLUGINS or not PLUGIN_ID_RE.fullmatch(path.stem)
                or path.suffix != ".json" or path.stem.lower() in seen):
            raise ValueError("Invalid or duplicate plugin filename, or too many plugins")
        seen.add(path.stem.lower())
        raw = bounded_file(path, MAX_PLUGIN_BYTES)
        item = json.loads(raw.decode("utf-8"), object_pairs_hook=plugin_fields)
        if (not isinstance(item, dict) or set(item) - {"dependencies"} != PLUGIN_FIELDS or item["id"] != path.stem
                or type(item["abi"]) is not int or item["abi"] != 1
                or type(item["version"]) is not int or not 1 <= item["version"] <= 0x7FFFFFFF):
            raise ValueError(f"Invalid plugin metadata in {path.name}")
        for key, limit in (("name", 96), ("author", 96), ("description", 512)):
            value = item[key]
            if (not isinstance(value, str) or not value.strip() or value != value.strip()
                    or not value.isprintable() or len(value.encode()) > limit):
                raise ValueError(f"Invalid plugin {key} in {path.name}")
        # Only the reviewed package carries its optional dependency declaration.
        # Keep the repository's ABI 1 offer shape readable by earlier clients.
        dependencies = item.get("dependencies", [])
        if not isinstance(dependencies, list):
            raise ValueError("Invalid plugin dependencies")
        for dep in dependencies:
            if (not isinstance(dep, dict) or not {"id", "minVersion"} <= dep.keys()
                    or dep.keys() - {"id", "minVersion", "maxVersion", "sha256"}
                    or not isinstance(dep["id"], str) or not PLUGIN_ID_RE.fullmatch(dep["id"])
                    or type(dep["minVersion"]) is not int
                    or ("maxVersion" in dep and type(dep["maxVersion"]) is not int)
                    or ("sha256" in dep and (not isinstance(dep["sha256"], str)
                        or not re.fullmatch(r"[a-f0-9]{64}", dep["sha256"])))):
                raise ValueError("Invalid plugin dependency fields")
        plugin_config(item["kind"], item["config"])
        body = json.dumps(item, ensure_ascii=False, allow_nan=False, separators=(",", ":")).encode()
        if len(body) > MAX_PLUGIN_BYTES:
            raise ValueError("Plugin package too large")
        if destination is not None:
            destination.mkdir(exist_ok=True)
            (destination / path.name).write_bytes(body)
        elif body != raw:
            raise ValueError("Edited plugin output")
        del item["config"]
        item.pop("dependencies", None)
        entries.append({
            **item,
            "package_url": f"{base_url}/plugins/{path.name}",
            "sha256": hashlib.sha256(body).hexdigest(),
            "size": len(body),
        })
    return entries


def catalog_versions(index: dict) -> dict[tuple[str, str], dict[int, str]]:
    """Index immutable releases by source and channel, independent of their folder."""
    if (not isinstance(index, dict) or index.get("repo_version") != 1
            or not isinstance(index.get("sources"), list) or not index["sources"]
            or not isinstance(index.get("releases", []), list)):
        raise ValueError("Expected a v1 source index")
    versions = {}
    heads = {}
    for archived, rows in ((False, index["sources"]), (True, index.get("releases", []))):
        for row in rows:
            sid = row.get("id") if isinstance(row, dict) else None
            if not isinstance(sid, str) or not SOURCE_ID_RE.fullmatch(sid):
                raise ValueError("Invalid source package id")
            validate_source_metadata(row, "supportedTypes")
            channel = row.get("channel", "stable")
            digest = row.get("sha256")
            if not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest):
                raise ValueError("Invalid source digest")
            version = row["version"]
            if not archived:
                if sid.lower() in heads or channel != "stable":
                    raise ValueError(f"Duplicate or non-stable source head {sid!r}")
                heads[sid.lower()] = row
            elif (heads.get(sid.lower(), {}).get("id") != sid or channel not in ("stable", "beta", "development")
                    or (channel == "stable" and version >= heads[sid.lower()]["version"])):
                raise ValueError("Use a known source and an older version for stable rollback")
            releases = versions.setdefault((sid, channel), {})
            if version in releases:
                raise ValueError("Repeated source version on this channel")
            releases[version] = digest
    return versions


def validate_update(previous: dict, proposed: dict) -> None:
    """Permit metadata-only rebuilds and independent updates, keeping rollback bytes immutable."""
    before, after = catalog_versions(previous), catalog_versions(proposed)
    ids = {sid.lower(): sid for sid, _ in before}
    conflicts = []
    for (sid, channel), versions in after.items():
        if ids.get(sid.lower(), sid) != sid:
            raise ValueError(f"Keep the exact existing source id for {sid!r}")
        prior = before.get((sid, channel))
        if not prior:
            continue
        if max(versions) < max(prior):
            raise ValueError(f"{sid}: source version decreased on {channel}")
        for version in versions.keys() & prior.keys():
            if versions[version] != prior[version]:
                conflicts.append(f"{sid}: changed WASM requires a new version on {channel} (v{version})")
    if conflicts:
        raise ValueError("\n".join(sorted(conflicts)))


def check_output(path: Path) -> bool:
    """Only replace an empty directory or a complete, unedited package."""
    refused = "Choose a fresh output directory or an intact generated repository"
    if any(redirected(p) for p in (path, *path.parents)) or path.is_mount():
        raise ValueError(refused)
    if path == ROOT or path in ROOT.parents or Path.cwd().is_relative_to(path):
        raise ValueError(refused)
    if path.is_relative_to(ROOT) and path.relative_to(ROOT).parts[0] in {
        ".git", ".github", "sdk", "sources", "templates", "tools", "plugins", "local-trials", "extractors",
    }:
        raise ValueError(refused)
    if not path.exists():
        return False
    if not path.is_dir():
        raise ValueError(refused)
    names = {p.name for p in path.iterdir()}
    if not names:
        return True
    if names - {"plugins"} != {"index.json", "index.min.json", "wasm", "icons"}:
        raise ValueError(refused)
    if any(redirected(path / d) or not (path / d).is_dir() for d in ("wasm", "icons")):
        raise ValueError(refused)
    index = json.loads(bounded_file(path / "index.json", MAX_INDEX_BYTES))
    compact = json.loads(bounded_file(path / "index.min.json", MAX_INDEX_BYTES))
    if index != compact:
        raise ValueError(refused)
    catalog_versions(index)
    entries = index["sources"]
    modules, icons = set(), set()
    owners = {
        f"{it.get('id')}.wasm": (it.get("wasm_url"), it.get("sha256"))
        for it in entries if isinstance(it, dict)
    }
    for entry in entries:
        sid = entry["id"]
        address = entry.get("wasm_url")
        if not isinstance(address, str) or "/wasm/" not in address:
            raise ValueError(refused)
        name = address.rsplit("/wasm/", 1)[1]
        if (not name.endswith(".wasm") or not SOURCE_ID_RE.fullmatch(name[:-5])
                or owners.get(name) != (address, entry.get("sha256"))):
            raise ValueError(refused)
        data = bounded_file(path / "wasm" / name, MAX_WASM_BYTES)
        if hashlib.sha256(data).hexdigest() != entry.get("sha256"):
            raise ValueError(refused)
        modules.add(name)
        sidecar = path / "wasm" / f"{name}.gz"
        if os.path.lexists(sidecar):
            packed = bounded_file(sidecar, len(data) - 1)
            if inflate_exact(packed, len(data), gzip_file=True) != data:
                raise ValueError(refused)
            modules.add(sidecar.name)
        if entry.get("icon_url"):
            filename = f"{sid}.png"
            icon = icon_bytes(path / "icons" / filename)
            if "icon_size" in entry or "icon_sha256" in entry:
                if (entry.get("icon_size") != len(icon)
                        or entry.get("icon_sha256") != hashlib.sha256(icon).hexdigest()):
                    raise ValueError(refused)
            icons.add(filename)
        elif "icon_size" in entry or "icon_sha256" in entry:
            raise ValueError(refused)
    if "plugins" in index or "plugins" in names:
        url = entries[0].get("wasm_url")
        if not isinstance(url, str) or "/wasm/" not in url or not index.get("plugins"):
            raise ValueError(refused)
        if package_plugins(path / "plugins", url.rsplit("/wasm/", 1)[0]) != index["plugins"]:
            raise ValueError(refused)
    for folder, expected in (("wasm", modules), ("icons", icons)):
        if {p.name for p in (path / folder).iterdir()} != expected:
            raise ValueError(refused)
    return True


def rename_package(source: Path, destination: Path) -> None:
    # Windows readers can briefly hold a new directory open after validation.
    for attempt in range(4):
        if os.path.lexists(destination):
            raise FileExistsError("Output changed while packaging")
        try:
            source.rename(destination)
            return
        except PermissionError as exc:
            if attempt == 3 or getattr(exc, "winerror", None) not in (5, 32, 33):
                raise
            time.sleep(0.025 * (2**attempt))


def release_references(row: dict) -> None:
    """Render the portable ID list alongside ordered, host-checked requirements."""
    requirements = row.get("requirements", [])
    if not isinstance(requirements, list) or len(requirements) > 16:
        raise ValueError("Use up to 16 package requirements")
    if requirements:
        ids = []
        for item in requirements:
            if (not isinstance(item, dict) or not {"id", "min_version"} <= item.keys()
                    or item.keys() - {"id", "min_version", "max_version", "sha256"}):
                raise ValueError("Each requirement needs id and min_version with optional max_version and sha256")
            minimum, maximum = item["min_version"], item.get("max_version", 0xffffffff)
            if (type(minimum) is not int or type(maximum) is not int
                    or not 1 <= minimum <= maximum <= 0xffffffff):
                raise ValueError("Use a positive inclusive u32 version range for each requirement")
            if "sha256" in item and (not isinstance(item["sha256"], str)
                                     or not re.fullmatch(r"[a-f0-9]{64}", item["sha256"])):
                raise ValueError("Use a lowercase SHA-256 digest for each pinned requirement")
            ids.append(item["id"])
        if row.setdefault("dependencies", ids) != ids:
            raise ValueError("Dependency IDs must match requirements in the same order")
    for key in ("dependencies", "replacements"):
        ids = row.get(key, [])
        if (not isinstance(ids, list) or len(ids) > 16
                or any(not isinstance(i, str) or not SOURCE_ID_RE.fullmatch(i) for i in ids)
                or len({row["id"].lower(), *(i.lower() for i in ids)}) != len(ids) + 1):
            raise ValueError(f"Invalid {key}")


def read_release_plan(path: Path) -> dict:
    plan = tomllib.loads(bounded_file(path, MAX_INDEX_BYTES).decode("utf-8"))
    if set(plan) - {"sequence", "expires_at", "head", "archive", "packages"}:
        raise ValueError("Unexpected release plan property")
    return plan


def apply_release_plan(folder: Path, index: dict, base: str, plan_file: Path, plan: dict) -> None:
    """Prepare an optional v1 release index. No network, signing or publishing."""
    location = urlsplit(base)
    if (location.scheme != "https" or not location.hostname or location.username is not None
            or location.password is not None or location.query or location.fragment):
        raise ValueError("Use an HTTPS repository base without credentials, query or fragment")
    primary = f"{base}/index.json"

    def asset(url: str) -> None:
        if (not isinstance(url, str) or not url or len(url.encode()) > 2048
                or "\\" in url or any(c.isspace() or not c.isprintable() for c in url)):
            raise ValueError("Invalid release asset URL")
        parsed = urlsplit(url)
        if (parsed.scheme != "https" or parsed.netloc != location.netloc
                or parsed.query or parsed.fragment):
            raise ValueError("Use immutable same-origin release asset URLs")

    asset(primary)
    if "sequence" in plan or "expires_at" in plan:
        for key in ("sequence", "expires_at"):
            if type(plan.get(key)) is not int or not 1 <= plan[key] < 2**63:
                raise ValueError("Signing needs positive sequence and expires_at integers")
            index[key] = plan[key]
        if index["expires_at"] <= int(time.time()):
            raise ValueError("The chosen release expiry is in the past")
        index["repository_url"] = primary

    def annotate(row: dict, extra: dict, package: Path) -> None:
        supported = {"maintenance", "changelog", "dependencies", "requirements", "replacements", "screenshots"}
        if not isinstance(extra, dict) or set(extra) - supported:
            raise ValueError("Use only supported release metadata fields")
        # A release plan may add metadata but cannot silently change the
        # constraints already attached to this module or archived package.
        if row.get("requirements") and extra.get("requirements", row["requirements"]) != row["requirements"]:
            raise ValueError("Release requirements differ from the package")
        if ((row.get("requirements") or extra.get("requirements"))
                and "dependencies" in row and extra.get("dependencies", row["dependencies"]) != row["dependencies"]):
            raise ValueError("Release dependencies differ from the package")
        row.update(extra)
        release_references(row)
        asset(row["wasm_url"])
        if row.get("icon_url"):
            asset(row["icon_url"])
        name = row["wasm_url"].rsplit("/", 1)[-1]
        if not name.endswith(".wasm") or not SOURCE_ID_RE.fullmatch(name[:-5]):
            raise ValueError("Invalid archived WASM name")
        payload = bounded_file(package / "wasm" / name, MAX_WASM_BYTES)
        if hashlib.sha256(payload).hexdigest() != row["sha256"]:
            raise ValueError("WASM digest differs from its release index")
        row["size"] = len(payload)
        if row.get("maintenance", "unknown") not in (
                "active", "maintenance", "deprecated", "archived", "unknown"):
            raise ValueError("Invalid maintenance state")
        changes = row.get("changelog", "")
        if (not isinstance(changes, str) or len(changes.encode()) > 4096
                or any(not c.isprintable() and c not in "\r\n\t" for c in changes)):
            raise ValueError("Invalid release notes")
        pictures = row.get("screenshots", [])
        if not isinstance(pictures, list) or len(pictures) > 6:
            raise ValueError("Use up to six screenshots per release")
        for pic in pictures:
            if (not isinstance(pic, dict) or set(pic) != {"url", "sha256", "size"}
                    or not isinstance(pic["sha256"], str)
                    or not re.fullmatch(r"[a-f0-9]{64}", pic["sha256"])
                    or type(pic["size"]) is not int or not 1 <= pic["size"] <= 512 * 1024):
                raise ValueError("Use a pinned screenshot with URL, SHA-256 and size")
            asset(pic["url"])

    heads = {row["id"]: row for row in index["sources"]}
    edits = plan.get("head", {})
    if not isinstance(edits, dict) or not edits.keys() <= heads.keys():
        raise ValueError("A head must refer to an existing source")
    for sid, row in heads.items():
        annotate(row, edits.get(sid, {}), folder)
    archives = plan.get("archive", [])
    versions = {(sid, row["version"], "stable") for sid, row in heads.items()}
    assets = {row["wasm_url"]: row["sha256"] for row in heads.values()}
    for item in archives:
        if not isinstance(item, dict) or set(item) - {"id", "folder", "channel", "metadata"}:
            raise ValueError("Invalid archive entry")
        sid, channel, path = item.get("id"), item.get("channel"), item.get("folder")
        if (not isinstance(sid, str) or sid not in heads or channel not in
                ("stable", "beta", "development") or not isinstance(path, str)):
            raise ValueError("Choose an existing source, archive directory and release channel")
        package = Path(os.path.abspath(plan_file.parent / path))
        if not check_output(package):
            raise ValueError("Expected a complete local release package")
        prior = json.loads(bounded_file(package / "index.json", MAX_INDEX_BYTES))
        row = next((s for s in prior["sources"] if s["id"] == sid), None)
        if row is None or (sid, row["version"], channel) in versions:
            raise ValueError("Missing or repeated source version on this channel")
        versions.add((sid, row["version"], channel))
        row["channel"] = channel
        annotate(row, item.get("metadata", {}), package)
        if assets.setdefault(row["wasm_url"], row["sha256"]) != row["sha256"]:
            raise ValueError("Give each different WASM payload an immutable URL")
        index.setdefault("releases", []).append(row)


def build_repo(out_dir: Path, base_url: str, repo_name: str, *, gzip_transfer: bool = False,
               release_plan: Path | None = None, previous_index: Path | None = None,
               shards: dict[str, Path] | None = None) -> None:
    out_dir = Path(os.path.abspath(out_dir))
    check_output(out_dir)
    if target_directory().resolve().is_relative_to(out_dir):
        raise ValueError("Cargo target directory must be outside the package output")
    out_dir.parent.mkdir(parents=True, exist_ok=True)
    # Keep both renames on one volume. Leave the backup intact if even
    # restoration fails, rather than deleting it with an automatic cleanup.
    scratch = Path(tempfile.mkdtemp(prefix=".source-build-", dir=out_dir.parent))
    staged, previous = scratch / "new", scratch / "previous"
    try:
        plan = read_release_plan(release_plan) if release_plan else {}
        count = write_package(staged, base_url, repo_name, gzip_transfer=gzip_transfer,
                              **({"release_plan": release_plan, "plan": plan} if release_plan else {}),
                              **({"shards": shards} if shards is not None else {}))
        check_output(staged)
        replace = check_output(out_dir)
        proposed = json.loads(bounded_file(staged / "index.json", MAX_INDEX_BYTES))
        if previous_index is not None:
            validate_update(json.loads(bounded_file(previous_index, MAX_INDEX_BYTES)), proposed)
        if replace and (out_dir / "index.json").exists():
            current = json.loads(bounded_file(out_dir / "index.json", MAX_INDEX_BYTES))
            validate_update(current, proposed)
            if "packages" in plan:
                retained = {row["id"] for row in proposed["sources"]}
                if current.get("plugins") or any(row["id"] not in retained for row in current["sources"]):
                    raise ValueError("Choose a fresh directory for a different catalog group")
        if replace:
            rename_package(out_dir, previous)
        try:
            rename_package(staged, out_dir)
        except BaseException:
            if previous.exists() and not os.path.lexists(out_dir):
                rename_package(previous, out_dir)
            raise
        if previous.exists():
            check_output(previous)
            shutil.rmtree(previous)
    finally:
        if not os.path.lexists(previous):
            shutil.rmtree(scratch)
    print(f"\nBuilt {count} source(s) into {out_dir}")


def release_packages(discovered: list[Path], selected: set[Path] | None = None):
    seen_ids: set[str] = set()
    packages: list[tuple[Path, list[dict]]] = []

    # Iterate trusted discovery paths even for a private subset, checking all
    # shipping identities before invoking Cargo for any selected package.
    for src_dir in discovered:
        meta = tomllib.loads(bounded_file(src_dir / "source.toml", 128 * 1024).decode("utf-8"))

        # Local candidates and drafts are never public catalog inputs.
        stage = source_stage(meta)
        meta.pop("draft", None)
        meta.pop("release_candidate", None)
        meta.pop("public_preview", None)
        approved = extractor_release(src_dir, meta, stage)
        if src_dir.parent == ROOT / "extractors" and stage != "preview" and not approved:
            if selected is not None and src_dir in selected:
                raise ValueError("Extractor requires explicit public preview approval or a reviewed stable digest")
            continue
        if stage not in ("released", "preview"):
            if selected is not None and src_dir in selected:
                if stage == "candidate":
                    raise ValueError("Local release candidates cannot enter a repository")
                raise ValueError("Draft sources cannot be packaged")
            continue

        manifests = source_manifests(meta, seen_ids)
        for variant in manifests:
            source_id = variant["id"]
            # Validate the fields used to render each index row before Cargo
            # runs. An additional identity cannot inherit the primary's labels.
            for field in ("name", "lang"):
                value = variant.get(field)
                if not isinstance(value, str) or not value.strip():
                    raise ValueError(f"{source_id}: expected a nonempty {field}")
            if type(variant.get("nsfw", False)) is not bool:
                raise ValueError(f"{source_id}: nsfw must be a boolean")
            if not isinstance(variant.get("description", ""), str):
                raise ValueError(f"{source_id}: description must be a string")
            if stage == "preview":
                variant["description"] = "Preview · Live use unverified. " + variant.get("description", "")
            release_references(variant)
            abi = variant.get("abi", SUPPORTED_ABI)
            if type(abi) is not int or abi != SUPPORTED_ABI:
                raise ValueError(f"{source_id}: unsupported ABI {abi} (expected {SUPPORTED_ABI})")
            origins = variant.get("origins")
            if not origins:
                raise ValueError(f"{source_id}: at least one origin is required")
            for group in (origins, variant.get("cover_origins", [])):
                if not isinstance(group, list) or len(group) > 32:
                    raise ValueError(f"{source_id}: expected at most 32 origins per list")
                for origin in group:
                    validate_origin(origin)
                if len(set(group)) != len(group):
                    raise ValueError(f"{source_id}: duplicate origin")
        if selected is None or src_dir in selected:
            packages.append((src_dir, manifests))

    return packages


def optimize_guest(folder: Path, destination: Path) -> Path:
    compiled = compile_source(folder, release=True)
    # An optimizer may strip custom sections. Check both sides of the step.
    require_untyped_wasm(bounded_file(compiled, MAX_WASM_BYTES))
    optimize_wasm(compiled, destination)
    return compiled


REFERENCE_GUESTS = {"org.omnira.testsource", "org.omnira.en.freewebnovel"}


def build_shard(out: Path, number: int, count: int, *, selected: set[str] | None = None) -> None:
    if not 0 <= number < count <= 32:
        raise ValueError("Invalid shard number or count")
    packages = release_packages(author_packages())
    # Keep the two raw reference guests together for the optimizer size tests.
    out.mkdir(parents=True, exist_ok=False)
    cursor = len(REFERENCE_GUESTS)
    for folder, rows in packages:
        sid = rows[0]["id"]
        if selected is not None and sid not in selected:
            continue
        if sid in REFERENCE_GUESTS:
            owner = 0
        else:
            owner = cursor % count
            cursor += 1
        if owner == number:
            dest = out / f"{sid}.wasm"
            optimize_guest(folder, dest)
            require_untyped_wasm(bounded_file(dest, MAX_WASM_BYTES))


def shard_files(root: Path, count: int) -> dict[str, Path]:
    expected = {f"guest-{i}" for i in range(count)}
    if not 1 <= count <= 32 or redirected(root) or {d.name for d in root.iterdir()} != expected:
        raise ValueError("Incomplete source shard set")
    files = {}
    for name in sorted(expected):
        folder = root / name
        if redirected(folder) or not folder.is_dir():
            raise ValueError("Invalid source shard directory")
        for item in folder.iterdir():
            if redirected(item) or not item.is_file() or item.name in files:
                raise ValueError("Invalid or duplicate source artifact")
            files[item.name] = item
    return files


def write_package(out_dir: Path, base_url: str, repo_name: str, *, gzip_transfer: bool,
                  release_plan: Path | None = None, source_dirs: list[Path] | None = None,
                  shards: dict[str, Path] | None = None, plan: dict | None = None,
                  include_plugins: bool = False) -> int:
    base_url = base_url.rstrip("/")
    if plan is None:
        plan = read_release_plan(release_plan) if release_plan else {}
    discovered = author_packages()
    if not discovered:
        raise RuntimeError("No source manifests found under sources/")
    selected = None
    if source_dirs is not None:
        if (not isinstance(source_dirs, list) or not source_dirs
                or any(not isinstance(folder, Path) for folder in source_dirs)):
            raise ValueError("Select a nonempty list of discovered source directories")
        selected = set(source_dirs)
        if len(selected) != len(source_dirs) or not selected.issubset(discovered):
            raise ValueError("Select distinct source directories from this checkout")

    # Validate shipping identities globally, even for a single local group.
    # A primary and its variants always share an artifact and stay together.
    packages = release_packages(discovered, selected)
    if "packages" in plan:
        ids = plan["packages"]
        if (source_dirs is not None or not isinstance(ids, list) or not ids
                or any(not isinstance(sid, str) for sid in ids) or len(set(ids)) != len(ids)):
            raise ValueError("Select distinct primary package IDs in the release plan")
        chosen = set(ids)
        packages = [(folder, rows) for folder, rows in packages if rows[0]["id"] in chosen]
        if len(packages) != len(chosen):
            raise ValueError("Only eligible primary package IDs can enter a release plan")
        local_ids = {row["id"] for _, rows in packages for row in rows}
        if any(dep not in local_ids for _, rows in packages for row in rows for dep in row.get("dependencies", [])):
            raise ValueError("Select the primary packages for all dependencies in this catalog group")
    archives = plan.get("archive", [])
    if not isinstance(archives, list) or sum(len(rows) for _, rows in packages) + len(archives) > MAX_RELEASES:
        raise ValueError(f"At most {MAX_RELEASES} total releases are allowed. Split packages across catalog plans.")

    wasm_out_dir = out_dir / "wasm"
    icons_out_dir = out_dir / "icons"
    wasm_out_dir.mkdir(parents=True, exist_ok=True)
    icons_out_dir.mkdir(parents=True, exist_ok=True)

    plugins = ROOT / "plugins"
    plugin_entries = (
        package_plugins(plugins, base_url, destination=out_dir / "plugins")
        if (selected is None or include_plugins) and "packages" not in plan and os.path.lexists(plugins) else []
    )

    entries: list[dict] = []
    if shards is not None:
        expected = {f"{rows[0]['id']}.wasm" for _, rows in packages}
        if set(shards) != expected:
            raise ValueError("Missing or unexpected source artifact")

    # Validate the entire catalog before invoking Cargo for even the first guest.
    for src_dir, manifests in packages:
        package_id = manifests[0]["id"]
        wasm_filename = f"{package_id}.wasm"
        dest_wasm = wasm_out_dir / wasm_filename
        if shards is None:
            compiled = optimize_guest(src_dir, dest_wasm)
        else:
            compiled = shards[wasm_filename]
            dest_wasm.write_bytes(bounded_file(compiled, MAX_WASM_BYTES))
        optimized = bounded_file(dest_wasm, MAX_WASM_BYTES)
        data = packaged_wasm(optimized, manifests)
        if data is not optimized:
            if dest_wasm.samefile(compiled):
                raise ValueError("Use a separate output for the packaged guest")
            dest_wasm.write_bytes(data)
        # Panic locations can retain workstation paths even in stripped WASM.
        if any(
            prefix.encode() in data for path, _ in build_roots()
            for prefix in (str(path), path.as_posix())
        ):
            raise ValueError("Compiled WASM contains a local build path")
        digest = hashlib.sha256(data).hexdigest()
        approved = manifests[0].get("extractor_release_sha256")
        if approved is not None and digest != approved:
            raise ValueError(f"{package_id}: packaged extractor differs from its reviewed release digest")
        size = len(data)
        if gzip_transfer:
            packed = precompress(data)
            if len(packed) < size:
                (wasm_out_dir / f"{wasm_filename}.gz").write_bytes(packed)

        for meta in manifests:
            source_id = meta["id"]

            icon_url = None
            icon_metadata = {}
            icon_src = src_dir / "icon.png"
            if os.path.lexists(icon_src):
                icon_filename = f"{source_id}.png"
                icon = icon_bytes(icon_src)
                (icons_out_dir / icon_filename).write_bytes(icon)
                icon_metadata = {"icon_sha256": hashlib.sha256(icon).hexdigest(), "icon_size": len(icon)}
                icon_url = f"{base_url}/icons/{icon_filename}"

            entry = {
                "id": source_id,
                "name": meta["name"],
                "lang": meta["lang"],
                "version": meta["version"],
                "abi": meta.get("abi", SUPPORTED_ABI),
                "nsfw": meta.get("nsfw", False),
                "origins": meta["origins"],
                "cover_origins": meta.get("cover_origins", []),
                "wasm_url": f"{base_url}/wasm/{wasm_filename}",
                "sha256": digest,
                "icon_url": icon_url,
                **icon_metadata,
                **({"supportedTypes": meta["supported_types"]} if "supported_types" in meta else {}),
                **{key: meta[key] for key in ("dependencies", "requirements") if meta.get(key)},
                "description": meta.get("description", ""),
            }
            entries.append(entry)
            print(f"    Packaged {source_id} v{entry['version']} ({size:,} bytes, sha256={digest[:12]}...)")

    if not entries:
        raise RuntimeError("No non-draft sources available for the repository")
    index = {
        "repo_version": 1,
        "name": repo_name,
        "sources": entries,
    }
    if plugin_entries:
        index["plugins"] = plugin_entries

    if release_plan is not None:
        apply_release_plan(out_dir, index, base_url, release_plan, plan)
        if "packages" in plan:
            # Plans may add dependencies to heads and archived releases.
            for row in [*entries, *index.get("releases", [])]:
                if any(dep not in local_ids for dep in row.get("dependencies", [])):
                    raise ValueError("Keep release plan dependencies in the selected catalog group")
    write_indexes(out_dir, index)
    return len(entries)


def write_indexes(out_dir: Path, index: dict) -> None:
    (out_dir / "index.json").write_text(
        json.dumps(index, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    (out_dir / "index.min.json").write_text(
        json.dumps(index, separators=(",", ":"), ensure_ascii=False) + "\n",
        encoding="utf-8",
    )


# Keep the original manga identities at the primary URL, including variants.
# Use stable directories rather than numeric slices that shift with every addition.
PRIMARY_MANGA = {
    "org.omnira.en.flamecomics", "org.omnira.en.manhwaz", "org.omnira.local.ubunchu",
    "org.omnira.local.keep", "org.omnira.local.commons", "org.omnira.local.commons.archive",
    "org.omnira.local.mangadex", "org.omnira.local.taddyink",
}


def catalog_group(folder: Path, rows: list[dict]) -> str:
    if folder.parent == ROOT / "extractors":
        # Keep required extractors beside their root clients (Archive Screen
        # and AniTube UA). Standalone extractors use the language indexes.
        if rows[0]["id"] in {"org.omnira.local.archive.screen.media", "org.omnira.uk.csst"}:
            return ""
        language = rows[0]["lang"]
    elif folder.is_relative_to(ROOT / "sources" / "manga") and not any(
        row["id"] in PRIMARY_MANGA for row in rows
    ):
        language = folder.parent.name
    else:
        return ""
    if language == "en":
        return "manga-en"
    if language in {"multi", "zh", "ja", "ko", "hi", "id", "vi", "th"}:
        return "manga-asia"
    return "manga-world"


def child_index(folder: Path) -> dict:
    """Pin the exact compact file served from a builder-selected group."""
    if redirected(folder):
        raise ValueError("Expected a local catalog directory")
    data = bounded_file(folder / "index.min.json", MAX_INDEX_BYTES)
    index = json.loads(data)
    if "source_indexes" in index or index != json.loads(bounded_file(folder / "index.json", MAX_INDEX_BYTES)):
        raise ValueError("Expected matching, non-nested child indexes")
    return {"path": f"{folder.name}/index.min.json", "sha256": hashlib.sha256(data).hexdigest(),
            "size": len(data)}


def build_split_catalog(out_dir: Path, base_url: str, repo_name: str, *, gzip_transfer: bool = False,
                        shards: dict[str, Path] | None = None) -> None:
    """Build all groups in a fresh directory and expose them in one rename."""
    out_dir = Path(os.path.abspath(out_dir))
    if check_output(out_dir) or target_directory().resolve().is_relative_to(out_dir):
        raise ValueError("Choose a fresh catalog directory outside the Cargo build")
    groups = {"": [], "manga-en": [], "manga-asia": [], "manga-world": []}
    packages = release_packages(author_packages())
    for folder, rows in packages:
        groups[catalog_group(folder, rows)].append((folder, rows))
    if shards is not None and set(shards) != {f"{rows[0]['id']}.wasm" for _, rows in packages}:
        raise ValueError("Missing or unexpected source artifact")
    for name, group in groups.items():
        ids = {row["id"] for _, rows in group for row in rows}
        if not ids or len(ids) > MAX_RELEASES:
            raise ValueError(f"Expected 1 to {MAX_RELEASES} releases in {name or 'main'}")
        if any(dep not in ids for _, rows in group for row in rows for dep in row.get("dependencies", [])):
            raise ValueError(f"Keep dependencies in the same catalog as their source in {name or 'main'}")

    out_dir.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".source-catalog-", dir=out_dir.parent) as scratch:
        staged = Path(scratch) / "repo"
        root = {}
        children = {}
        for name, group in groups.items():
            base = base_url.rstrip("/") + (f"/{name}" if name else "")
            files = None
            if shards is not None:
                keys = [f"{rows[0]['id']}.wasm" for _, rows in group]
                files = {key: shards[key] for key in keys}
            target = staged / name
            write_package(target, base, f"{repo_name} · {name}" if name else repo_name,
                          gzip_transfer=gzip_transfer, source_dirs=[folder for folder, _ in group],
                          shards=files, include_plugins=not name)
            check_output(target)
            index = json.loads(bounded_file(target / "index.json", MAX_INDEX_BYTES))
            if [row["id"] for row in index["sources"]] != [row["id"] for _, rows in group for row in rows]:
                raise ValueError("Source identities changed during packaging")
            if name:
                children[name] = child_index(target)
            else:
                root = index

        def check_root(expected: dict) -> None:
            for filename in ("index.json", "index.min.json"):
                if redirected(staged) or json.loads(bounded_file(staged / filename, MAX_INDEX_BYTES)) != expected:
                    raise ValueError("Root catalog changed during packaging")

        # Only the root advertises groups. Keep each child independently usable.
        check_root(root)
        root["source_indexes"] = list(children.values())
        write_indexes(staged, root)
        check_root(root)
        for name, expected in children.items():
            if child_index(staged / name) != expected:
                raise ValueError(f"Child catalog changed during packaging: {name}")
        rename_package(staged, out_dir)


def main() -> int:
    parser = argparse.ArgumentParser(description="Package Omnira Rust WASM sources and optional plugins.")
    parser.add_argument("--out-dir", type=Path, default=ROOT / "repo")
    parser.add_argument("--base-url", default=DEFAULT_BASE_URL)
    parser.add_argument("--repo-name", default=DEFAULT_REPO_NAME)
    parser.add_argument("--release-plan", type=Path, help="Local TOML release metadata and archived packages")
    parser.add_argument("--previous-index", type=Path, help="Compare each source with a prior local v1 index")
    parser.add_argument(
        "--gzip", action="store_true",
        help="Also write smaller .wasm.gz siblings for servers negotiating Content-Encoding gzip",
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--shard", type=int, help="Build a zero-based optimized guest batch")
    mode.add_argument("--assemble", type=Path, help="Directory of same-run guest artifacts")
    parser.add_argument("--shard-count", type=int, default=1)
    parser.add_argument("--split-catalog", action="store_true", help="Stage all v1 groups in a new directory")
    args = parser.parse_args()
    if args.split_catalog and (args.shard is not None or args.release_plan or args.previous_index):
        parser.error("--split-catalog requires a fresh full build or --assemble, without a plan or previous index")
    if args.shard is not None:
        build_shard(args.out_dir, args.shard, args.shard_count)
        return 0
    shards = shard_files(args.assemble, args.shard_count) if args.assemble else None
    if args.split_catalog:
        build_split_catalog(args.out_dir, args.base_url, args.repo_name, gzip_transfer=args.gzip, shards=shards)
        return 0
    build_repo(args.out_dir, args.base_url, args.repo_name, gzip_transfer=args.gzip,
               release_plan=args.release_plan, previous_index=args.previous_index, shards=shards)
    return 0


if __name__ == "__main__":
    sys.exit(main())
