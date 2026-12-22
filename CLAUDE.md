# Working on Solstice

A sidebar-first Chromium browser in Rust: CEF renders pages off screen, wgpu composes them with an
interface drawn entirely by us. Runs on macOS and Linux. No account, no telemetry.

Read `CONTEXT.md` for vocabulary, `docs/architecture.md` for structure, `docs/design.md` for looks.

## Rules

- **Dependencies point to the domain.** `domain` ← `application` ← `views`; adapters (`engine`,
  `storage`, `platform`, `render`) implement ports; only `apps/solstice` knows everyone.
  `cargo xtask architecture` enforces it.
- **No hidden inputs.** `domain` and `application` never read a clock, the environment, a file or
  randomness. Time and ids are passed in.
- **Test first.** Write the failing test, then the code. A test states one behaviour in its name,
  goes through the public API, and would fail if the behaviour broke. No sleeps, no network, no
  shared state, no assertions on private details. Use `proptest` for invariants.
- **Expected failures are `Result`s** with a `thiserror` enum. Panics are bugs. No `unwrap`,
  `expect` or `panic!` outside tests.
- `unsafe` only in `engine` and `platform`, each block with a `// SAFETY:` comment.
- Comments say *why*. Names say *what*. Files stay under 400 lines, functions under 80.
- User-visible text goes through the catalogue in `views` (English and French), never inline.
- No new dependency without a reason written in the pull request.

## Before pushing

    cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    cargo xtask architecture

`CEF_PATH` may point to an unpacked CEF distribution; otherwise the build downloads it.
