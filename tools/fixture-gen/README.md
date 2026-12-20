# fixture-gen

Produces the reference bytes in `tests/fixtures/` by encoding the values from
`tests/cases/mod.rs` with the real **bincode 1.3.3**. The test suite of
`bincode1-compat` then checks that it writes and reads exactly those bytes.

## Why this crate is isolated

`bincode` is unmaintained (RUSTSEC-2025-0141) and `bincode1-compat` exists to
replace it, so the main crate bans it in `deny.toml` and must not have it
anywhere in its dependency graph, dev-dependencies included.

Byte-for-byte compatibility can only be proven against the real thing, though.
This tool is therefore kept apart:

- it is its own workspace root (an empty `[workspace]` table) with its own
  `Cargo.lock`, so it never appears in the main crate's graph or lockfile;
- it is `publish = false` and excluded from the published package;
- **`cargo deny` is intentionally not run here**: it would report the very
  advisory this project is about. The tool runs only on a developer machine,
  only on values defined in this repository, and never on untrusted input.

CI does not build or run this crate. The fixtures it produced are committed.

## Usage

```sh
cd tools/fixture-gen
cargo run                    # write fixtures for new cases
cargo run -- differential    # compare both decoders on corrupted inputs
```

Without arguments the tool writes a `.bin` file for every case that does not
have one yet. **It never overwrites an existing fixture.** If the bytes of an
existing case would change it reports an error and exits with a failure: the
committed fixtures are the ground truth for data that already exists in the
wild, and a changed fixture means a case definition was edited, not that the
format moved.

`differential` corrupts every fixture 20 000 times and decodes each input with
both bincode 1.3.3 and `bincode1-compat`. Both must reject it, or both must
accept it with equal values. Inputs that `bincode1-compat` rejects with
`ZeroSizedLimitExceeded` are skipped: that is the one documented difference,
and bincode would loop on them.
