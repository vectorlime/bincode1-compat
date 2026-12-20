---
name: release
description: Prepare a release of bincode1-compat - changelog, version bump, full check, package contents, tag. Use when the owner asks to cut a version. Tagging and pushing happen only after the owner confirms.
---

# Release

The version is `X.Y.Z` below. Nothing here is pushed or tagged without the
owner's explicit confirmation in the current conversation.

## Choosing the version

- A change to the bytes written or to the inputs accepted is not a release
  matter at all: it is forbidden (see `CLAUDE.md`).
- New public API: minor. Fixes, docs, tests, dependency updates: patch.
- Raising `rust-version` is the owner's decision and at least a minor bump.

## Steps

1. **Changelog.** In `CHANGELOG.md` move the entries from `[Unreleased]` into
   a new `## [X.Y.Z] - YYYY-MM-DD` section (Keep a Changelog headings: Added,
   Changed, Fixed, Removed). Leave an empty `[Unreleased]` on top. Check with
   `git log` since the previous tag that nothing is missing.
2. **Version.** Set `version = "X.Y.Z"` in `Cargo.toml`, then run
   `cargo check` so that `Cargo.lock` follows. Update the version in the
   README install snippet if the minor or major changed.
3. **Check.** Run the `check` skill. All six steps must pass with zero
   warnings.
4. **Fixtures are intact.** `git diff --stat <previous tag> -- tests/fixtures`
   must show additions only.
5. **Package contents.**

   ```sh
   cargo package --list
   ```

   Must contain `src/`, `tests/` (with `tests/fixtures/`), `README.md`,
   `CHANGELOG.md`, both license files, `Cargo.toml`, `Cargo.lock`.
   Must **not** contain anything under `tools/`, `.github/`, `.claude/`,
   nor `CLAUDE.md`. Then `cargo package` to make sure the packaged
   crate builds.
6. **Show the owner**: the changelog section, `git status`, `git diff --stat`,
   the results of steps 3 to 5. Ask for confirmation to commit, tag and push.
7. **Only after confirmation:**

   ```sh
   git add <the changed files, by name>
   git commit -m "chore(release): vX.Y.Z"
   git tag -a vX.Y.Z -m "vX.Y.Z"
   git push origin main
   git push origin vX.Y.Z
   ```

   No assistant signatures in the commit or the tag. Never force-push, never
   move an existing tag.
8. `cargo publish` is run by the owner, or on their explicit request.
