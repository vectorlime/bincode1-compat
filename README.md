# bincode1-compat

A standalone implementation of the **bincode 1.x wire format** on top of
[serde](https://serde.rs): it reads and writes exactly the bytes of
`bincode::serialize` and `bincode::deserialize` from bincode 1.3.3.

## Why

The `bincode` crate is unmaintained
([RUSTSEC-2025-0141](https://rustsec.org/advisories/RUSTSEC-2025-0141.html)),
but data in its format does not go away: state files on deployed devices,
messages between services that cannot all be upgraded at once. This crate lets
you drop the dependency without touching the data.

- **Byte-for-byte compatible.** Verified against 88 fixtures produced by the
  real bincode 1.3.3, in both directions.
- **Hardened against corrupted input.** No panics, no allocation by unchecked
  lengths, no `unsafe` (forbidden by the crate's lints).
- **Small.** One dependency: `serde`.

## Usage

```toml
[dependencies]
bincode1-compat = "0.1"
serde = { version = "1", features = ["derive"] }
```

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct State {
    version: u16,
    name: String,
    samples: Vec<u32>,
}

fn main() -> Result<(), bincode1_compat::Error> {
    let state = State {
        version: 2,
        name: "probe".to_owned(),
        samples: vec![1, 2, 3],
    };

    let bytes = bincode1_compat::serialize(&state)?;
    let restored: State = bincode1_compat::deserialize(&bytes)?;
    assert_eq!(restored, state);
    Ok(())
}
```

Migrating is a search and replace: `bincode::serialize` →
`bincode1_compat::serialize`, `bincode::deserialize` →
`bincode1_compat::deserialize`. The error type is different (see below).

The whole public API is `serialize`, `deserialize` and `Error`.

## Compatibility

### What is reproduced

The two top-level functions of bincode 1.3.3, `bincode::serialize` and
`bincode::deserialize`, which use these settings:

| Setting         | Value                                   |
|-----------------|-----------------------------------------|
| Integer encoding | fixed width                            |
| Byte order      | little-endian                           |
| Size limit      | none                                    |
| Trailing bytes  | allowed when reading                    |

The encoding:

| Type | Bytes |
|------|-------|
| `bool` | one byte, `0` or `1` |
| `u8`…`u128`, `i8`…`i128` | fixed width, little-endian |
| `usize`, `isize` | as `u64`, `i64` |
| `f32`, `f64` | IEEE 754 bits, little-endian |
| `char` | UTF-8, 1 to 4 bytes, no length prefix |
| string, byte slice | `u64` length, then the bytes |
| `Option` | one tag byte `0` or `1`, then the value if `1` |
| unit, unit struct | nothing |
| newtype struct | the inner value |
| sequence, map | `u64` length, then the elements (key, value pairs for a map) |
| tuple, array, tuple struct, struct | the fields back to back |
| enum | `u32` variant index, then the variant content |

`is_human_readable()` is `false` in both directions, so third-party types
choose their compact form, exactly as with bincode (`uuid::Uuid` is 16 raw
bytes behind a length prefix, `IpAddr` is an enum of octet tuples, and so on).

Deserializing from a slice can borrow: `&str` and `&[u8]` point into the input.

### What is not reproduced

- `bincode::options()` / `DefaultOptions` **without** `with_fixint_encoding()`.
  Beware: in bincode 1.3.3 these default to *varint* encoding and reject
  trailing bytes, unlike the top-level functions. Data written that way is a
  different format and is not supported.
- Big-endian or native-endian byte order, size limits, `reject_trailing_bytes`.
- Reading from `std::io::Read` and writing to `std::io::Write`
  (`deserialize_from`, `serialize_into`), `serialized_size`,
  `deserialize_in_place`.
- bincode 2.x, which is a different format by default.
- `no_std`.

### Differences from bincode 1.3.3

No difference in bytes was found: all 88 fixtures match in both directions, and
1.76 million corrupted inputs were accepted or rejected identically by both
implementations (see `tools/fixture-gen`, `differential` mode).

There are three intentional differences in behavior:

1. **Zero-sized sequence elements are limited** — see the next section. This
   is the only case where valid bincode data is rejected.
2. **The error type is this crate's own `Error`**, not `bincode::Error`. Its
   variants do not map one to one. For example, a `char` cut off by the end of
   the input is `UnexpectedEof` here and `InvalidCharEncoding` in bincode.
3. **Lengths are checked earlier.** A string or byte-slice length larger than
   the rest of the input is rejected before allocating; the outcome (an error)
   is the same.

## Behavior on malformed input

`deserialize` never panics. Every problem is an `Error`:

| Variant | Meaning |
|---------|---------|
| `UnexpectedEof` | the input ended early, or a length prefix exceeds what is left |
| `InvalidBool(u8)` | a `bool` byte other than `0` or `1` |
| `InvalidChar` | a `char` that is not valid UTF-8 |
| `InvalidUtf8(Utf8Error)` | a string that is not valid UTF-8 |
| `InvalidOptionTag(u8)` | an `Option` tag other than `0` or `1` |
| `LengthOverflow(u64)` | a length that does not fit in `usize` (32-bit targets) |
| `Unsupported(&str)` | `deserialize_any`, `deserialize_ignored_any`, `deserialize_identifier`; serializing a sequence or map of unknown length |
| `ZeroSizedLimitExceeded` | more than 2^24 zero-sized elements in one call |
| `Message(String)` | an error raised by serde or by a `Serialize`/`Deserialize` impl (unknown enum variant, `NonZero` zero, …) |

Memory:

- A string or byte-slice length is compared with the remaining input **before**
  any allocation.
- For sequences and maps `size_hint` never exceeds the number of input bytes
  left. Every element with a non-empty encoding takes at least one byte, so a
  visitor that pre-allocates by the hint cannot be made to reserve more
  elements than the input could hold.

### Zero-sized elements

An element such as `()`, a unit struct or `[u8; 0]` is encoded as nothing. A
`Vec<()>` is therefore just its `u64` length, and nothing ties that length to
the size of the input: eight corrupted bytes can announce 2^60 elements, and a
decoder that believes them loops for years. bincode 1.3.3 does.

This crate keeps one budget per `deserialize` call: **16 777 216 (2^24)**
sequence elements or map entries that consumed zero bytes, counted across all
sequences and maps in the value (so nesting cannot multiply it). One more and
the call fails with `Error::ZeroSizedLimitExceeded`.

- Elements that occupy at least one byte are not counted and not limited.
- Tuples, arrays and structs are not affected: their length comes from the
  type, not from the input.
- Serialization is not limited; the bytes written are always identical to
  bincode's.
- The cost: a *valid* message holding more than 2^24 zero-sized elements in
  its sequences and maps is rejected, although bincode would read it. Such a
  message carries no information beyond a count, so real data is not expected
  to hit the limit.

## Testing

```sh
cargo test
```

- `tests/compat.rs` — every fixture in `tests/fixtures/`:
  `serialize(value) == fixture` and `deserialize(fixture) == value`.
- `tests/roundtrip.rs` — property tests (proptest) on arbitrary values.
- `tests/malformed.rs` — every fixture truncated at every position, invalid
  tags, garbage lengths, invalid UTF-8, the zero-sized limit: the right
  `Error` variant each time.
- `tests/robustness.rs` — randomized robustness, see below.
- `tests/alloc_bound.rs` — a counting allocator checks that decoding corrupted
  input keeps peak heap usage bounded.

### Randomized robustness testing (instead of a fuzzer)

There is no `cargo-fuzz` target: it requires a nightly toolchain, and this
project builds on stable only. `tests/robustness.rs` takes its place. It feeds
`deserialize` arbitrary bytes, garbage length prefixes and corrupted copies of
every fixture, for a range of types, and requires that nothing panics.

It runs with the rest of the suite (256 cases per property and per fixture by
default). For a long session raise the number of cases:

```sh
PROPTEST_CASES=20000 cargo test --release --test robustness
```

That run takes about three minutes on a current laptop, and the time grows
linearly with the number of cases. The zero-sized element limit itself is
covered by deterministic tests in `tests/malformed.rs`.

Unlike a coverage-guided fuzzer it does not steer inputs by code coverage; it
compensates by starting from the fixtures, which already sit on every branch
of the format.

### Fixtures

The fixtures are produced by the real bincode 1.3.3 in `tools/fixture-gen`, an
isolated crate that is not part of this package or its dependency graph. See
[`tools/fixture-gen/README.md`](tools/fixture-gen/README.md).

## Minimum supported Rust version

Rust **1.85**, the first release with edition 2024. Building the tests needs a
newer compiler, as required by the dev-dependencies.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this crate by you, as defined in the Apache-2.0 license, shall
be dual licensed as above, without any additional terms or conditions.
