# Omnira Sources

[Sources repository](https://github.com/IReaderorg/Omnira-sources) | [Omnira app](https://github.com/IReaderorg/Omnira)

External Rust WebAssembly (`.wasm`) sources and optional JSON plugins for **Omnira**.

Sources target `wasm32-unknown-unknown` and ABI 1. Omnira runs them inside its Rust `wasmi` sandbox. Availability of reader features depends on the host version and platform.

## Add this repository in Omnira

Open **Sources**. On the **Browse** toolbar, open **More source options** (⋮)
and choose **Add repository**. Enter a name and paste this
URL into **Repository HTTPS URL (index.json)**.

```text
https://raw.githubusercontent.com/IReaderorg/Omnira-sources/repo/index.min.json
```

The main address keeps the original sources and plugins. Readers that
support catalog discovery can find all three language collections from that
address. They include manga sources and video extractors. On older readers,
choose **Add repository** and enter a collection address from the table.

| Language collection | Repository URL |
| --- | --- |
| English | `https://raw.githubusercontent.com/IReaderorg/Omnira-sources/repo/manga-en/index.min.json` |
| Multilingual, Chinese, Hindi, Indonesian, Japanese, Korean, Thai and Vietnamese | `https://raw.githubusercontent.com/IReaderorg/Omnira-sources/repo/manga-asia/index.min.json` |
| Other languages | `https://raw.githubusercontent.com/IReaderorg/Omnira-sources/repo/manga-world/index.min.json` |

Choose **Save repository**, then open **Available**. Saving the address stays
local. Choose **Review repository** for one enabled repository. For several,
use **Refresh repositories** and review every destination before connecting.
Use **Install** or **Update** on a source and review the requested origins.
Omnira checks ABI 1 and the package's SHA-256 digest.

**Available** includes installed entries. Clear search and filters to see
the full reviewed list. Use **Installed** to browse or disable a source.
Removal asks for confirmation. **More source options** (⋮) also contains
**Repositories** and **Add source / .wasm file** for a trusted local package.
See [source preview and release criteria](AUTHORING.md#maintain-each-source-independently).

## Optional plugins

If your version of Omnira supports plugins, open **More → Plugins → Browse repository**
and choose the saved repository or paste the same index URL. Pick a theme, reading timer,
speech preset or translation provider to install. **More → Plugins → Install from file** also
accepts one plugin JSON file. Adding a source never installs a plugin.

[Plugin data](plugins/) includes 12 light/dark theme pairs, 13 Gradio speech presets,
5 translation presets, and a Pomodoro reading timer adapted from [IReader Plugins](plugins/NOTICE.md).
They configure existing reader capabilities. Installing one does not authorize
a provider request. Keep credentials in the reader. A remote provider may require
an account or a working server. New protocols and native features need reader support.

To update a plugin, edit its `plugins/<id>.json` file, keep its ID and kind stable,
and increase the integer `version`. Run `python tools/build_repo.py --split-catalog --out-dir NEW_DIRECTORY` and
`python -B -m unittest discover -s tools -p test_build_repo.py`. The builder
writes compact UTF-8 files of up to 32 KiB each and puts their URLs, sizes and
SHA-256 digests in the optional `plugins` array of both indexes. It supports
up to 128 ABI 1 packages. Readers that only support sources ignore that array.

## Public SDK and ABI 1

The [public SDK](https://docs.rs/omnira_source_sdk/0.1.2/omnira_source_sdk/) is pinned in Cargo.toml. Workspace guests inherit `omnira_source_sdk.workspace = true`. Independent crates can use `omnira_source_sdk = "=0.1.2"` from [crates.io](https://crates.io/crates/omnira_source_sdk/0.1.2). Cargo fetches it automatically. Implement `Source` and call
`export_source!(YourType)`. The SDK exposes manifest, listings, filters,
browsing, search, details, chapter pages and ordered text, HTML or image
content. A custom implementation can call `host::{http, html, settings,
webview}` and the individual `simple` helpers without a template. Return a
short error without page text, links or credentials. The host enforces
the installation's grants, redirects, memory, fuel, timeout and
cancellation. A request can fail at any host call. Stop the operation
on failure and keep keys stable across retries and upgrades.

For optional media or reader-supplied pages, also implement
`ExtendedSource` and use `export_extended_source!` **instead of**
`export_source!`. The exports, imports and ABI version stay the same.
A v1 manifest carries optional top-level `extensions.media` and
`extensions.page` declarations. Leave an operation undeclared to opt
out. Older hosts ignore optional fields. Offer useful v1 behavior for
those hosts. A required extension needs a compatible host before use.

- `media_advertisement` declares ordered kinds and capabilities. Version 1
  supports novel text, manga and manhua images, and movie and serial
  video descriptors. `media` returns ordered items and parts with stable
  keys. Use temporary links only as data. The host checks expiry and
  origins. A descriptor does not imply a player is available.
- `page_actions` opts into `BookDetails` or `Chapters`. Parse the supplied
  response through the same parser as the ordinary operation. The host
  sends only the reader-approved URL and document, without cookies,
  headers or network access. Reject incomplete or unrelated documents.
  Never report a partial page as the entire chapter list.

In the [Omnira engine workspace](https://github.com/IReaderorg/Omnira/tree/main/engine), check the SDK independently with `cargo test --locked -p omnira_source_sdk`
and `cargo check --locked -p omnira_source_sdk --target wasm32-unknown-unknown`.
Neither command builds the template or a packaged source.

## Optional factory

For shared defaults, depend on `omnira_template_simple_html` and
implement `factory::Site`. Return a `Definition` from `definition()`, then
export `Factory<YourType>` through the same SDK macro. Start with
`Definition::custom(manifest)`. Configure only the listings, routes,
selectors and ordering you use. Call `validate()` in the source's native
tests. The built-in selectors cover tag names, IDs, classes, descendant
and child combinations and comma groups.

Override an entire operation (`list`, `search`, `details`, `chapters` or
`content`) or only the part that differs. To reuse the normal request but
change the result, override `parse_details` and call
`def.parse_details(self, key, response)?` before editing the fields.
Calling the same hook on `self` would recurse. Request construction,
headers, authorization, transport, settings, pagination, images, chapter
order, error mapping and extension hooks are independently selectable.
The host applies the same permissions and resource limits to every path.
Use the public SDK alone for full control.

`python tools/build_repo.py --split-catalog --out-dir NEW_DIRECTORY --gzip` additionally creates smaller
`.wasm.gz` files when beneficial. Only serve them on the original URL
with negotiated gzip encoding, `Vary: Accept-Encoding` and a raw fallback.
Each digest covers the decoded module. Keep optional static PNG icons
outside the module, at most 128 KiB and 256 pixels per side. The index
records their digest and size. Choose a fresh output directory or an
intact previously generated repository.

## Repository Layout

```text
plugins/                   # Optional themes, timer, speech and translation data (plugin ABI 1)
Cargo.toml                 # Public Omnira SDK version (ABI 1)
templates/
  simple_html/             # Reusable CSS-selector template for standard HTML sites
sources/
  novels/en/
    testsource/            # Dummy source for offline/online Omnira verification
      Cargo.toml
      source.toml          # Source metadata (id, version, origins, cover_origins, nsfw)
      src/lib.rs
    freewebnovel/
  manga/en/
    flamecomics/
    manhwaz/
  manga/multi/             # Multilingual sources, including MangaDex and Taddy Ink
  manga/ja/ubunchu/
  manga/ko/keep/
  video/multi/en/          # Archive Screen, Blender Open Movies and CineStream
  video/movies/en/
    internetarchive_movies/
extractors/                # Independent resolver packages with their own identities
local-trials/              # Experiments and synthetic providers only
tools/
  build_repo.py            # Builds non-draft sources, optimizes WASM and writes repo/
  new_source.py            # Python scaffold with direct and factory templates
  source.py                # Optional pinned CLI selector
  cases/                   # Synthetic offline replays of the existing pair
.github/workflows/
  source-pr.yml            # Checks affected crates, grants and reviewed changes.
  build-and-publish.yml    # Verifies the workspace before a main push or manual run can publish.
```

## Incremental publication

On a push to `main`, the planner first checks the last published packages.
For missing builds it can recover completed batches from up to three recent
failed pushes on the same branch. Artifacts expire after one day. The log
shows how many packages were recovered and how many still need compiling.

Only matching inputs from ancestor commits qualify. Changes to a shared
reader rebuild its consumers. Changes to the build toolchain or an unknown
dependency can trigger a full build. The two reference guests always rebuild
for size checks. A manual workflow dispatch forces a clean build.

A failed run never becomes the release baseline. The planner checks the
GitHub artifact digest and WASM framing. The catalog job regenerates the
package metadata and enforces version checks against the last publication.

## Quick Start for Contributors

With a trusted prebuilt CLI and its independently reviewed SHA-256, install once in this checkout and run the first offline case suite. No PATH changes or app checkout are required.

```shell
python tools/source.py setup "/path/to/omnira-source" --sha256 "<trusted-sha256>"
python tools/source.py test testsource
```

Use `omnira-source.exe` on Windows. See [setup and compatible binaries](AUTHORING.md#use-a-compatible-standalone-cli-when-available) for platform requirements and local approval. A prebuilt CLI has yet to be published.

Keep each guest in `sources/<category>/<language>/<slug>/`. Use `multi`
as the language for a multilingual provider and `video/multi` for a catalog
spanning video formats. Real providers belong here throughout development.
The [provider inventory](MIGRATIONS.md#provider-drafts) tracks implementation
and verification separately from packaging. All 1,658 catalog sources and 79
independent extractors are eligible for packaging. Five sources retain stable
status. The other packages use public preview status. The two experiments
under `local-trials/` stay outside catalog discovery.
Earlier offline replays do not cover CineStream v3. Live search,
reading and playback remain unverified. [CineStream](MIGRATIONS.md#cinestream-v487-worked-trace)
can browse without a playback service. On a compatible host, pick VaPlayer
for eligible IMDb titles or AniZone for eligible anime episodes. Public HTTPS
add-ons remain optional. These server choices do not guarantee availability.
Archive Screen needs the
separately installed Archive Screen Media extractor. Each package needs its own
permissions. Drafts and local candidates stay private. Only the selected
preview manifests use the public_preview flag.
Source IDs, permissions and declared formats come from the manifest.

Start with [the author guide](AUTHORING.md). Use this checkout alone with its pinned Rust toolchain, the WASM target and locked dependencies. The independent [SDK template](tools/templates/direct.rs.in) and [optional factory template](tools/templates/simple_html.rs.in) do not register sources. Use the existing Test Source and FreeWebNovel as examples.

The new standalone `omnira-source` workflow is provisional. No verified prebuilt release or per-platform digest has been published. The optional helper requires a trusted digest and compatible executable before launching it. The SDK and local packaging scripts remain usable independently.

```sh
python tools/source.py list
python tools/source.py build novels/en/testsource --wasm-only
```

The shorter `en/testsource` and `testsource` selectors still work. For a
package with several variants, choose the exact source ID from the list.

See [the setup and compatibility notes](AUTHORING.md#use-a-compatible-standalone-cli-when-available) for exact commands, offline cases, changes in optional contracts, migration and release gates.
