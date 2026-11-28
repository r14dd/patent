# Next

State as of 2026-11-28.

## In flight
- `main` is at c8c9812. v0.14.5 is the latest release. No open PRs or issues.
- `CHANGELOG.md` `[Unreleased]` has one entry: the 24 h per-source result cache (`src/cache.rs`, `--no-cache`). Not tagged, and not yet run end to end: check that a repeat `patent "<idea>" --fast --json` is near-instant and writes `~/Library/Caches/patent/results/<version>/`.
- 0.14.4 (no prebuilt binaries) should be yanked: `cargo login`, then `cargo yank --version 0.14.4 patent`.
- Next feature: `--markdown` output.
- The `wip/pipeline-timeout` branch is an old WIP from the 0.7.1 era; `main` already has a per-source timeout (`SOURCE_TIMEOUT`, test `hanging_source_times_out`) and `src/bin/patent/pipeline.rs`.

## Gotchas
- The Intel Mac can't build patent: `ort-sys` has no x86_64-apple-darwin prebuilt. CI is the only verifier there, and `cargo fmt --all --check` the only local check.
- Before a push or release run `cargo fmt --all --check`, then `cargo clean -p patent && cargo clippy --all-targets -- -D warnings`, then `cargo test`. CI tracks `@stable` with `-D warnings`, and a cached local clippy hides new lints; `clean -p` matches a fresh runner.
- Probe a source API with curl before writing its adapter, and add a `tests/live.rs` entry in the same commit. Wiremock tests only prove your own fixture.
- crates.io versions are permanent: ship fixes as new versions, never move a pushed tag.
