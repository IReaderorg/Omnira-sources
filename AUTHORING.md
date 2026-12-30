# Source author guide

Start with the ABI 1 interface in [the public SDK](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/lib.rs). This repository is the only checkout a source author needs. The app supplies the sandbox and heavy libraries. The source ships one small WASM module and, optionally, a separate PNG icon.

## Source maintenance date

On a new source or a functional change, put `last_updated = "20261230"` immediately below its version in `source.toml`, using the actual date in YYYYMMDD format. Keep the date quoted. It records the last source edit and does not assert a successful live test. Leave unrelated entries untouched.

## One workspace and release history

Branch from main for each change. Use `source/<type>/<name>`, `fix/<type>/<issue>` or `sdk/<change>`. Keep stable IDs across moves. Put reusable factories in `templates/`, shared extractors in `extractors/`, optional plugins in `plugins/` and only disposable experiments or synthetic providers in `local-trials/`. Keep real provider drafts under `sources/` with `draft = true`. The category organizes code. Declare actual formats with `supported_types` in each identity's manifest. Limits and network grants still apply per identity.

The [PR workflow](.github/workflows/source-pr.yml) uses tools from the trusted base to label languages and media, reject duplicate IDs and show package sizes and permission changes. A crate change includes transitive dependents in both revisions. An SDK edit requires the whole workspace, offline ABI replay and maintainer approval of the current commit. New grants and draft promotions also need review. Docs-only edits check local links. The full release workflow still runs for main and manual releases. A missing reviewed Linux CLI pin blocks SDK replay until a matching executable is provisioned.

## What you can depend on

| Surface | Author guidance |
| --- | --- |
| Established ABI 1 | Use `Source`, `protocol`, `export_source!`, the original host HTTP/HTML/settings calls and stable IDs. The two existing sources used this contract before the current changes. |
| Established optional factory | [Test Source](sources/novels/en/testsource/src/lib.rs) replaces most default operations. [FreeWebNovel](sources/novels/en/freewebnovel/src/lib.rs) mixes custom responses and the HTML factory. Both styles use the same ABI. |
| Provisional additions | The new author CLI protocol, templates, typed extensions, HTTP v2, variants and signed repository metadata are local development work. Their acceptance tests and cross-version checks are outstanding. Keep new work on the established surface where possible. |
| Distribution | No verified standalone CLI artifact or digest is pinned yet. Do not fetch a random binary or derive the expected digest from an untrusted download. The exact current SDK edits are also local until released. |

The SDK crate's `0.1.3`, the tool's `0.1.0`, the module's integer release version, CLI protocol 1 and WASM ABI 1 are independent. Treat a reviewed immutable SDK revision and its Cargo.lock as a pair. A crate version alone does not identify a draft.

## Frozen novel API

The established ABI 1 novel surface above is frozen for compatibility. The reference checkout is `9ada51dc6fc6b0cf203bbcad4fdc02272fca16d6` with its matching `Cargo.lock`. This identifies the source snapshot only. Provisional additions in that checkout remain outside the freeze.

Existing novel sources must keep building without edits. Preserve public signatures, struct literals, default behavior, wire formats, IDs, keys and grants. Direct SDK use, independent factory overrides and delegation stay supported. New capabilities must be optional, separately versioned and safe to omit. A breaking change requires a separate major contract, a migration guide and continued ABI 1 support. Keep bulk migrations that rely on provisional features on hold until compatibility checks pass.

## Omnira 1.0 media contract

The 1.0 API shape is frozen for stabilization. Verification and publication
are pending. Keep the existing function signatures, payload names and key
meanings. Extend content through optional versioned capabilities. Fixes to
the release candidate must preserve the frozen novel surface and ABI 1.
Keep existing novel implementations unchanged. Import the SDK once, then use
either the direct types or any of the independent helpers below.

| Workflow | Direct contract | Optional helper |
| --- | --- | --- |
| Manga, manhwa, manhua | Content v1 with stable chapters, direction and ordered image or text segments | `templates::media::Edition::{manga,manhwa,manhua}`, `volume`, `part_in`, `pages` |
| Movie, series, audio | Content v1 with movie, episode, chapter or track parts and stable, individually selectable tracks | `Edition::{movie,series,video,audiobook,audio,podcast}`, `season`, `part_in`, `rendition`, `subtitle` |
| Deferred content | Provide the page for the requested cursor and resolve just the intended asset | `media::select_page` or `media::select_illustrated` for approved illustrated lookups |
| Separate extractor | `Track::extracted` stores an opaque reference. `Request::extraction` returns the checked key and cursor. | `templates::extractor::respond` rejects a different work, cursor loops and unresolvable nested references. |

Use the direct work, collection, part, segment and track types to replace any
default. Direction, language and all rights remain explicit author choices.
The host always enforces the grants. Direct files and manifest URLs are
different. A DASH representation URL pointing to a single file is a direct
track. Keep an actual MPD or HLS master URL when adaptation is required.
Embed a separate audio language in the adaptive manifest or media container
if it must play together with video. An independent audio track is a
separate playback choice.

An extractor returns the requested opaque key as its work key. Give image or
document handles a single unambiguous result. Audio/video results may expose
multiple renditions. Keep URLs, request headers and credentials out of the
reference. Resolving a reference never transfers a provider login.

## Port a provider in stages

For Cargo setup and exact exports start with [the SDK README](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/README.md). The examples below use synthetic inputs and do not create installable sources.

| Provider pattern | Example |
| --- | --- |
| IReader listings, filter values, a delegated factory step and direct chapter content | [Novel catalog](templates/simple_html/tests/novel_catalog.rs) |
| Mihon page order, deferred images and per-chapter origin review | [Illustrated chapter](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/tests/illustrated_chapter.rs) |
| Cloudstream series, an offline catalog, server selection, audio and paged video tracks | [Playback catalog](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/tests/playback_catalog.rs) |
| Scheduled TV, radio, live access and replay rights | [Broadcast programme](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/tests/broadcast_programme.rs) |
| Multiple languages, settings and a separately granted extractor | [Portable extension](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/tests/portable_extension.rs) |

Read [the pinned Kotlin call paths and known blockers](MIGRATIONS.md) before translating a provider. Port the provider logic you are allowed to reuse into Rust. Omnira runs small WASM guests. It cannot install a JVM extension, convert Kotlin automatically or confer playback rights. Keep declarative app add-ons in `plugins/`. A source variant is appropriate for a catalog or a resolver, not native UI or platform services.

1. Use the setup below and keep the documented ABI 1 IDs and data keys. Implement `Source` directly or override individual stages of an optional factory. Map IReader's `Filter.Select` to [a label and value table](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/templates_catalog.rs), `getMainPage` to discovery sections, search to paged results, and `load` to details. Pass a query-specific key to `host::pagination::resume` and save only a returned continuation with `remember`. Never assume the size of a filtered page.
2. Preserve the order of chapters, episodes and pages. For Mihon-style `pageListParse` use [the chapter example](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/tests/illustrated_chapter.rs). Keep chapter-relative keys across new CDN assignments. The host handles approved image requests and storage. Use `Edition::television()` or `Edition::radio()` with explicit `Programme::attach` data and broadcast negotiation for live media. Do not offer seeking, replay or download without rights.
3. For Cloudstream-style `loadLinks`, put a descriptor in the chosen part. Resolve it on demand. Place the first snippet in the episode builder and import `content::Track` there. In `ExtendedSource::resolve` delegate only a playback handle to the second snippet. Route any catalog or asset request separately. The supplied `request` is a `&content::Request`. `permitted_urls` stands for your provider's approved, bounded lookup. The SDK supplies no playback endpoint.

```rust
let server = Track::playback_server("original", "video", "Original", "show.s2.e5")?;
```

```rust
use omnira_source_sdk::{
    content::Track,
    templates::{media::{Edition, subtitle}, playback::load_links},
};
load_links(request, Edition::anime(), "Episode 5", |key, cursor, links| {
    let (video_url, caption_url, next) = permitted_urls(key, cursor)?;
    links.add(Track::file("v720", "video", "720p", video_url))?;
    if let Some(url) = caption_url {
        links.add(subtitle("en", "en", "vtt", url))?;
    }
    Ok(next)
})
```

Keep video resolutions together under the selected video descriptor. Use a separate audio descriptor for selectable audio-only playback. For each alternative supply its own stable key, format, language and real attributes. `Links` keeps the first result for a duplicate key. Preserve successful callbacks if another optional resolver fails. Keep permissions on both the descriptor and resolved track as restrictive as the underlying media requires. See [the callback example](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/templates_playback_tests.rs). With direct SDK calls, decode `request.playback_links()?`, echo `request.work_key` in a bounded content page and return direct tracks. The selected key identifies a server, never a temporary URL, cookie or credential.

4. To split providers, implement `Variants` and export via `dispatch_variants`. The [two-language package example](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/tests/portable_extension.rs) uses distinct IDs, preferences, a versioned dependency and a separate extractor. Selecting one identity does not activate its siblings. Keep settings, login sessions and grants isolated. Use `templates::extractor::respond` for independently installed resolvers and keep direct use of `ExtendedSource` available.
5. Use the [host request API](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/host/request.rs), host parsing and utilities. Request only the features and origins you need. Cookies, login and refresh belong to the scoped host session. Honor denial and user verification. Media redirects are a player operation. The host revalidates each destination and can ask for an exact additional origin. A catalog permission never grants a CDN. Chunked guest reads intentionally reject redirects. No decoder, HTTP stack or headless browser belongs in a guest.

The new examples and `source.playback_links` are provisional until combined native, WASM and app verification. The frozen novel API is unchanged. Keep provisional ports out of publication until their real workflows pass.

### Illustrated membership on later pages

With `source.illustrated`, request `Feature::new("host.illustrated_index_hint", 1).optional()` to receive a temporary numeric hint through `host::settings::get("omnira.illustrated.index_cursor.v1")` during a selected chapter or asset lookup. Accept only your own bounded page format. Recheck current membership of the requested chapter on that page before loading an image. Rows may shift. Use the original bounded lookup if the page changed or the host supplies no hint. See the [regional reader](templates/mihon_regional/reader.rs). Keep network and offline permissions independent.

### Multi-step server lookups

The optional `host.playback_switches` v1 contract depends on `source.playback_services` v1. A reviewed playback index may read a default-off, unconditional `switch` whose key begins with `catalog.`. Only an explicit edit of that key at the current preference schema version enables it. Declare it with `Feature::new("host.playback_switches", 1).optional()`. Check support and read the value through `host::settings::get` in the index. Earlier hosts keep the switch off. Never use a switch to grant an origin. A selected server receives none of these preferences. For offline CLI replay use `"playbackSwitches":["catalog.anime_ids"]` only on a `resolve` request with `"role":"playback_index"`. Keep this list on the case beside `request`, with synthetic responses only.

For an index covering many pages, optional `host.index_continuations` v1 with `host.pagination` v1 and `source.playback_index` v1 keeps existing `pagination::remember` hints until the exact next cursor in one host-driven walk. Use at most 32 hints of 2,048 bytes each. Save only compact public IDs. End of walk, error, a changed work, module, policy or switch, and separate author invocations discard the hints. On a miss keep the independently available servers and omit the unmatched choices.

The provisional `host.playback_steps` v1 feature permits up to four distinct anonymous GETs for one selected server. The server origin, original time limit, stricter caller limits and request size limits still apply. Headers, redirects to another origin, temporary cookies and POST exchanges cannot be granted through this feature. A repeated request stops the lookup. Existing server handles keep their two-request budget.

For SDK 0.1.3 declare `Feature::new("host.playback_steps", 1).optional()` with `source.playback_providers`. Offer a selection such as `Track::playback_server("film", "video", "Original", "builtin.film.steps.movie.tt123")?` only if the feature is supported. Keep the ordinary provider metadata and exact origin review. Resolve the title and return only the selected work’s authorized links. Omit that choice on earlier hosts unless a shorter independent lookup exists. The CLI accepts the usual `playbackProvider` and matching `links.v1.builtin.film.steps.movie.tt123` selection for offline replay.

Use optional `Feature::new("host.playback_editions", 1)` alongside `host.playback_steps` for servers returning different cuts of one episode. A selected step handle can return one part with up to three video segments and 64 tracks total. Construct each segment with its own `Links::segment`, including only captions belonging to that rendition. Keep every segment and track key unique within the part. The four-request budget, origin review and denial handling remain unchanged. Older hosts need the single-server selection. See [Just4Anime](sources/video/multi/en/cinestream/src/builtin/trials/just4anime.rs) for a conditional implementation.

### Approved session reads

Use [Novelight](sources/novels/en/novelight/src/lib.rs) for an optional session after an anonymous page proves insufficient. Keep each capability optional for an independently usable public path. If no public path exists, require all three at install time. Older hosts must skip the optional operation or reject an unsupported requirement. Never downgrade a session read to an unreviewed request.

```rust
use omnira_source_sdk::{
    capabilities::{COOKIES, CSRF, HTTP_V2},
    host::request::{Csrf, SessionGet},
};
let capabilities = [HTTP_V2.optional(), COOKIES.optional(), CSRF.optional()];
let response = SessionGet { page, url, csrf: Csrf::Query }.send()?;
```

The optional factory equivalent is `omnira_template_novel_pages::session_get(site, page, url, Csrf::Query)`. Supply a public HTTPS page without query parameters and a same-origin GET target without a CSRF field. Query mode binds the page's declared CSRF field to the second request. Cookie mode requires a valid, provider-issued CSRF cookie. Two requests count toward the same operation budget. Each requires a live, explicit cookie grant for this installation and origin. No redirects, guest-selected headers, automatic writes or raw cookie access are available through this operation.

The host rechecks the session before use and after delivery. Expired sign-in can ask the reader to approve an isolated browser session. A headless host or unsupported browser must stop. A challenge, subscription restriction or denied grant must never trigger an attempt with weaker permissions. The HTML bootstrap response, CSRF value and cookie jar stay with the host. Use only synthetic offline fixtures and keep the draft inactive until the required checks pass.

## Start with the existing checkout

Open a terminal at the root of `Omnira-sources`. Use Rustup with the [pinned toolchain](rust-toolchain.toml). The first two commands install the toolchain and WASM target. Fetch locked dependencies once when online. The optional helper scripts use Python 3.11 or newer.

```sh
rustup toolchain install 1.98.1 --profile minimal
rustup target add wasm32-unknown-unknown --toolchain 1.98.1
cargo fetch --locked --target wasm32-unknown-unknown
```

You can edit the SDK-based code without a CLI. The [direct template](tools/templates/direct.rs.in) uses the SDK alone. The [HTML template](tools/templates/simple_html.rs.in) adds the optional factory. These are unregistered templates. No package is activated by opening them.

Cargo can build the independent SDK and both existing modules. The optional shortcut `python tools/source.py build testsource --wasm-only` selects one existing package and runs a locked offline Cargo build with path remapping. It selects the WASM library reported by Cargo for that manifest. This step skips host execution and compatibility checks and publishes nothing.

```sh
cargo build --offline --locked --target wasm32-unknown-unknown -p omnira_source_sdk
cargo build --offline --locked --target wasm32-unknown-unknown --release -p source_en_testsource -p source_en_freewebnovel
```

## Choose a stable authoring path

Put a regular guest in `sources/<category>/<language>/<slug>/`. The language
and slug stay together when a guest moves. Use the implementation's main
reading or playback path to choose the category.

| Category | Example |
| --- | --- |
| `novels` | [FreeWebNovel](sources/novels/en/freewebnovel/) provides prose chapters. A novel may also contain illustrations. |
| `manga` | [ManhwaZ](sources/manga/en/manhwaz/) provides ordered illustrated pages. |
| `manga` with language `multi` | [MangaDex](sources/manga/multi/mangadex/) keeps a single multilingual identity. |
| `video/multi` | [CineStream](sources/video/multi/en/cinestream/) separates listings, episode lookup and the selected server. See the [CineStream host contract](#optional-playback-services). |
| `video/movies` | [Internet Archive Movies](sources/video/movies/en/internetarchive_movies/) provides film playback descriptors. |

Use workspace dependencies for the SDK. A local template path starts with
`../../../../templates/` in a novel or manga crate and
`../../../../../templates/` in a movie crate. Add a workspace member glob
only when its category has a crate. For example, the first series crate would
need `sources/video/series/*/*`. Folder names do not declare formats, change grants or release a draft.

#### Independent draft workspaces

Keep a port with its own Cargo workspace explicitly excluded in the root
`Cargo.toml`. Use a relative SDK path, preserve its lock and keep
`publish = false`. The author tool lists drafts by stable ID alongside regular
guests. It uses the selected manifest for a one-shot build, for example
`python tools/source.py build manga/multi/mangadex --wasm-only`. A missing
entry point or independent lock remains a blocker. Never regenerate a lock
to conceal a dependency mismatch. Watch and package require a root member.
A separate extractor has its own manifest and permissions under `extractors/`.
A source names the required ID and version without inheriting its grants.
For a stable extractor, record the reviewed lowercase SHA-256 of the final
optimized, typed WASM as `extractor_release_sha256` in its primary manifest
after the CLI and authorized playback gates pass. Integrate its workspace
and lock first. The catalog builder checks the final bytes, including shard
inputs. A digest change needs fresh review. Private local builds can still
be inspected without granting catalog eligibility.

Before release, review the standalone build, move the guest into the root
workspace, reconcile the workspace lock, run all compatibility checks and
establish authorized reading or playback. Review every permission and
dependency. Removing the draft flag alone cannot promote an independent guest.

1. Keep the source ID, language, integer version, adult flag and origins in `source.toml` aligned with `SourceManifest`. Preserve existing source IDs verbatim. Keep only the approved website origins in `base_urls`. Declare separate cover origins when necessary.
2. Keep work and chapter keys stable across pagination, searches, retries, sorting and domain moves. Use the same keys in details, the chapter list and content. Never use a display title, index, temporary URL, bearer value or redirect as an identifier. For existing v1 sources, retain the established URL key format.
3. For direct implementations use `Source` and `export_source!(SiteConfig)`. The SDK exposes listings, filters, browse, search, details, chapter pages, content and the individual host helpers. No template must be imported.
4. For the HTML factory, provide `factory::Site::definition`, use `Factory<SiteConfig>` in the export and customize only the routes, selectors or hooks that differ. Every default can be replaced. Metadata-only configuration starts at `Definition::custom(manifest)`. A paged listing needs both `{page}` and a next selector. A search route needs a `{query}` parameter. Choose `Media::Prose`, `Images` or `Mixed` to preserve document order.
5. Increase the release version for changed bytes. Keep the previous module, index, permission list and cases. A change to keys, request semantics, grants or persisted settings requires an explicit migration plan.

To post-process an existing parser, delegate to the definition inside your `Site` implementation. Calling the hook on `self` here would recurse.

```rust
fn parse_details(
    &self,
    def: &Definition<'_>,
    key: &str,
    response: &HostHttpResponse,
) -> Result<BookDetails, String> {
    let mut details = def.parse_details(self, key, response)?;
    details.title = details.title.trim().to_owned();
    Ok(details)
}
```

Request construction, headers, authorization, transport, parsing, pagination, sorting and error mapping each have their own hooks in [Site](templates/simple_html/src/factory/source.rs). Replace `details` to own the full operation. A source may move between the two paths without changing its ID or keys.

## Use a compatible standalone CLI when available

Install a reviewed `omnira-source` binary once for this checkout. This works without a PATH edit, Flutter, an app checkout or a native host build. The reader's separate `omnira source` command operates on installed providers.

Obtain the binary for your OS and CPU and its expected SHA-256 from a trusted maintainer through an independent channel. Use the extracted executable, named `omnira-source.exe` on Windows. There is no pinned public CLI distribution yet. Do not use a digest computed from an untrusted download as approval.

```shell
python tools/source.py setup "/path/to/omnira-source" --sha256 "<trusted-sha256>"
python tools/source.py setup
python tools/source.py test testsource
```

The first command checks the supplied digest **before** running the version handshake, checks the CLI version, protocol and ABI, then installs in the Git-ignored `tools/bin/<platform>/` folder. The second checks the active installation. Rerun the first command with a new reviewed build to replace it. Version or digest failures preserve the previous installation.

Development approval is scoped to this checkout, platform and CLI version under `~/.config/omnira-source/`. No credentials or machine paths enter Git. A checkout at a different path needs its own approval. CI accepts only [reviewed platform pins](tools/cli.toml). Once a release pin exists for your platform, omit `--sha256`. Local overrides cannot replace a release pin.

For an existing installation the selector checks an explicit absolute `OMNIRA_SOURCE_CLI`, then the checkout, then PATH. Without a release pin, external tools require `OMNIRA_SOURCE_CLI_SHA256`. Unset the explicit path before switching to a checkout install. The wrapper rechecks the executable digest before each launch.

With a trusted compatible CLI, run one of these workflows. The helper accepts a category path such as `novels/en/testsource` or `video/movies/en/internetarchive_movies`, with an optional `sources/` prefix. A language/slug pair, a unique slug, a Cargo package or a source ID also works. Use the exact ID for a bundled variant.

```sh
python tools/source.py inspect testsource
python tools/source.py test testsource
python tools/source.py run freewebnovel --case details --trace
python tools/source.py watch freewebnovel --case search-rtl
python tools/source.py docs testsource
```

The helper builds the selected crate first unless you pass `--artifact FILE` to `inspect`, `docs`, `run`, `test`, `compare`, `validate` or `package`. Use the unpacked file from `repo/wasm/` to exercise the exact optimized bytes referenced by an index. The selected ID and CLI checks still apply. For example, run `python tools/source.py test testsource --artifact <packaged-module.wasm>` with the actual path. It uses `cases.json` in the selected source directory or [the existing cases](tools/cases/) for these two packages. Watch rebuilds and replays after edits. Interrupt with Ctrl+C. Build failures must be fixed before interpreting results.

The same standalone executable works without Python. Run the following from the source checkout with the default Cargo target directory. Substitute `CARGO_TARGET_DIR` if you have configured a different one.

```sh
omnira-source --version --json
omnira-source build source_en_testsource
omnira-source inspect target/wasm32-unknown-unknown/release/source_en_testsource.wasm
omnira-source test target/wasm32-unknown-unknown/release/source_en_testsource.wasm --cases tools/cases/testsource.json
omnira-source build source_en_freewebnovel --cases tools/cases/freewebnovel.json --case details --trace
```

For a resolver case use `{"op":"resolve","version":1,"work_key":"example"}` with the same optional fields as `content`. Expect `{"kind":"content"}`. Only that case’s synthetic response origins and optional `grants` array of canonical HTTPS origins are eligible. For ordinary resolve cases, every origin must appear in the selected manifest. A selected built-in provider has its own isolated grant as described below. Grants can describe a returned asset without contacting it. Each actual request still needs an exact ordered fixture response.

### Playback diagnostics in the development CLI

Use a reviewed CLI that lists `extractor` and `probe` in `--help`. A CLI advertising ABI 1 alone may lack these commands. Run the actual packaged bytes offline first. The examples use synthetic identifiers.

```sh
omnira-source test catalog.wasm --source org.example.catalog --cases playback-cases.json --trace
omnira-source extractor catalog.wasm --modules plan.json --chain
```

```json
{
  "version": 1,
  "catalogOrigins": ["https://catalog.example.org"],
  "reference": "extract/host/media.example.org/item42",
  "workKey": "film-42",
  "modules": [{"file":"resolver.wasm","id":"org.example.resolver","origins":["https://media.example.org"]}]
}
```

Put the extractor beside the plan. Supply the real catalog work key for `--chain`. Omit both to inspect selection only. The temporary registry checks each artifact, role, grant and dependency. An offline chain stops at a terminal choice or the first network review. Use only synthetic inputs with `--trace`. For [built-in replay](sources/video/multi/en/cinestream/playback-cases.json), match `playbackProvider` to the handle and give it one exact origin in `grants`. A [service exchange](sources/video/multi/de/dmax/playback-cases.json) also declares `playbackExchange` and `approveWrite`. These fixtures never approve live writes.

**Multiple mirrors, provisional.** In [the shared video factory](templates/cloud_video/src/factory/routing.rs), negotiate both routing and choices. The [regional adapter](templates/regional_video/src/routing.rs) also supports direct files alongside reviewed references. SDK 0.1.3 guests can construct the existing work, part, segment and track types directly. Use `templates::extractor::choices` for a checked menu or `templates::extractor::discovered` to select a compatible fallback after negotiation. Direct-only and single-handoff guests need no changes.

A negotiated choices menu may show more than one eligible installation for one endpoint. The host binds each choice to the original selection, the guest service key, expiry and that installation’s grants. When an installation changes, refresh the choices. Without the negotiated menu, an ambiguous automatic match fails. Direct files and distinct mirrors stay independently selectable.

A separately installed extractor using the selected resolution contract can request `Feature::new("host.extractor_context", 1).optional()` in addition to `source.extractor_only` and `source.resolve`. Each selection begins anonymously. A successful same-origin page can provide the referrer for subsequent requests. Temporary cookies require the extractor’s HTTP v2 and cookie capabilities and its own approved grant. A provider login or another extractor’s cookie jar never enters that session.

With a CLI supporting the new contract, `extractor --chain` reports separate counts for direct qualities and installed choices. To exercise one child, add a `"route": [{"module": 0, "label": "Mirror A"}]` entry to the plan. The index refers to the local module list, never to the ordering of a provider response. Use an exact label when the module serves multiple candidates. Ambiguous matches stop. The offline command stops before each network request.

For an explicitly approved live `probe`, omit `reference` and `workKey` from this file. Keep `version`, `catalogOrigins`, `modules` and optional `route`. Supply the real work and origin flags as usual, plus `--modules plan.json --extractor-origins https://media.example.org` with the exact reviewed origins, comma-separated. A plan or recorded case never grants access. The isolated host installs the exact bytes and rechecks each requested module and origin. Only a separate `--media-origin` permits transport. These diagnostics do not establish decoder playback.

For a temporary playback jar, use `"playbackContext":{"cookies":"temporary"}` with an explicit `"approveCookies":true`. The guest must declare `host.playback_context` v1, `host.http.cookies` v1 and `host.http` v2. Use `host::request::Request::get(url).send_text()` for each anonymous lookup. The host supplies approved cookies. An ABI 1 `http::get` call from a guest that negotiated HTTP v2 stops before transport. Set `"setSession":true` on the first synthetic GET and `"expectRequest":{"cookie":true}` on the second to check continuity. To exercise denial, use `"approveCookies":false`, no responses and `"expectError":"source.permission"`. Each case has a fresh jar. Raw cookie values, account sessions and combining a jar with a service exchange are rejected.

After explicit live approval, use `probe file.wasm --live --source ID --catalog-origins ORIGINS` with one of these forms. Use comma-separated public HTTPS origins only.

- `--listing LISTING_ID` or `--query PUBLIC_TERM`, optionally with `--page N`, reports the catalog status and result count.
- `--work PUBLIC_URL --provider-origin ORIGIN` selects a public movie. For a numbered episode add both `--season N --episode N`. For an unnumbered episode add `--part-key PUBLIC_ID` with the exact public part key from the source. Ambiguous and missing matches fail. Never use a list offset, private URL or credential. The work URL must have no query or fragment. Add `--media-origin ORIGIN` only for permitted media, then `--redirect-origins ORIGINS` only for explicitly reviewed delivery sites.

- With a reviewed media origin, `--caption 1` reads the first external subtitle of the selected quality. Use a CLI whose help lists this flag. It requires the same session review as the player. A caption host on another origin also needs explicit approval. `mediaReady` distinguishes successful video transport from a later `captionSelection`, `captionTransport` or `captionParse` failure. `captionCues` counts decoded cues without logging their text.

Check the stage first. `catalogHttp` and `providerHttp` report catalog and resolver responses. `mediaHttp` and `captionHttp` show the last attempt for each transport, including redirect responses. Each list holds up to 16 numeric status codes. A pending `redirectReview` stops before connecting to an unapproved origin. A provider HTTP failure occurs before HLS discovery. A manifest, variant or segment failure occurs after selection. The command reports counts and status codes without URLs or credentials and never starts a decoder. Confirm advancing time, quality changes and available captions in a separate Omnira profile before claiming playback.

## Create and iterate later

For authorized additions, use `python tools/source.py new LANG SLUG NAME ORIGIN --category novels --template direct` or select `--template simple_html`. The standalone helper and `python tools/new_source.py` default to `novels` when the category is omitted. Choose `--category manga` or `--category video/movies` for those layouts. No existing directory is replaced. A newly added local workspace member needs one intentional lock update. Use `cargo metadata --offline --format-version 1` and review only the expected local package changes before returning to locked builds. A move with the same package and dependencies keeps the existing lock. Never refresh dependencies as part of routine source edits.

The routes and selectors in a new scaffold are generic. Customize them for your authorized content. Keep a short synthetic page outside user data and run `omnira-source selector PAGE.html` to try CSS interactively. Enter `:quit` to leave. Pass a selector and `--attr href` for one attribute query. Do not save raw production HTML, secrets, cookies or user records.

Offline replay uses a UTF-8 JSON object with `version: 1`, the exact `source` ID and up to 64 named cases. Each case supplies an ABI request, ordered synthetic responses and a nested expected result or a stable `expectError` code. A case must consume its own responses. Names select one workflow with `--case`. Arrays in expectations match an ordered prefix, and an empty expected array means an empty result. Add sentinel records or separate page assertions where length matters. `--trace` is for redacted request information. With no case file only manifest, listings and filters are exercised. Passing a URL in a fixture never grants network access.

For repeated edits use `omnira-source build PACKAGE --watch --cases tools/cases/NAME.json`. Keep the case file in the checkout. The command watches the selected package, its local dependencies and the selected case file. Rebuild explicitly after changing a custom build script’s external inputs.

Use Cargo's default library name for the CLI build and watch commands. If a manifest overrides `[lib].name`, build with `--wasm-only` and pass the resulting file with `--artifact` to the commands that accept it. Use the default target directory or set `CARGO_TARGET_DIR` explicitly so both tools resolve the same output.

### Reader operations

These optional cases use the app’s Rust operations without a reader profile. They leave the source ABI unchanged. Use the same synthetic `responses` and `expect` or `expectError` fields as an ABI case.

| Request | What to expect |
| --- | --- |
| `{"op":"reader_catalog","version":1,"book_key":"…"}` | `kind: reader_catalog`, `info`, `publicationStatus`, `pageCount`, `chapterCount` and deduplicated `chapters` in reading order. Chapter rows contain `url`, `title` and optional positive `uploadedAtMs`. The catalog must reach its final page within 100 pages and the case’s 32-response budget. |
| `{"op":"reader_filters","version":1,"selected":[{"id":"genre","value":"Fantasy"}]}` | `kind: reader_filters`, reader-visible `filters` and validated `selected` values in guest order. Omit `selected` to inspect available filters. |
| `{"op":"reader_chapter","version":1,"chapter_key":"…"}` | `kind: reader_chapter`, reader `text` and `images` with zero-based part `sequence`, UTF-8 byte `textOffset` and optional `alt`. No images are fetched. |

### Synthetic permissions and request matching

To replay a user-approved WebView result, use a separate ordered `"webview":[{"url":"https://approved.example/work/1","html":"<main>Example</main>","waitSelector":"main"}]` array with a synthetic page on the selected source’s declared base origin. Use a canonical public HTTPS URL with no query, fragment or credentials. An optional selector asserts an exact match. Each HTML body is limited to 1 MiB. HTTP and WebView responses share a 32-entry limit and a 4 MiB case file. Omit the field for verification-required behavior. An empty array forbids uncached WebView fetches. Unused or mismatched entries fail the case. This runs offline with no browser, live session or cookies.

Optional case fields exercise the same negotiated host contracts without a live client. Each case and module gets fresh state. Do not copy website responses, cookies, credentials or user data into cases.

- `access` is a list of objects with a declared HTTPS `origin` and optional `writes` (an array of allowed methods), `events`, `sockets`, `cookies`, `bearer` and `refresh` flags. All flags default to false. Refresh needs bearer. The host generates temporary synthetic values. The anonymous `resolve` operation rejects these overrides.
- `preferences` applies an ordered array of `{"key":"quality","values":["auto"]}` edits through the guest’s declared schema. Supply visible editable keys only. Use `{"op":"accounts","version":1}` to exercise public device account metadata offline.
- An HTTP reply can supply a UTF-8 `body` or a `bytes` array. Use lower-case `headers` for range, caching, rate limits or redirects. `setSession: true` creates a synthetic cookie. `expectRequest` can match an exact synthetic `body`, a subset of safe `headers`, a boolean `cookie` presence and `credential` set to `none`, `original` or `replacement`. Raw authorization and cookie headers are rejected. For a foreground CSRF session, declare the exact origin and the synthetic cookie grant. Add `"setCsrf": true` to the bootstrap HTML reply. Use `"expectRequest": {"cookie": true}` on the AJAX reply. For query mode add `"csrfQuery": true` alongside its URL. The offline transport provides fixed test values. Never include a CSRF value, session cookie or live response in a fixture.
- Use `contentType` set to `text/event-stream` for SSE. A WebSocket reply takes the form `{"url":"wss://example.org/events","messages":["ready"]}` on the corresponding approved origin. Messages are synthetic text only. An unmatched request fails the case and never falls back to the internet.

## Optional extensions and older readers

Use `ExtendedSource` and `export_extended_source!` for negotiated operations. Keep the original `Source` methods usable on older readers if the extensions are optional. A plain export still supports legacy actions only. The optional factory implements the same trait, so no adapter package is needed.

| Contract | Version | Declaration and limits |
| --- | --- | --- |
| Legacy host HTTP, HTML, settings and filters | 1 | Existing ABI 1 operations. Legacy media and supplied-page actions retain their own advertisements and callbacks. |
| `host.http` | 2 | Declare `HTTP_V2`. Use [Request](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/host/request.rs). A v2 source must use the scoped envelope. The factory can override `scoped_request`. Cookies and bearer are off by default. |
| `host.http.csrf` | 1 | [Approved session reads](#approved-session-reads) require HTTP v2, cookies v1 and a reviewed foreground session. Pre-release, offline fixtures only. |
| `host.http.write`, `host.http.cookies`, `host.http.bearer` | 1 | Each needs HTTP v2 and independent permission. Credentials stay in the host. A rejected request must never retry with greater authority. |
| `source.accounts` | 1 | Optional public device-code clients from [accounts](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/accounts.rs). Declare `HTTP_V2` and `BEARER` too. `accounts()` stays offline. A website must support public clients and [device authorization](https://www.rfc-editor.org/rfc/rfc8628.html) on the same approved HTTPS origin. Ask for the minimum scopes, use no client secret and provide a signed-out path. Only the reader can initiate sign-in, finish, renew and disconnect. Credentials never enter the guest. |
| `host.http.sse` | 1 | Requires HTTP v2 and a separate foreground grant. Use `host::request::Events::new(url).read()` for one anonymous HTTPS window, up to 16 events, 64 KiB and five seconds. No automatic reconnect. |
| `host.http.websocket` | 1 | Provisional. Requires HTTP v2 and separate reader approval for the matching HTTPS origin. Use `host::request::WebSocket::new(url).read()` for a single anonymous `wss://` window of up to five seconds, 16 text messages, 16 KiB each and 64 KiB total. No query, credentials, fragments, redirects, outgoing guest messages or background reads. |
| `host.utilities` | 1 | Pure, bounded [host helpers](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/host/utilities.rs). Check support or provide a legacy parser. |
| `source.content` | 1 | Use [content](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/content.rs) or factory `work_page`. Work, part and asset keys remain separate from temporary fetch URLs. Use `..Default::default()` for additive models. |
| `source.metadata`, `source.extractor`, `source.broadcast` | 1 | Require content v1. Extractors have independent grants. A programme must require both content and broadcast, with explicit live, replay and seek rights. |
| `source.illustrated` | 1 | Declare `CONTENT`, `RESOLVE` and `ILLUSTRATED`. For an online chapter index return `Work::illustrated_catalog(key, kind, title).into()` from offline `content`. After consent, `resolve` without a part returns chapter headers with empty segments. With a part key, return only that chapter’s ordered image and text segments. Keep work and chapter keys, kinds and chapter titles stable. Images have their own approval. For static catalogs use ordinary `content` without this feature. |
| `source.playback_links` | 1 | Declare `CONTENT`, `RESOLVE` and `PLAYBACK_LINKS`. Require all three when no direct fallback exists. Otherwise test `PLAYBACK_LINKS.supported()` before emitting a deferred server and supply existing direct tracks on older hosts. Resolve only the chosen `links.v1.` key with no part or asset selector. The host bounds continuation. A selected built-in resolver can hand off one track only with the negotiated routing extension. Live programmes use the broadcast contract. |
| `source.playback_index` | 1 | Declare `CONTENT`, `RESOLVE` and `PLAYBACK_INDEX`. Return `Work::playback_catalog(key, kind, title).into()` offline for an online movie, series, anime, serial, audiobook, podcast or mixed catalog. Once approved, `resolve` with that work key and optional cursor returns the same work kind and title with real parts and playable audio or video descriptors. Keep track lookup and playback separately authorized. |
| `source.extractor_only` | 1 | Require `CONTENT`, `EXTRACTOR` and `EXTRACTOR_ONLY` together for a dedicated service. It stays in source management and has no catalog. A source that also offers books omits only the last marker. |
| `source.resolve` | 1 | Declare `CONTENT` and `RESOLVE`. Keep `content` or factory `work_page` offline. Override `resolve` only for an explicitly selected asset, installed extractor or approved illustrated lookup. Use the same keys, kinds, edition and language when returning a fresh URL. The reader uses an anonymous context for each lookup, with up to four requests, two MiB per response and a 12-second deadline. |
| `source.storyboard` | 1 | Requires content v1. Use [Storyboard](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/storyboard.rs) for optional same-origin preview sheets. Give each a stable segment-local ID, independent preview permission and an expiry where applicable. Unsupported readers omit previews. |
| `source.updates` | 1 | Optional chapter deltas. A missing cursor seeds a watermark before a full refresh. Later pages may upsert stable chapter keys. Omission never deletes a chapter. A stale or unsupported cursor falls back to the full catalog. |
| `source.preferences` | 1 | Offline [schema](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/preferences.rs) or `preference_schema`. Increment the schema version on changes, give renamed fields aliases, and never put secrets in saved preferences. |
| `source.discovery` | 1 | [Schema and typed actions](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/discovery.rs) or factory `discover`. Schema requests are offline. Use explicit actions, stable item keys and reliable mappings. |
| Multiple source identities | 1 | `templates::Variants` plus `export_source!(Package, dispatch_variants)`. Each `[[variants]]` metadata row has a distinct ID. Older readers cannot select an identity and must not install a default variant. |

The optional Rust discovery callback still receives `&discovery::Request`. Match `Request::Query(query)` and read fields as before. Code that constructs a discovery request directly should use `Request::Query(Box::new(query))`. The v1 JSON, `Query` fields, schema operation and ABI 1 novel calls are unchanged.

For a dedicated extractor, provide `manifest()` with `supports_latest: false` and call `omnira_source_sdk::extractor_catalog!();` inside `impl Source`. In `impl ExtendedSource`, start `capabilities()` with `templates::extractor::required()` and implement `content`. For approved network resolution add `RESOLVE` and implement `resolve`. Export with `export_extended_source!`. Both helpers are optional. Omit listing, filter, legacy media, supplied-page, metadata-provider, illustrated-catalog, discovery and update declarations. Older readers without the required role must reject activation. Never change an existing catalog's identity into a dedicated service.

An online playback catalog accepts up to four pages, 512 unique parts,
1,024 audio/video choices and 4 MiB of normalized descriptors total.
Repeat the original key, kind, title, language and all referenced collections
on each page. For an audio-only work use audio segments.
Use disjoint work keys when combining multiple resolver roles. A work can
advertise at most one online index. Require the feature when no static path
exists. An optional declaration needs an ordinary nonempty offline response
when `PLAYBACK_INDEX.supported()` is false. A listing action
does not authorize playback, downloads, extractor access or private requests.

For a deferred item, keep the work, part, segment and track keys stable. The ordinary asset request identifies the part and track. An extractor receives only a private opaque work key and its own cursor. A resolver returns the same `content::Page` shape as the offline operation. Never use a temporary URL as a key. An older host can still read direct eligible entries. If a capability is essential for correctness, require it along with its prerequisites.

The CLI version report lists `hostContracts`, the ID and version pairs understood by its embedded host. An older protocol 1 report may lack this field. Use the reviewed CLI release and its digest, never infer feature support from the ABI or assume the CLI can run every app operation.

The edition editor reads optional hints from the first offline `content` response for an unambiguous work URL. Supply `Work.title`, `titles`, `kind`, `language` and `external_ids` using `isbn`, `anilist`, `mal`, `tmdb` or `imdb`. Include the `tt` prefix for IMDb. A same-origin public `share_url` can suggest an alias when its path is also a declared stable work key. Never send tracking parameters or temporary links. The reader chooses each suggestion before saving.

For a range-capable endpoint use `host::request::Request::get(url).read_chunks(limit, consume)` under HTTP v2. Each callback receives a bounded byte slice. Keep the sink provisional until the call succeeds. The cap is 32 chunks of up to 256 KiB and no more than 8 MiB total. Smaller operation budgets still apply. Multi-chunk responses need a stable strong ETag. Redirects are off and the next request sends `If-Match`. For playback or full books, return descriptors and let the reader stream or import them.

For offline copies, use a stable segment and track key. A `document` track with `format` set to `epub`, `pdf` or `cbz` can offer an import up to 32 MiB. Set `download` only when the reader has permission to keep a local copy. The user must approve the download and any required origin access separately. An illustrated chapter can include ordered text and image segments. The current save path accepts up to 128 images, 16 deferred resolutions, 2 MiB of text and 48 MiB each of transferred and stored image data. Every selected image must permit downloads, including the resolved version. The reader rejects an incomplete copy.

Use [named feature constants](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/capabilities.rs) such as `CONTENT.optional()` and `PREFERENCES.required()` in `capabilities()`. The guest may probe `Feature::supported()` without requesting an origin. Feature support never grants access. Unsupported optional contracts are skipped. Unknown required versions stop activation. Updated extended exports with required declarations refuse hosts that lack negotiation. Earlier guests without that guard still need an explicit compatible host before distribution. Keep the last working package for rollback. There is no verified minimum app release for these drafts.

Use the SDK [template helpers](https://github.com/IReaderorg/Omnira/blob/d993f3ade94f4b9e38eb5d93d0c4318bceee9d79/engine/source_sdk/src/templates.rs) independently for HTML, REST, GraphQL, RSS, Atom, OPDS, manga, audio or video. They can be used without the HTML factory. Keep selectors and site rules in the source. Never automate a challenge or impersonate another client. Parse reader-approved page data through the ordinary parser without opening a second network request.

### Ending a filtered illustrated index

A reviewed `source.illustrated` v1 index can have a final provider window containing only unavailable chapters. On a continuation only, repeat the selected work key, kind, title and language. Return no parts, collections, alternate titles, aliases, share URL, external IDs or next cursor. Set only the following work metadata.

```json
{"omnira.illustrated":{"version":1,"values":{"catalog":"end"}}}
```

See [the MangaDex draft](sources/manga/multi/mangadex/src/illustrated.rs). Use this signal only after reaching the actual end within the existing request budget. Never turn a denied request, failed fetch, verification prompt, exhausted budget, empty initial page or missing chapter into success. The updated host retains the preceding nonempty index. Earlier hosts reject this optional response. Keep delivery and image approvals separate. Compatibility checks are pending.

## Maintain each source independently

1. **Draft.** Keep `draft = true` through preview. Exclude both stages from release indexes and bundles. Record the source ID, version, final WASM SHA-256, required grants, offline replay results and remaining blockers separately for each source.
2. **Preview.** In an isolated profile, use Omnira's local file installer with one reviewed `.wasm`. Compare its digest with the trusted record. Review the website origin, separate image or media destinations and each extractor's own grants. Stop on missing approvals, unmet dependencies or missing adult opt-in. Record the app version and each authorized live step from discovery through reading or playback and reopen. Keep failed and untested steps explicit.
3. **Stable.** Require maintainer review and the release checks below. Preserve the source ID and saved keys. Give changed bytes a higher integer version, including rebuilt SDK output. Never replace published bytes under the same ID and version. Keep each previous trusted package, digest and grants list. Exercise the update and rollback with saved progress, offline reopen and denied access before releasing that source independently.

On 28 December, Omnira `4885f61c` and sources `6cf97a27` passed all 60 offline cases on the original version 2 packages and on each of the raw and packaged rebuilds. Separate clean builds reproduced the new bytes. All five rebuilds differ from version 2. The update guard refused all five same-version replacements. Keep the originals until a separately reviewed version increase. Test Source and FreeWebNovel passed upgrade, reopen and rollback. The five historical catalog listings have no complete live Omnira journey recorded for their published bytes.

| Listing | Evidence and next step |
| --- | --- |
| Test Source | Synthetic install, read and reopen only. Use first to exercise local installation. |
| FreeWebNovel | Controlled guest responses only. Confirm live search, chapter order and reading. |
| Flame Comics | Historical endpoint checks. Review image origins and confirm ordered pages in the reader. |
| ManhwaZ | Historical endpoint checks. Require explicit adult opt-in and separate image approval before reading. |
| Internet Archive Movies | Catalog and metadata checks. Confirm item rights, approve each required redirect origin and exercise playback. |

## Package and migrate

For a planned upgrade, save the **previous trusted CLI's** `--version --json` output as UTF-8 before changing tools. With the new CLI, use the saved report on the proposed module.

```sh
omnira-source inspect PROPOSED.wasm --target-host previous-host.json
omnira-source inspect PROPOSED.wasm --target-host legacy
python tools/source.py inspect testsource --target-host legacy
```

The top-level result describes the local tool. `target` is a declaration comparison only. An ABI mismatch, unsupported required capability or missing variant selection returns a nonzero exit. `needsFallback` lists optional features to handle on that target. `legacy` models a single ABI 1 guest on an older reader without negotiation. An older version report without `hostContracts` cannot describe feature support. Run the actual older app and saved-library upgrade scenarios before distribution.

Compare a saved module with a proposed local build before replacing any installed source.

```sh
python tools/source.py compare testsource PREVIOUS.wasm
python tools/source.py compare testsource PREVIOUS.wasm --cases tools/cases/testsource.json
omnira-source compare PREVIOUS.wasm PROPOSED.wasm
omnira-source compare PREVIOUS.wasm PROPOSED.wasm --source ID --previous-source OLD_ID
```

Keep the previous module outside the build output. The helper builds only the proposed package. The direct command reads two compiled files and matches bundle variants by ID. Use `--source ID` for one selection and `--previous-source OLD_ID` only for an intentional identity comparison. A changed ID still needs explicit migration. The offline JSON describes host acceptance, skipped optional features, origin and size changes, setting keys, missing aliases and rollback risks. With `--cases FILE`, both modules receive identical synthetic responses. Use the proposed source ID in the fixture. Add `--case NAME` to isolate one workflow. The `replay` summary reports counts and categories of changes without printing response bodies. Changed behavior or unmet expectations cause a nonzero exit. The module release number alone does not count as a behavior change. Without cases, a zero exit means both contracts were accepted by this host. Neither mode certifies saved data, release signatures, granted access or behavior on older hosts.

`omnira-source package MODULE.wasm --out FILE` and `omnira-source validate MODULE.wasm` operate on a local artifact.

To declare formats, set `supported_types = ["anime", "series"]` in `source.toml` or in an individual `[[variants]]` row. Each row can list distinct values from `novel`, `manga`, `manhwa`, `manhua`, `movie`, `series`, `anime` and `audio`. The folder and other rows supply no defaults. The index uses `supportedTypes` only for declared rows. These labels grant no access.

For a local install use `python tools/source.py package SOURCE --out FILE.wasm`. An optional `--artifact` must point to an untagged build. Both the helper and repository builder append one reserved `omnira.types.v1` custom section to the final copy before hashing. It contains compact UTF-8 JSON mapping declared IDs to lists, up to 32 KiB. The section is omitted if every row is absent or novel-only. Raw Cargo files stay unchanged. Use `validate` on finished packages.

After caching the locked dependencies, build the entire local repository offline. Keep `publish = false` in the guest manifests. These commands set Cargo's offline mode for this build only.

- On macOS or Linux, run `CARGO_NET_OFFLINE=true python tools/build_repo.py --out-dir FOLDER --gzip`.
- In Windows PowerShell or Command Prompt, run `cmd.exe /d /c "set CARGO_NET_OFFLINE=true&& python tools/build_repo.py --out-dir FOLDER --gzip"`.

Validate the final optimized module against the generated index with `omnira-source validate MODULE.wasm --index INDEX.json --repo-url HTTPS_URL`. For a signed index add `--public-key KEY --signature FILE` and supply the trusted public key and detached signature separately. A local signature check has no installed profile's replay history. Repeat by ID for every variant. Compare decoded bytes, metadata, size, permissions and stable results. Repository signing and release are separate, explicit operations.

**Package requirements (provisional).** Omit `source.dependencies` for standalone guests. A guest that depends on another package declares this capability as required v1. Its offline `{"op":"dependencies","version":1}` operation returns `{"kind":"dependencies","version":1,"requirements":[...]}`. Older hosts without this capability must reject it.

Copy the ordered `requirements` array into `source.toml` using `[[requirements]]` for the main source and `[[variants.requirements]]` for the relevant variant. Each of the 1 to 16 rows needs an `id` and a positive `min_version`. The optional inclusive `max_version` must be at least the minimum. Versions are unsigned 32-bit integers. An optional `sha256` pins the exact module with 64 lowercase hex characters. IDs must be unique ignoring case and cannot refer to the declaring source.

The builder includes matching `dependencies` IDs in order. A release plan can supply the same array in head or archive metadata. Existing name-only lists remain valid for legacy packages. `inspect`, `docs` and `compare` show the guest declarations. With `--index FILE --repo-url HTTPS_URL`, `validate` and `package` require an exact match for each selected variant before accepting or writing the module. These offline checks neither establish availability nor install dependencies or grant permissions.

To prepare a signed index **without signing or publishing**, pass `--release-plan PLAN.toml` to the Python builder. The plan may set a strictly increasing positive `sequence` and future UTC Unix `expires_at` together. The canonical primary is `BASE_URL/index.json`. A `[head."SOURCE_ID"]` table can add `changelog`, `maintenance`, `dependencies`, `requirements`, `replacements` and up to six same-origin screenshot records with `url`, `sha256` and `size`. Under `[[archive]]`, provide an existing `id`, a local package `folder` relative to the plan, and a `channel` of `stable`, `beta` or `development`. Retain the immutable historical URLs separately. The builder reads metadata and leaves historical files in their original locations.

For the full repository, run `python tools/build_repo.py --split-catalog --out-dir NEW_DIRECTORY`. Choose an unused directory. The main group retains plugins, the original manga IDs and all other media. Additional manga packages stay together by language folder in the [three manga indexes](README.md). Keep group membership stable for updates. Assembly rejects missing or extra modules, cross-group dependencies and oversized indexes before exposing the staged directory.

In a split build, both root files (`index.json` and `index.min.json`) declare the same `source_indexes` array. Each entry gives the relative `path` to a child's `index.min.json`, its lowercase `sha256` digest and its `size` in bytes. Serve the compact files exactly as built, including their final newline. The builder checks the staged files again before the final rename. Child indexes and single-catalog builds omit this field and remain usable directly.

For larger local catalogs, keep each v1 index within 500 entries and 2 MiB. Count every variant and archived version. Use a separate output directory, HTTPS base URL and release plan per group. Put `packages = ["org.omnira.en.freewebnovel"]` at the top of a plan to select eligible primary IDs with all their variants. Keep dependencies in the same group. The builder validates IDs across groups, excludes drafts and omits unrelated plugins from a selection. Reuse the group for updates and keep the previous index for comparison. Give each new group a fresh output. No command here publishes a repository.

The signed contract uses a detached Ed25519 signature over the exact served primary bytes at `index.json.sig` as 128 lowercase hex characters. Mirrors serve those same bytes. Distribute the trusted public key separately. Reformatting the index changes the signed bytes. Never put signing keys in this repository. Leave the existing unsigned v1 path in place for readers without a trust policy.

A compatible update adds optional fields or features. If the meaning of an operation changes, keep the old decoder and introduce a new version. Do not reuse an old key for a new work, chapter, translation, edition or asset. Preserve old setting aliases and support both directions of rollback until every supported reader can migrate. Retire a version only after documenting the replacement, minimum compatible reader, fallback behavior, deprecation window and evidence on old and new guests.

Release acceptance remains open. It includes a clean single-checkout run on each supported tool platform, the independent SDK build, original and current versions of both guests on controlled responses, old and new hosts, malformed contracts, upgrade, offline reopen, rollback with saved data, packaged size and the applicable app and device gates.

## Optional playback services

[The CineStream preview](sources/video/multi/en/cinestream/src/routes.rs) uses ABI 1 and the existing public SDK. Declare `Feature::new("source.playback_services", 1).optional()` together with v1 preferences, playback index, playback links, content and resolve. The reader owns service review. An empty preference schema is sufficient. Never accept service grants from ordinary guest fields. Older hosts skip this optional capability. Gate display-only rows on `Feature::supported()`, and omit unavailable choices on older hosts.

During a reviewed index request, `host::settings::get("playback.service.1")` and channel 2 can supply display names. Use `Track::playback_server` with an opaque `svc.1.` or `svc.2.` handle followed by a content kind and public ID with dots between fields. For example, `svc.1.series.tt123.2.7` scopes both streams and subtitles to the one selected episode. A mapped anime episode can carry an exact second identity with `.alt.` only when supplied by the catalog. Do not put transport URLs in handles. Only a selected callback receives `playback.manifest` and the JSON list `playback.origins`. The first origin belongs to the reviewed manifest. Additional origins authorize media and captions only. Use anonymous HTTPS GET under the reviewed prefix for the manifest, advertised stream and optional subtitles. Return direct tracks through `templates::playback::load_links`. Keep download and cast disabled. See the [migration note](MIGRATIONS.md#cinestream-v487-worked-trace) for scope and pending evidence.

### Built-in resolver choices

For independent subtitle searches, declare `content::subtitles::FEATURE.optional()` alongside the service capability. After negotiation, use `subtitles::advertise` on each movie or episode with its reviewed service slot and matching public coordinates. Only the selected service receives the subtitle request. Use `subtitles::respond` for direct caption tracks without video. See [CineStream routing](sources/video/multi/en/cinestream/src/routes.rs) and the [offline subtitle cases](sources/video/multi/en/cinestream/subtitle-cases.json).

A source can also declare `Feature::new("source.playback_providers", 1).optional()` with the optional services contract above. [CineStream](sources/video/multi/en/cinestream/src/builtin.rs) uses this from SDK 0.1.3 without new ABI imports. Older hosts retain direct media and their existing optional service support. Omit these choices unless the host supports providers.

1. During the selected catalog lookup, create a deferred video track with `Track::playback_server("sample", "video", "Example", "builtin.sample.movie.tt123")`. Add work metadata `omnira.playback.provider.sample` version 1. Its values contain only `origin` (an exact public HTTPS origin without a trailing slash) and optionally `title` (a public catalog name up to 256 UTF-8 bytes). Never use a private search string or a credential.
2. The host binds the index, installation, profile and server to the selection. Require `host::settings::get("playback.provider")` to match the key during `load_links`. Only that lookup can receive `playback.title`. Make at most two anonymous GETs to the approved site. Redirects, arbitrary headers and browser access are unavailable. Scoped context and service exchange require explicit contracts below.
3. Return a single video segment in a single part, with up to 64 direct video and subtitle tracks combined. Use public HTTPS on the default port. Direct results have no cursors, nested extractors, downloads, casting or extra metadata. The player authorizes a selected destination separately. Handle unavailable, restricted or ambiguous results without trying another server behind the reader’s back.

### Optional provider contracts

These additive v1 features use existing ABI 1 imports. Probe before emitting each corresponding descriptor. On a host without support, keep ordinary tracks, explicit extractor IDs and display-only entries as applicable. Never downgrade a protected request to anonymous access.

| Capability | Scope |
| --- | --- |
| `host.extractor_routing` | With content v1, use `extract/host/media.example.org/item42` to select an installed extractor. Use an opaque key only. A declared dependency confines selection. The exact approved primary origin takes priority, then the dedicated extractor role. Equal ranks are rejected. One audio or video handoff can continue a chain of up to four steps. Each online step needs its own review. Expiry and media rights only narrow. Account services cannot forward private keys. |
| `host.extractor_choices` | Requires `host.extractor_routing` v1. Return one part, no cursor, at most 16 `extract/…` tracks and 64 total tracks. Use stable unique keys for each edition, server and opaque asset. Keep the single-handoff shape for older hosts. |
| `host.playback_context` | With playback providers, attach `omnira.playback.context.<provider>` metadata at index time. Optional values are `accept` (json or html), `language`, `referrer` (same-origin) and `cookies` (temporary). A referrer requires a real prior response. A temporary cookie jar needs active approval. The player reevaluates each redirect and keeps this context off other origins. |
| `host.playback_exchange` | Also require HTTP v2 and write capability. Use `omnira.playback.exchange.<provider>` with `bootstrap`, `field` and `submit`. A separate write grant permits the [bounded service exchange](templates/discovery_aurora/src/playback.rs). Only the host holds the short-lived token. No cookies, redirects, account credentials or arbitrary request headers. |
| `host.json_projection` | On an anonymous v1 HTTPS GET, [select JSON fields](templates/europe_video/src/lib.rs) before guest decoding. Request up to 16 dot paths of at most eight components. Arrays preserve order and `*` matches one object key. Disable redirects and cookies. Only the next request consumes the mask. The response limit and cache stay unchanged. Older hosts get the same anonymous request without a mask. |

[SDK 0.1.3](https://crates.io/crates/omnira_source_sdk/0.1.3) ships the helper APIs with the existing ABI 1 imports. Pin `omnira_source_sdk = "=0.1.3"` in a standalone crate or inherit the workspace pin. Keep the lockfile and probe optional capabilities at runtime.
