# Omnira Sources

Read [README.md](README.md) and check Git status before editing. Preserve unrelated work. Do not add sources, publish packages, push commits or change release automation without explicit user authorization.

## Source development contract

- Before investigating an extension, read the [shared migration reference](MIGRATIONS.md). Recheck only changed assumptions or missing evidence. Update that same reference with the exact upstream app and extension revisions, relative paths and entry points, end-to-end calls, Omnira equivalents, observed outcome, blocker and concrete reason to revisit. Keep private URLs, tokens, identifiers tied to people, raw responses and machine paths out.
- When a migration exposes a missing capability, record the concrete limitation in that reference. Inspect the current host, SDK and optional factories before changing a guest. Prefer a backward-compatible shared fix when the limitation recurs. Keep provider-specific rules in the guest. Preserve explicit permissions, isolation and existing source behavior. Record the decision, outcome, safe fallback and the evidence needed to revisit any unresolved case.
- Source authors must be able to build and test from a single clone of `Omnira-sources` with the Rust toolchain, the WASM target and a compatible prebuilt CLI. Never require an app checkout, Flutter, a sibling path, a Git submodule or building the native host locally.
- Omnira owns the public guest SDK in `engine/source_sdk` and the production host and CLI. Omnira-sources pins the SDK by exact crates.io version. Update workspace and standalone pins and locks together. Never maintain a second copy.
- The standalone CLI distribution is a target until a verified release exists. Use the same Rust operations and limits as the app. A source-side wrapper may select a crate, build WASM and call the CLI on PATH. It must not reimplement runtime or validation logic. Pin the tested CLI version and artifact digest per platform for CI. Reject missing or incompatible tools with actionable setup instructions. Never silently download or run an unverified binary.
- Preserve ABI 1, source IDs, keys, grants and existing behavior. Keep the factory optional. Every default must be independently replaceable and direct SDK implementations must remain supported. Keep heavy dependencies in the host. Never treat a manifest or fixture as permission to access a network origin.
- Verify affected changes with both existing compiled guests, Test Source and FreeWebNovel, using deterministic offline fixtures. Exercise direct SDK builds separately. Check packaged bytes, manifest metadata, permissions and size. For compatibility changes also check upgrade, reopen and rollback with saved data. Never claim CLI parity for untested operations.
- Default automated tests to offline. Require explicit opt-in for live traffic. Keep secrets, cookies, personal data and raw response bodies out of diagnostics and committed fixtures. Use synthetic data. Never automate challenge solving or impersonation.

## Repository checks

**Test sources through the CLI first.** Reproduce failures on the exact compiled WASM using a targeted offline case and a redacted trace. Cover catalog, search, details, chapters or episodes, pages, resolver choices, qualities, captions and denials as applicable. Keep a regression case and rerun it after the fix. Avoid launching Flutter or a browser for each parser or resolver edit.

From this checkout use `python tools/source.py test <source> --case <name> --trace` or `python tools/source.py watch <source> --case <name> --trace` with the compatible prebuilt CLI. Authoring and offline tests must work without an app checkout. Keep installed-source testing in a separate app profile.

Use the real app for UI or player behavior, gaps the CLI cannot reproduce and required end-to-end checks. Use the matching package on the Windows-backed loopback server in a disposable profile where available. Confirm actual page rendering or advancing playback before claiming success. Record the failing step, safe error code and recheck result. Keep live traffic opt-in, honor verification pauses and retain every batch, platform and release gate.

- Keep native runtime dependencies out of the guest workspace. Use the existing Cargo lock and release profile. Keep selectors, source-specific parsing and configuration in their existing owners.
- Start with a failing behavior test. Run affected tests while iterating. Before a milestone run locked workspace tests, formatting, strict Clippy, WASM builds and packaging tests. Check the final optimized modules, not just native unit tests.
- Until a standalone CLI is available, report unavailable runtime checks explicitly. Never mark them passed because the guest compiled. A clean single-clone CI job with no app checkout is the acceptance test for standalone tooling.
