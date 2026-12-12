# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.1.0] - Initial release

### Added

- Add combatants with manual initiative or dice expressions (`d20+3`, `2d6-1`).
- Automatic turn-order sorting with stable tie-breaking by insertion order.
- `next` and `prev` commands with a round counter and current-actor marker.
- Timed conditions that count down each round and expire automatically.
- Hit point tracking with `damage` and `heal`, clamped to valid ranges.
- Save and load encounters as TOML files.
- Encounter file format documentation in `docs/encounter-format.md`.
