---
name: fixtures
description: Add a new reference fixture (bytes produced by the real bincode 1.3.3) for a new type or value via tools/fixture-gen. Use when test coverage of the format needs to grow. Existing fixtures must never be regenerated.
---

# Adding a fixture

`tests/fixtures/*.bin` are bytes written by the real bincode 1.3.3. They are
the ground truth for the format, and they stand in for data that already
exists on devices and in transit.

## Why existing fixtures are never overwritten

If a committed fixture changes, the tests stop proving compatibility with the
data that is already out there: they would prove compatibility with whatever
was regenerated. A fixture can only "change" because someone edited its case
definition, so the fix is always to restore the definition, never to
regenerate. Changing or deleting a fixture requires the owner's explicit
consent.

`fixture-gen` enforces this: it only creates missing files, and exits with an
error if an existing one would differ.

## Steps

1. Make sure the tree is clean for fixtures first:
   `git status --short tests/fixtures tests/cases`.
2. Add a case at the right place in `for_each_case` in
   `tests/cases/mod.rs`:

   ```rust
   visitor.case("my_new_case", &MyValue { .. });
   ```

   - The name is the file name; it must be unique, `snake_case`.
   - The type needs `Serialize + DeserializeOwned + PartialEq + Debug`.
   - The bytes must be deterministic: no `HashMap`/`HashSet` with more than
     one entry, no platform-dependent values (`usize::MAX`), no current time.
   - Floats that may be NaN go through `F32Bits`/`F64Bits`.
   - Do not touch existing cases, not even to reorder fields.
   - This file is also compiled by the tests under the strict lints: no
     `unwrap`, no indexing, no arithmetic operators.
3. If the type comes from a crate the generator does not have yet, add that
   crate to `tools/fixture-gen/Cargo.toml` **and** to `[dev-dependencies]` of
   the main crate, then run `cargo deny check` in the root.
4. Generate:

   ```sh
   cd tools/fixture-gen && cargo run
   ```

   Expected: `created   my_new_case.bin`, then
   `1 created, N unchanged, 0 failed`. Any `failed` means an existing case was
   altered: undo that.
5. Verify that only new files appeared:

   ```sh
   git status --short tests/fixtures
   ```

   Every line must start with `??` (or `A`). A line starting with ` M`, `M`
   or `D` is a changed or deleted fixture: stop, restore it with the owner's
   agreement, and find out what altered the case.
6. Run the differential check and the full suite:

   ```sh
   cd tools/fixture-gen && cargo run --release -- differential
   ```

   then the `check` skill from the root. `compat` must pass without any change
   to `src/`. If it fails, the implementation has a real incompatibility:
   report it, do not adjust the fixture.

`cargo deny` is intentionally not run inside `tools/fixture-gen`; see its
README.
