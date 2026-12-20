# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-20

### Added

- `serialize` and `deserialize`, byte-for-byte compatible with
  `bincode::serialize` and `bincode::deserialize` of bincode 1.3.3.
- `Error` with distinct variants for every kind of malformed input.
- Hardened decoding: no panics, no allocation by unchecked length prefixes,
  and a limit of 2^24 zero-sized sequence elements per call.
- 88 reference fixtures produced by bincode 1.3.3 and tests against them.
