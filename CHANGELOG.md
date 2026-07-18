# Changelog

## [0.2.0.0] - 2026-07-18

### Added

- Learn how independent proof-of-work nodes temporarily disagree and converge through a five-minute guided lesson.
- Compare a bank-managed ledger with decentralized agreement using responsive, accessible visualizations and comprehension checks.
- Serve a deterministic lesson scenario through a versioned API with typed block, transaction, Merkle-root, and difficulty validation.

### Fixed

- Reject blocks whose transaction bodies, stored transaction IDs, or Merkle roots have been tampered with.
- Preserve leading zero bits when evaluating proof-of-work difficulty.

### Changed

- Run desktop and mobile Playwright journeys in CI, retain browser failure artifacts, and enforce scoped Rust coverage for changed consensus modules.

## OxChain 0.1.3 (2022-01-04)

### Added

- Added `Hashable` trait.
    - Implemented for `Block` and `Transaction`.
- Added a new `application` module.
- Added a new test case for `find_merkle_root` function.

### Removed

- Removed `calculate_hash` function in `Block`.

## OxChain 0.1.2 (2022-12-29)

### Changed

- Structs moved into their own files.

## OxChain 0.1.1 (2022-12-28)

### Added

- Added `Mempool` to `Blockchain` struct.
- Added `Merkle Root` to the block header.
- Added `Wallet` and `Transaction` structs.
- Added `rustfmt.toml` file the project.
- Added this changelog to track and document changes in the project.

### Changed

- Removed useless `data`, instead add `Transaction` in `Block` struct.
