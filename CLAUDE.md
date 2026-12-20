# bincode1-compat

A standalone serde implementation of the bincode 1.x wire format: exactly what
`bincode::serialize` / `bincode::deserialize` of bincode 1.3.3 do. It exists so
that projects can drop the unmaintained `bincode` crate without touching data
that is already stored or in flight.

## The invariant

**Byte-for-byte compatibility with bincode 1.3.3.** Any change to the bytes
written or to the set of inputs accepted is forbidden. The ground truth is
`tests/fixtures/`, produced by the real bincode 1.3.3.

- Never regenerate, edit or delete an existing fixture without the owner's
  explicit consent. Adding fixtures for new cases is fine (skill `fixtures`).
- The one accepted difference is the zero-sized element limit (README,
  "Zero-sized elements"). Do not add others.

## Hard rules

- No `unsafe`.
- No panics on any input: no `unwrap`/`expect`/`panic!`, no unchecked indexing
  or slicing, no arithmetic that can overflow. This holds for tests too.
- Never silence a lint: no `#[allow]`, no `#[expect]`, no `_` prefix just for
  quiet, no weakening of `[lints]` in `Cargo.toml` or of `deny.toml`. If a
  lint is in the way, stop and ask.
- No new runtime dependencies: `serde` is the only one. Dev-dependencies need
  a reason and must pass `cargo deny check`.
- The public API is `serialize`, `deserialize`, `Error`. Propose additions
  before writing them.
- All repository text is in English.

## Checks

Run all of them before calling anything done (skill `check`); the goal is zero
errors and zero warnings:

```sh
cargo fmt --check
cargo clippy --all-targets --locked
cargo test --locked
cargo doc --no-deps --locked
cargo deny check
cargo +1.85 check --locked
```

`cargo doc` denies warnings through `.cargo/config.toml`.

## Git

- Commit and push only when the owner asks.
- Conventional Commits, in English (`feat:`, `fix:`, `test:`, `docs:`, `ci:`,
  `chore:`).
- No assistant signatures: no `Co-Authored-By`, no "Generated with" lines.
- Never force-push.

## tools/fixture-gen

Isolated on purpose: its own workspace and `Cargo.lock`, `publish = false`,
excluded from the package. It is the only place allowed to depend on `bincode`,
and `cargo deny` is intentionally not run there. Never add it to the main
crate's dependencies or to a workspace. Details:
`tools/fixture-gen/README.md`.
