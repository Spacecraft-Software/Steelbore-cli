<!--
SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
SPDX-License-Identifier: CC-BY-SA-4.0
-->

# Changelog

All notable changes to this project are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Deprecations
are announced here, in the interface control document and at run time
(Standard §26.3).

## [Unreleased]

### Added

- Repository foundation: licences and REUSE coverage, the posture files
  (README, NOTICE, CONTRIBUTING, SECURITY), `AGENTS.md` with the requirement
  list (SBC-SRS-001 to SBC-SRS-099, draft) and `CLAUDE.md`.
- Cargo workspace with the `steelbore` binary and the `steelbore-core`
  library. The binary answers `--version` and `--help` only.
- Nix flake with the package, a development shell and the toolchain pin.
- CI: formatting, Clippy, tests, docs, the MSRV build, `cargo audit`,
  `cargo deny`, REUSE, the Nix build and a CR-byte gate.

### Fixed

- The SKILL.md description check now measures a description that spans
  blank lines; it lives in `scripts/` so contributors can run it.
- `--version` takes the maintainer from the workspace manifest and the
  tool name from the binary's package name, instead of retyping them.
- Requirements: a truthy `CI` selects machine output (SBC-SRS-003); an
  accepted rebuild offer runs the rebuild, and `--rebuild` skips the offer
  (SBC-SRS-047, SBC-SRS-049); Bravais ships registry entries for every
  fronted tool (SBC-SRS-068).
- NOTICE and SECURITY describe running programs and the MCP server as
  planned, not current.
