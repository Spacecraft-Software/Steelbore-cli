<!--
SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
SPDX-License-Identifier: CC-BY-SA-4.0
-->

# AGENTS.md — Steelbore CLI

This file is the only agent context file (Standard §5.7); there is no
`CLAUDE.md`. New project knowledge goes here.

## Project identity

`steelbore` is one front door to Steelbore OS: it lists, explains and runs the
OS's own commands and the Spacecraft Software tools on every Steelbore OS
flavor. It has two tiers. `steelbore` holds the verbs that mean the same on
every flavor and fronts the external Spacecraft tools; each flavor's own
binary (`bravais` on Steelbore OS Bravais) implements the verbs whose
mechanism is flavor-specific, and `steelbore` passes those through. The
flavor comes from `VARIANT_ID` in `/etc/os-release`.

Status: pre-release. M0 (repository foundation) is in progress; the binary
answers only `--version` and `--help`.

**Assurance: Category C** (Standard §19), no subsystem raised. The MCP
server's `command_run` never executes a privileged command (SBC-SRS-062),
which is what keeps it out of Category A. Adding a network listener, a
credential path, a privileged operation or a destructive default re-opens the
category in the same change (§19.2). Tailoring is in the README's Compliance
section.

## Build, test, lint

Enter the pinned toolchain first: `nix develop`. `flake.lock` pins rustc; CI
installs the same version by number (`RUST_TOOLCHAIN` in
`.github/workflows/ci.yml`, bumped together with `flake.lock`). The MSRV is
`rust-version` in `Cargo.toml`, checked by CI's `msrv` job.

- Build: `cargo build --locked`
- Test: `cargo test --workspace --locked`
- Lint: `cargo clippy --workspace --all-targets --locked -- -D warnings`
- Format: `cargo fmt --all --check`
- Docs: `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`
- Supply chain: `cargo audit` and `cargo deny check`
- Licensing: `reuse lint`
- Package and flake: `nix flake check` and `nix build`
- Nix formatting: `nix fmt -- --check flake.nix packaging/default.nix`
- Skill description cap: `python3 scripts/check-skill-description.py`
- Smoke test: `nix build && ./result/bin/steelbore --version`
- MSRV: `rustup run 1.88.0 cargo test --workspace --locked`, outside the
  dev shell and off NixOS (see `CONTRIBUTING.md`)

CI runs every one of these on each pull request, plus a CR-byte gate
(`.github/workflows/text-file-format.yml`, Standard §6.5).

## Layout

| Path | Role |
|---|---|
| `crates/steelbore` | The binary: the clap tree, global flags included (`cli.rs`); the registry commands `command list`, `command get`, `schema` and `describe` (`registry_cmd.rs`), whose builtin entries are read off the clap tree; shell completion (`complete.rs`, scripts in `completions/`), where every script asks the hidden `__complete` for its candidates; dispatch (`main.rs`) |
| `crates/steelbore-core` | Everything the binary decides, testable without a process: `env` (the captured environment), `mode` (output-mode cascade, colour, accessible mode, severity floor), `envelope` (the §6 envelope and every `--format`), `error` and `exit` (structured errors, exit codes), `diagnostic` (severity tags), `multicall` (`steelbore-<name>` links), `time`, `manifest` (the command manifest format), `registry` (loading drop-ins from `XDG_DATA_DIRS`), `probe` (asking an external tool for `describe`/`schema`), `text` (`printable`: control characters escaped in human output). Flavor detection joins it in M4 |
| `schemas/command-manifest.schema.json` | The published JSON Schema of the command manifest (SBC-SRS-022); a test keeps it equal to `Manifest` |
| `crates/steelbore/tests/fixtures` | A fixture registry and a stand-in external tool for the integration tests |
| `packaging/default.nix` | The Nix package; the flake builds it. `guix.scm` and `PKGBUILD` join it before v0.1 (Standard §5.5) |
| `flake.nix` | Package, dev shell, checks; the toolchain pin |
| `deny.toml`, `clippy.toml` | Supply-chain policy and test-only lint relaxations |

The PRD and the plan are not in this repository. They are mirrored in
`Spacecraft-Software/Docs` under `steelbore-cli/prd/` and
`steelbore-cli/plan/`. Plan items are `P-nnn`; tick one in the change that
completes it.

## Architectural invariants

- The generic tier names no flavor in code. Everything flavor-specific comes
  from the flavor manifest and runs in the flavor's binary.
- `steelbore` adds nothing to a provider's or an external tool's output and
  passes its exit code through unchanged.
- Commands come from the registry (`steelbore/commands.d/*.toml` on
  `XDG_DATA_DIRS`). A new external tool is a manifest, never a code change.
  `steelbore`'s own commands win over a drop-in of the same name; between
  drop-ins, the directory listed first wins.
- The builtin commands' names, summaries, examples and `schema` parameters
  are read off the clap tree. Never restate them by hand: change the
  doc comment or `after_help!` examples in `cli.rs` instead.
- The manifest format is versioned (`schema = 1`). Adding or changing a
  field means changing `Manifest`, the published JSON Schema and the
  CHANGELOG together; an incompatible change bumps `MANIFEST_SCHEMA`.
- Serial by design: a command is one exec. The one concurrent path is
  `schema` and `describe` aggregation, which queries independent external
  processes in parallel (Standard §3.2).
- The argv[0] session-helper path loads neither the registry nor the palette
  data it does not need; it has a 10 ms budget (SBC-SRS-073).
- The project identity comes from the manifests and is never retyped: the
  version, maintainer and URL from the workspace manifest through
  `steelbore-core`, and the tool name from the binary's package name, which
  the binary passes to `steelbore-core` wherever core reports it (an
  `argv[0]` provider such as `bravais` reports its own name the same way).
- Every crate carries the overflow-check canary test (Standard §3.2.2).
- Every decision reads the environment through `steelbore_core::Environment`,
  captured once in `main`; nothing below `main` calls `std::env::var` or
  `isatty`, so tests drive each decision without touching the process.
- stdout carries the result and nothing else. Every diagnostic and error goes
  to stderr through `Diagnostic` or `AppError`, which pick the line format
  from the resolved `Output`.

## Forbidden patterns

- `unwrap()`, `expect()` or `panic!` outside tests (denied workspace-wide;
  inside tests a helper takes `#[expect(clippy::expect_used, reason = …)]`).
- `unsafe` anywhere (forbidden workspace-wide).
- An optimisation level, `debug-assertions=off` or `overflow-checks=off` in
  `RUSTFLAGS`, CI or `.cargo/config.toml`. Optimisation lives in
  `[profile.release]` only (Standard §3.2.2).
- A `rust-toolchain.toml` or a rustup pin: the flake is the pin.
- Assuming Nix, `/nix/store`, systemd or sudo in the generic tier
  (SBC-SRS-037).
- Local time in any output. Timestamps are ISO 8601 UTC with `Z`.
- Executing a `privileged` command from the MCP server, or a `mutates` command
  without `--dry-run` and without `confirm: true`.
- Committing `PRD.md`, `PLAN.md` or `TODO.md`; they are gitignored on
  purpose.
- Pushing to `main` directly. Use branch, signed commits (SSH, Verified), pull
  request, squash merge. Never `git commit -s` in place of a signature.

## Requirements

Category C keeps its requirement set here (Standard §20.1). Each requirement
traces to a need in the README (`SBC-NEED-nnn`) or to a clause of a standard.
Identifiers are permanent and never reused; a withdrawn requirement keeps its
row and is marked `withdrawn`. Change a requirement's text in its own pull
request, never as a side effect of code work.

All rows are `draft` until gate G1 (§19.4) baselines the set. Mark evidence
with `Verifies: SBC-SRS-nnn` on the test or check that proves a requirement;
until G1 those tags are the record of what is proved. From G1 on, move a
requirement's status to `verified` in the pull request that lands its
evidence.

**Legend.** Priority: **M** mandatory, **E** expected (Standard §20.3).
Verification (§21.1): **T** test, **A** analysis, **I** inspection, **D**
demonstration. In Source, `NEED-nnn` is the README's `SBC-NEED-nnn` and "CLI
Std" is the Spacecraft Software CLI Standard v1.1.0.

**Reference machine** for every time budget (§22.4): an Intel Core i7-8665U
laptop running Steelbore OS Bravais, measured cold (first run after the page
cache is dropped) with `hyperfine`.

### Core

| ID | Requirement | Rationale | Source | Pri | Ver | Status |
|---|---|---|---|---|---|---|
| SBC-SRS-001 | The `steelbore` binary shall accept every global flag that CLI Std §3 defines, with the name, argument and effect that section gives it. | Agents and scripts rely on the same flags across every Spacecraft CLI. | NEED-003; CLI Std §3 | M | T | draft |
| SBC-SRS-002 | The `steelbore` binary shall choose its output mode by the detection cascade of CLI Std §5. | One rule lets a caller predict the format without passing a flag. | NEED-003; CLI Std §5 | M | T | draft |
| SBC-SRS-003 | When no format flag is given and `AI_AGENT` or `AGENT` is set to a non-empty value, or `CI` is set to a value other than empty, `false` or `0`, the `steelbore` binary shall write machine output with no colour and no prompt. | Real harnesses set descriptive values, so detection cannot depend on the value. | NEED-003; CLI Std §5 | M | T | draft |
| SBC-SRS-004 | When `--json` is given, each data-returning command shall write its result as one JSON document in the CLI Std §6 envelope. | One envelope lets a caller parse every command the same way. | NEED-003; CLI Std §6 | M | T | draft |
| SBC-SRS-005 | The `steelbore` binary shall write only payload data to stdout. | Diagnostics on stdout break every pipeline that parses it. | NEED-003; CLI Std §1 | M | T | draft |
| SBC-SRS-006 | The `steelbore` binary shall write every timestamp it emits as ISO 8601 UTC with the `Z` suffix. | A local or offset time is ambiguous to a machine reader. | Standard §14; CLI Std §1 | M | T | draft |
| SBC-SRS-007 | The `steelbore` binary shall write its output as UTF-8 without a byte-order mark. | A BOM corrupts the first field for every POSIX tool that reads it. | CLI Std §1 | M | T | draft |
| SBC-SRS-008 | The `steelbore` binary shall exit with the code that the CLI Std §4 map assigns to the failure. | Agents branch on the exit code, not on message text. | NEED-003; CLI Std §4 | M | T | draft |
| SBC-SRS-009 | When it exits non-zero in machine mode, the `steelbore` binary shall write a structured error object to stderr whose `hint` field holds a command the caller can run next. | A hint turns a failure into a next step without a human. | NEED-003; CLI Std §4 | M | T | draft |
| SBC-SRS-010 | `steelbore schema` shall emit a JSON Schema entry for every builtin, provider and external command in the registry. | An agent builds its tool definitions from this one output. | NEED-001; NEED-003 | M | T | draft |
| SBC-SRS-011 | `steelbore describe` shall list every builtin, provider and external command in the registry. | One manifest of the whole surface replaces reading each tool's help. | NEED-001; NEED-003 | M | T | draft |
| SBC-SRS-012 | The help text of each subcommand shall contain at least two examples, at least one of which uses `--json`. | Examples are the quickest way for a person or an agent to learn a command. | CLI Std §3 | E | T | draft |
| SBC-SRS-013 | `steelbore --version` shall print the maintainer line and the project URL. | Every project output carries its attribution. | Standard §15.2; CLI Std §3 | M | T | draft |
| SBC-SRS-014 | When accessible mode is on, the `steelbore` binary shall write linear output with no cursor movement and no animation. | A screen reader reads a stream, not a redrawn screen. | NEED-006; Standard §18.2 | M | T | draft |
| SBC-SRS-015 | The `steelbore` binary shall state every status it reports in text as well as in colour. | Colour alone is lost without colour vision, under `NO_COLOR` and to a screen reader. | NEED-006; Standard §18.2.1 | M | T | draft |
| SBC-SRS-016 | When `NO_COLOR` is set to a non-empty value, the `steelbore` binary shall write no ANSI colour sequence. | `NO_COLOR` is the user's standing instruction. | NEED-006; CLI Std §5 | M | T | draft |
| SBC-SRS-017 | When invoked through a link named `steelbore-<name>` that the registry maps to a subcommand, the `steelbore` binary shall behave as that subcommand. | Existing names stay valid while one binary replaces many scripts. | NEED-004 | M | T | draft |

### Registry and discovery

| ID | Requirement | Rationale | Source | Pri | Ver | Status |
|---|---|---|---|---|---|---|
| SBC-SRS-018 | The `steelbore` binary shall read command manifests from `steelbore/commands.d/*.toml` in every directory listed in `XDG_DATA_DIRS`. | Each package adds its commands by dropping in a file, with no central list to edit. | NEED-001 | M | T | draft |
| SBC-SRS-019 | When two manifests declare the same command name, the `steelbore` binary shall use the one from the directory listed first in `XDG_DATA_DIRS`. | Without a precedence rule one name could mean different things on different runs. | NEED-001; XDG Base Directory Specification | M | T | draft |
| SBC-SRS-020 | When a manifest cannot be parsed or fails validation, the `steelbore` binary shall report a warning naming the file and continue with the remaining manifests. | One broken package cannot be allowed to disable every other command. | NEED-001; Standard §3.1 | M | T | draft |
| SBC-SRS-021 | Each command manifest shall carry an integer `schema` field giving its format version. | A versioned format can change without breaking older entries. | Standard §23.3 | M | T | draft |
| SBC-SRS-022 | The interface control document shall specify the command manifest format together with a committed JSON Schema of it. | Packagers write manifests against a published contract. | Standard §23.2 | E | I | draft |
| SBC-SRS-023 | `steelbore command list` shall group commands as core, flavor, tool and game. | The group tells the user where a command comes from. | NEED-001 | M | T | draft |
| SBC-SRS-024 | `steelbore command list` shall omit internal commands unless `--all` is given. | Internal helpers would bury the commands people use. | NEED-001 | M | T | draft |
| SBC-SRS-025 | `steelbore command get <name>` shall report the command's summary, kind, owner, source manifest and examples. | This is the one place a user learns what a command is and where it came from. | NEED-001 | M | T | draft |
| SBC-SRS-026 | When `command get` names an external tool that answers `describe --json`, `steelbore command get` shall include that tool's own description. | The tool knows its own surface better than any copy of it. | NEED-001 | E | T | draft |
| SBC-SRS-027 | The `steelbore` binary shall generate shell completions for Nushell, Bash, Fish and Zsh, and for Ion once Ion offers per-command completion; until then `steelbore completion ion` shall fail with `FEATURE_UNAVAILABLE`. | These are the shells Steelbore OS users run. Ion's completer offers only command names and paths, so no script can complete `steelbore`'s words in it. | NEED-001; Standard §7 | E | T | draft |
| SBC-SRS-028 | Generated completions shall include every command in the registry. | Completions that miss drop-in commands hide them. | NEED-001 | E | T | draft |

### Flavors

| ID | Requirement | Rationale | Source | Pri | Ver | Status |
|---|---|---|---|---|---|---|
| SBC-SRS-029 | The `steelbore` binary shall identify the flavor from the `VARIANT_ID` field of `/etc/os-release`. | `os-release` is the one record every flavor ships. | NEED-002 | M | T | draft |
| SBC-SRS-030 | The `steelbore` binary shall read the flavor binary's name and its provided verbs from `steelbore/flavors/<VARIANT_ID>.toml`. | The generic tier names no flavor in its code. | NEED-002 | M | T | draft |
| SBC-SRS-031 | When a provider verb is invoked, the `steelbore` binary shall execute `<flavor-binary> <noun> <verb> <args>` with the global flags passed through. | The flavor binary does the work; `steelbore` only routes it. | NEED-002 | M | T | draft |
| SBC-SRS-032 | The `steelbore` binary shall return a provider's stdout, stderr and exit code unchanged. | The provider is the authority on its own result. | NEED-002; CLI Std §4 | M | T | draft |
| SBC-SRS-033 | When the active flavor does not provide an invoked verb, the `steelbore` binary shall fail with a structured error that names the flavor and the verb. | The user learns the verb exists but not on this flavor. | NEED-002; CLI Std §4 | M | T | draft |
| SBC-SRS-034 | When `/etc/os-release` has no `VARIANT_ID`, or no flavor manifest matches it, the `steelbore` binary shall continue to serve builtin and external commands. | Losing the flavor degrades the tool instead of disabling it. | NEED-002; Standard §3.1 | M | T | draft |
| SBC-SRS-035 | This repository shall ship a provider conformance suite that runs against a provider binary named on its command line. | Every flavor proves its provider against the same tests. | NEED-002 | M | T | draft |
| SBC-SRS-036 | The Bravais provider shall pass the provider conformance suite. | Bravais is the first flavor and the MVP's target. | NEED-002 | M | T | draft |
| SBC-SRS-037 | The `steelbore` binary shall run on a system that has no Nix store, no systemd and no sudo. | The generic tier also serves the planned Guix and Arch flavors. | NEED-002 | M | D | draft |

### External tools

| ID | Requirement | Rationale | Source | Pri | Ver | Status |
|---|---|---|---|---|---|---|
| SBC-SRS-038 | When invoked as `steelbore <tool> <args>` for a registered external tool, the `steelbore` binary shall execute `<tool> <args>` with the arguments, stdin, stdout and stderr passed through unchanged. | Each tool keeps its own interface. | NEED-001 | M | T | draft |
| SBC-SRS-039 | The `steelbore` binary shall exit with the external tool's exit code. | Callers branch on the tool's own codes. | NEED-001; CLI Std §4 | M | T | draft |
| SBC-SRS-040 | Release v0.1.0 shall register `vacuum` as an external tool. | It is one of the Spacecraft tools in daily use. | NEED-001 | M | D | draft |
| SBC-SRS-075 | Release v0.1.0 shall register `mcpctl` as an external tool. | It is one of the Spacecraft tools in daily use. | NEED-001 | M | D | draft |
| SBC-SRS-076 | Release v0.1.0 shall register `gitway` as an external tool. | It is one of the Spacecraft tools in daily use. | NEED-001 | M | D | draft |
| SBC-SRS-077 | Release v0.1.0 shall register `pathfinder`, with the alias `mjq`, as an external tool. | It is one of the Spacecraft tools in daily use. | NEED-001 | M | D | draft |
| SBC-SRS-078 | Release v0.1.0 shall register `escapepod` as an external tool. | It is one of the Spacecraft tools in daily use. | NEED-001 | M | D | draft |
| SBC-SRS-079 | Release v0.1.0 shall register `gantry` as an external tool. | It is one of the Spacecraft tools in daily use. | NEED-001 | M | D | draft |
| SBC-SRS-080 | Release v0.1.0 shall register `engram` as an external tool. | It is one of the Spacecraft tools in daily use. | NEED-001 | M | D | draft |
| SBC-SRS-041 | When a registered external tool is not on `PATH`, the `steelbore` binary shall exit with code 127 and a hint naming how the active flavor installs the tool. | POSIX reserves 127 for a missing command. | NEED-001; CLI Std §4 | M | T | draft |

### Generic commands

| ID | Requirement | Rationale | Source | Pri | Ver | Status |
|---|---|---|---|---|---|---|
| SBC-SRS-042 | `steelbore theme list` shall list every palette in the `steelbore.toml` that the OS installs. | The OS's copy is the palette family this machine renders. | NEED-001; Standard §11.4 | E | T | draft |
| SBC-SRS-043 | When no `steelbore.toml` is installed, `steelbore theme list` shall read the copy embedded at build time. | The theme commands keep working on a system with no palette package. | NEED-002; Standard §3.1 | E | T | draft |
| SBC-SRS-081 | When no `steelbore.toml` is installed, `steelbore theme get` shall read the copy embedded at build time. | The theme commands keep working on a system with no palette package. | NEED-002; Standard §3.1 | E | T | draft |
| SBC-SRS-044 | In human mode, `steelbore theme get <slug>` shall render a swatch for each role token of the palette. | A swatch shows what a slug looks like before switching to it. | NEED-001 | E | T | draft |
| SBC-SRS-045 | `steelbore theme now <slug>` shall write the slug as the `active` key of the per-user declaration file of Standard §11.6.4. | A per-user switch needs no rebuild and no privilege. | Standard §11.6.4 | E | T | draft |
| SBC-SRS-046 | `steelbore theme now --clear` shall remove the per-user declaration file. | The user can return to the system-wide theme. | Standard §11.6.4 | E | T | draft |
| SBC-SRS-047 | On Bravais, `theme set <slug>` shall rewrite `theme.nix` and exit without rebuilding, unless `--rebuild` is given (SBC-SRS-050) or the user accepts the offer of SBC-SRS-049. | A rebuild takes minutes and stays the user's decision (maintainer decision, 2026-12-04). | NEED-002 | E | T | draft |
| SBC-SRS-048 | After `theme set` rewrites the theme, the provider shall print a suggestion to rebuild. | The change has no effect until the next rebuild. | NEED-002 | E | T | draft |
| SBC-SRS-049 | When stdin and stdout are terminals, no agent is detected and `--rebuild` is not given, `theme set` shall offer to run the rebuild, and shall run it if the user accepts. | A person at a terminal can accept in one key. | NEED-002 | E | T | draft |
| SBC-SRS-050 | When `--rebuild` is given, `theme set` shall run the rebuild without asking. | Scripts and agents need a non-interactive path. | NEED-003 | E | T | draft |
| SBC-SRS-051 | When an agent is detected, or stdin or stdout is not a terminal, `theme set` shall not prompt. | A prompt would hang an agent or a script. | NEED-003; CLI Std §5 | M | T | draft |
| SBC-SRS-052 | `steelbore caffeine enable` shall inhibit idle blanking and locking in Niri, LeftWM, Plasma, COSMIC and GNOME sessions. | These are the sessions Bravais ships. | NEED-004 | E | D | draft |
| SBC-SRS-053 | `steelbore caffeine` shall keep its state in the runtime state file that `steelbore-caffeine` uses. | The bars read that file to draw the indicator. | NEED-004 | E | T | draft |
| SBC-SRS-096 | `steelbore caffeine disable` shall end the idle inhibition that `caffeine enable` started. | It is the other half of today's toggle. | NEED-004 | E | D | draft |
| SBC-SRS-097 | `steelbore caffeine toggle` shall enable caffeine when it is off and disable it when it is on. | Keybindings bind the toggle today. | NEED-004 | E | T | draft |
| SBC-SRS-098 | `steelbore caffeine get` shall report whether caffeine is on. | Bars poll the state to draw the indicator. | NEED-004 | E | T | draft |
| SBC-SRS-054 | `steelbore game list` shall list every registry entry of kind `game`. | The flavor's packaging decides which games exist. | NEED-001 | E | T | draft |
| SBC-SRS-055 | `steelbore game play <name>` shall launch the game that the registry entry names. | One verb replaces the `play-*` launchers. | NEED-001; NEED-004 | E | T | draft |
| SBC-SRS-056 | `steelbore version` shall report the OS name, flavor, release and codename that the flavor manifest's `[version]` table names. | The flavor, not `steelbore`, knows its own release. | NEED-001; NEED-002 | E | T | draft |
| SBC-SRS-057 | In human mode, `steelbore version` shall show the Steelbore banner. | It replaces the banner command that prints it today. | NEED-004 | E | T | draft |
| SBC-SRS-058 | `steelbore shell suggest` shall produce the output that `bravais-cli suggest` produces for the same input. | Callers of `bravais-cli` move without a change in behaviour. | NEED-004 | E | T | draft |
| SBC-SRS-082 | `steelbore shell rewrite` shall produce the output that `bravais-cli rewrite` produces for the same input. | Callers of `bravais-cli` move without a change in behaviour. | NEED-004 | E | T | draft |
| SBC-SRS-083 | `steelbore shell reference` shall produce the output that `bravais-cli reference` produces for the same input. | Callers of `bravais-cli` move without a change in behaviour. | NEED-004 | E | T | draft |
| SBC-SRS-084 | `steelbore shell env` shall produce the output that `bravais-cli env` produces for the same input. | Callers of `bravais-cli` move without a change in behaviour. | NEED-004 | E | T | draft |
| SBC-SRS-059 | The command mapping table behind `steelbore shell` shall have one source, shared with the `spacecraft-cli-preference` skill. | Two copies of one table drift apart. | NEED-001 | E | I | draft |

### MCP

| ID | Requirement | Rationale | Source | Pri | Ver | Status |
|---|---|---|---|---|---|---|
| SBC-SRS-060 | `steelbore mcp` shall serve the Model Context Protocol over stdio with the tools `command_list`, `command_get` and `command_run`. | Three generic tools cover every command without one tool per command. | NEED-003; CLI Std §2 | M | T | draft |
| SBC-SRS-061 | `command_list` shall return command names and summaries without per-command input schemas. | Lazy schemas keep an agent's context small. | NEED-003; CLI Std §2 | M | T | draft |
| SBC-SRS-062 | `command_run` shall refuse every command whose manifest marks it `privileged`. | Privilege stays behind the privilege helper's own prompt, which keeps this surface out of Category A. | NEED-003; Standard §19.1 | M | T | draft |
| SBC-SRS-063 | `command_run` shall run a command whose manifest marks it `mutates` without `--dry-run` only when the call carries `confirm: true`. | An agent states its intent before it changes state. | NEED-003 | M | T | draft |
| SBC-SRS-064 | When a `mutates` command that accepts `--dry-run` is called without `confirm: true`, `command_run` shall run it with `--dry-run`. | The agent sees what would change instead of a bare refusal. | NEED-003; CLI Std §2 | M | T | draft |
| SBC-SRS-099 | When a `mutates` command that does not accept `--dry-run` is called without `confirm: true`, `command_run` shall refuse it with a hint to repeat the call with `confirm: true`. | The agent learns how to proceed instead of guessing. | NEED-003; CLI Std §4 | M | T | draft |
| SBC-SRS-065 | When invoked as `bravais-cli mcp`, the `steelbore` binary shall serve the MCP tool `env` that `bravais-cli mcp` serves today. | MCP hosts registered against `bravais-cli` keep working until re-registered. | NEED-004 | E | T | draft |
| SBC-SRS-085 | When invoked as `bravais-cli mcp`, the `steelbore` binary shall serve the MCP tool `reference` that `bravais-cli mcp` serves today. | MCP hosts registered against `bravais-cli` keep working until re-registered. | NEED-004 | E | T | draft |
| SBC-SRS-086 | When invoked as `bravais-cli mcp`, the `steelbore` binary shall serve the MCP tool `rewrite` that `bravais-cli mcp` serves today. | MCP hosts registered against `bravais-cli` keep working until re-registered. | NEED-004 | E | T | draft |

### Bravais integration

| ID | Requirement | Rationale | Source | Pri | Ver | Status |
|---|---|---|---|---|---|---|
| SBC-SRS-066 | Bravais shall install `steelbore` system-wide from this repository's flake. | Bravais is the MVP's target system. | NEED-001 | M | D | draft |
| SBC-SRS-067 | Bravais shall ship a registry entry for each of its own commands. | Its commands become discoverable through `command list`. | NEED-001 | M | I | draft |
| SBC-SRS-068 | Bravais shall ship a registry entry for each external tool named in SBC-SRS-040 and SBC-SRS-075 to SBC-SRS-080. | The tools are fronted where they are installed. | NEED-001 | M | I | draft |
| SBC-SRS-069 | Each shell that Bravais manages shall provide `theme`, `app` and `skills-*` aliases that call `steelbore` or `bravais`. | The short names stay available in every shell, not only Nushell. | NEED-004 | E | T | draft |
| SBC-SRS-070 | Bravais shall contain no Nushell-only `theme`, `app` or `skills-*` function once the aliases of SBC-SRS-069 exist. | Two implementations of one command drift apart. | NEED-004 | E | I | draft |
| SBC-SRS-071 | Bravais keybindings and bars shall reach session commands through argv[0] links that keep today's names. | Nothing the user has bound or configured changes. | NEED-004 | E | D | draft |

### Session helpers and budgets

| ID | Requirement | Rationale | Source | Pri | Ver | Status |
|---|---|---|---|---|---|---|
| SBC-SRS-072 | The `steelbore` binary shall provide the Bluetooth session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-087 | The `steelbore` binary shall provide the Wi-Fi session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-088 | The `steelbore` binary shall provide the airplane-mode session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-089 | The `steelbore` binary shall provide the layout session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-090 | The `steelbore` binary shall provide the OSD session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-091 | The `steelbore` binary shall provide the keyboard-light session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-092 | The `steelbore` binary shall provide the keyring-check session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-093 | The `steelbore` binary shall provide the keyring-unlock session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-094 | The `steelbore` binary shall provide the X idle session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-095 | The `steelbore` binary shall provide the su guard session helper as a hidden subcommand reached by the helper's existing `steelbore-*` name. | One Rust binary replaces a set of shell scripts. | NEED-004 | E | T | draft |
| SBC-SRS-073 | Each session-helper invocation shall complete within 10 ms of process start on the reference machine. | Bars run helpers every few seconds. | NEED-005; Standard §22 | E | T | draft |
| SBC-SRS-074 | `steelbore command list` shall complete within 50 ms of process start on the reference machine. | It is the command people run to look something up. | NEED-005; Standard §22 | E | T | draft |

## Environment expectations

- Linux. The generic tier also targets the planned Guix and Arch flavors, so
  test fixtures stand in for `/etc/os-release` and `XDG_DATA_DIRS`; tests
  never read the host's.
- Never `sudo`, never a system package manager. Missing tools come from
  `nix develop` or `nix run`.

## Where to look

- Needs, posture, conformance claim, tailoring: `README.md`
- Requirements: this file, above
- Security reporting: `SECURITY.md`
- PRD and plan: `Spacecraft-Software/Docs`, `steelbore-cli/`

## Claude Code

Only Claude Code acts on this section; other harnesses can skip it.

### Skills to load

1. `spacecraft-steelbore-standard` for every change.
2. `microsoft-rust-guidelines` before any `.rs` file; add
   `spacecraft-rust-guidelines` for the concurrent `schema`/`describe`
   aggregation.
3. `spacecraft-cli-standard` and `spacecraft-agentic-cli` for every command,
   flag, output mode, error and the MCP server, and before editing `SKILL.md`.
4. `steelbore-color-palette` and `spacecraft-accessibility-support` for the
   `theme` commands, colour and accessible mode.
5. `spacecraft-nix-guidelines` for `flake.nix` and `packaging/default.nix`;
   `spacecraft-guile-guidelines` for `packaging/guix.scm`.
6. `spacecraft-texinfo-document` for `doc/*.texi`.
7. `spacecraft-cli-shell` and `spacecraft-cli-preference` before shell
   commands; `spacecraft-missing-pkg` when a tool is absent.

Give the maintainer shell commands in Nushell syntax.
