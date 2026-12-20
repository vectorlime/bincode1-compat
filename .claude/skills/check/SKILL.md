---
name: check
description: Run the full verification suite of bincode1-compat, the same set as CI (fmt, clippy, tests, docs, cargo-deny, MSRV build). Use before reporting work as done, before a commit, and before a release.
---

# Full check

Run every step from the repository root, in this order, even if an earlier one
fails: the report must cover all of them. The goal is **zero errors and zero
warnings**. Report the actual output, never "should pass".

| # | Command | What it proves |
|---|---------|----------------|
| 1 | `cargo fmt --check` | formatting |
| 2 | `cargo clippy --all-targets --locked` | lints, on tests too |
| 3 | `cargo test --locked` | fixtures, properties, malformed input, robustness, heap bound |
| 4 | `cargo doc --no-deps --locked` | docs build without warnings |
| 5 | `cargo deny check` | advisories, bans, licenses, sources |
| 6 | `cargo +1.85 check --locked` | the library builds on the MSRV |

Step 4 denies warnings through `.cargo/config.toml`. Step 6 needs
`rustup toolchain install 1.85 --profile minimal` once.

## When a step fails

1. **fmt** — run `cargo fmt`, look at the diff, rerun.
2. **clippy** — fix the code. Never add `#[allow]`/`#[expect]`, never prefix
   with `_` for quiet, never relax `[lints]` in `Cargo.toml`. The usual fixes:
   `checked_*`/`saturating_*` instead of operators, `.get()` instead of
   indexing, `?` with a `Result`-returning test instead of `unwrap`. If a lint
   really cannot be satisfied, stop and ask the owner.
3. **test**
   - `compat` fails: the bytes diverged from bincode 1.3.3. The fixtures are
     right and the code is wrong. Never touch `tests/fixtures/` to make it
     pass.
   - `malformed`, `robustness` fail: a panic or a wrong error on bad input.
     For a proptest failure keep the minimal input it prints and turn it into
     a named test in `tests/malformed.rs` along with the fix.
   - `alloc_bound` fails or aborts with "memory allocation failed": something
     allocates by an unchecked length. Look at `size_hint` and at every
     allocation in `src/de.rs`.
4. **doc** — fix the broken link or the missing docs; `missing_docs` is
   denied.
5. **deny**
   - advisory: update the dependency. Adding to `ignore` needs the owner's
     consent and a written reason.
   - license or duplicate version: do not widen `deny.toml` on your own;
     report what entered the tree and why.
   - `bincode` banned: something pulled it into the main crate. It may live
     only in `tools/fixture-gen`.
6. **MSRV** — a newer language or std feature slipped into `src/`. Replace it;
   raising `rust-version` is the owner's decision.

## Report

For each step: the command, pass or fail, and for a failure the relevant
output. State plainly what was not run and why.
