# Omnira source SDK

Implement a source or extractor in Rust and build for `wasm32-unknown-unknown`.
The app owns network access, parsing utilities, storage and media playback.
The guest exports ABI 1. This checkout is a development package. A registry
release is pending, and publishing is disabled.

Inside the source workspace depend on `nextreader_source_sdk.workspace = true`
under `[dependencies]`. For a separate local project use the SDK directory as
a Cargo path dependency. No Flutter checkout or native host build is needed.

* Implement `Source` directly and use `export_source!` for a novel.
* Add `ExtendedSource` and use `export_extended_source!` for versioned
  content, illustrated reading, playback or extraction. Declare every required
  capability. A declaration never grants network access.
* Keep work, collection, part, segment and track keys stable. Use
  `content::Track::file`, `deferred` or `extracted` for direct, lazy or
  delegated access. Playback rights are explicit on each track.
* `simple` and `templates` are optional. A direct implementation can use any
  individual builder, replace it, or call it before customizing the result.

Read the [source author guide](https://github.com/IReaderorg/nextreader-sources/blob/main/AUTHORING.md)
for permissions, host requirements, offline development and package layout.
Use only a trusted, version-compatible CLI for host execution.
