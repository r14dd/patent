# Next

State as of 2026-11-28.

## In flight
- `main` is at 1afd4a8. v0.15.0 is the latest release (crates.io + GitHub binaries). No open PRs or issues.
- v0.15.0 shipped two features that have not been run end to end on a release install:
  - the 24 h per-source result cache (`src/cache.rs`, `--no-cache`): check that a repeat `patent "<idea>" --fast --json` is near-instant and writes `~/Library/Caches/patent/results/<version>/`.
  - `--markdown` report output (`src/bin/patent/markdown.rs`, PR #151). Known nits left: the idea in the H1 isn't whitespace-collapsed, `*`/`_`/backticks in cells still render as emphasis or code, `--markdown --print-prompt` silently ignores `--markdown`, and `popularity` duplicates `tui.rs`'s k/M formatting.
- Next: run both end to end on an arm64 machine.
- The `wip/pipeline-timeout` branch is an old WIP from the 0.7.1 era; `main` already has a per-source timeout (`SOURCE_TIMEOUT`, test `hanging_source_times_out`) and `src/bin/patent/pipeline.rs`.

## Gotchas
- `ort-sys` has no x86_64-apple-darwin prebuilt, so on the Intel Mac link Homebrew's: `P=$(brew --prefix onnxruntime)/lib; export ORT_LIB_PATH=$P ORT_LIB_LOCATION=$P ORT_PREFER_DYNAMIC_LINK=1`, then build, test and clippy as usual.
- Before a push or release run `cargo fmt --all --check`, then `cargo clean -p patent && cargo clippy --all-targets -- -D warnings`, then `cargo test`. CI tracks `@stable` with `-D warnings`, and a cached local clippy hides new lints; `clean -p` matches a fresh runner.
- Probe a source API with curl before writing its adapter, and add a `tests/live.rs` entry in the same commit. Wiremock tests only prove your own fixture.
- crates.io versions are permanent: ship fixes as new versions, never move a pushed tag.
