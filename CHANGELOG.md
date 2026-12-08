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
- CLI Standard plumbing (PLAN M1): every §3 global flag; the §5 output-mode
  cascade with presence-based agent detection and a truthy `CI`; the §6
  envelope in `json`, `jsonl`, `yaml` and `csv`, with `--fields` and
  `--print0` (NUL after each record, or after the whole document for
  `json` and `yaml`); the §4 exit codes and a structured error with a
  `hint` on stderr; `[ERROR]`/`[WARN]`/`[OK]`/`[INFO]` tags, uncoloured
  under `--no-color` or `NO_COLOR` unless `FORCE_COLOR` is set (which wins,
  as the Standard orders); `--accessible` and `SPACECRAFT_A11Y`; the
  plumbing for `steelbore-<name>` links, which all exit 3 until the
  registry maps them (PLAN M2). `--format explore` falls back to JSON with
  a warning until a command has an explorer view.
- `--version` reports the tool, version, maintainer and project URL as
  data in every format; the JSON envelope's metadata repeats the
  attribution.
- Command registry (PLAN M2): drop-in manifests under
  `steelbore/commands.d/*.toml` on `XDG_DATA_DIRS`, format version 1 with a
  published JSON Schema (`schemas/command-manifest.schema.json`); a broken
  manifest is a `MANIFEST_SKIPPED` warning and the rest still load.
- `steelbore command list [--all]`, `steelbore command get <name>` (with
  the tool's own `describe --json` when it has one), `steelbore schema
  [<path>]` and `steelbore describe`. Tools that describe themselves
  (`describes = true`, a promise that their `describe` and `schema` are
  side-effect free) are asked concurrently, eight at a time, each with a
  5 s deadline that also covers the end of its output and a 1 MiB answer
  cap. Manifest text with a control character is rejected, so human mode
  never prints an escape sequence from a manifest. `commands` and
  `explain` are human-mode aliases.
- CI: formatting, Clippy, tests, docs, the MSRV build, `cargo audit`,
  `cargo deny`, REUSE, the Nix build and a CR-byte gate.
- Shell completion (PLAN P-025): `steelbore completion bash|zsh|fish|nushell`
  prints a script that asks the hidden `steelbore __complete` for its
  candidates at each Tab, so every registry command completes, drop-ins
  installed later included, with flag values and multi-word names.
  `completion ion` fails with `FEATURE_UNAVAILABLE`: Ion's completer has no
  hook for one command's words, which the amended SBC-SRS-027 allows.
  `completion` and the hidden `__complete` join steelbore's reserved first
  words: a drop-in manifest named `completion …` is now skipped with a
  warning, so rename any such manifest and update what refers to it.
  Completion also offers short flags, values written as `--format=json`,
  and the flags of a hidden spelling already typed (`commands --all`). A
  bare script still names a broken manifest on stderr; `--fields` asks for
  the enveloped result, and a script stdout cannot take is reported.

### Fixed

- Errors raised before the flags are parsed honour `--no-color` and
  `--color never`; `--format --json` no longer hides `--json`; output flags
  after an unknown command name still shape its error; `error.command`
  names the `steelbore-<name>` link that was run.
- `--fields` with an unknown name fails at a terminal as it does through a
  pipe, and a CSV header follows the order `--fields` gives.
- A result that cannot be written to stdout, including at the final flush,
  exits 1 with a structured error on stderr instead of silently.
- `FORCE_COLOR` is presence-based again, as the CLI Standard requires: any
  non-empty value, `0` included, forces colour and beats `NO_COLOR`.
- The SKILL.md description check counts leading blank lines.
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
- Requirements: SBC-SRS-027 covers Ion once its shell offers per-command
  completion. Until then, the `completion` command planned in PLAN P-025
  is to answer `steelbore completion ion` with `FEATURE_UNAVAILABLE`.
- Registry: a FIFO or other non-regular file in `commands.d/` is passed
  over instead of blocking the load; a drop-in whose name begins with one
  of steelbore's own words (`command`, `schema`, `describe` and the hidden
  `commands` and `explain`) is skipped with a warning, since it could never
  be reached.
- A tool asked to describe itself runs in its own process group, and a
  missed deadline stops the whole group, so a background process it left
  behind no longer outlives the probe. On Linux the tool stays unreaped
  until then, so the signal can never reach a group that reused its ID.
- `schema` lists the global flags each builtin accepts and gives a
  required list its `minItems`; `steelbore command --help` shows examples.
- A closed pipe found while JSON is being written ends the run quietly,
  like any other closed pipe; the `--fields` recovery hint keeps a quoted
  argument as one word.
- Human-mode output shows control characters from manifests and tools
  escaped rather than passing them to the terminal.
- The manifest JSON Schema rejects a control character in `exec[0]` and in
  a summary or owner that has other text.
