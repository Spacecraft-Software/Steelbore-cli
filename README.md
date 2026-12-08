<!--
SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
SPDX-License-Identifier: CC-BY-SA-4.0
-->

# Steelbore CLI

`steelbore` is one front door to Steelbore OS. It lists, explains and runs
the OS's own commands and the Spacecraft Software tools, on every Steelbore OS
flavor.

Status: **pre-release, M2 (registry and discovery).** The binary carries
the Spacecraft Software CLI Standard plumbing (global flags, output modes,
the JSON envelope, exit codes, structured errors) and reads the drop-in
command registry: `command list`, `command get`, `schema`, `describe` and
`completion` (Nushell, Bash, Fish, Zsh; Ion has no completion hook) work; running a registered command that lives elsewhere comes in M3. The
product
requirements and the plan are kept in
[Spacecraft-Software/Docs](https://github.com/Spacecraft-Software/Docs)
(`steelbore-cli/`); the requirement list is in [`AGENTS.md`](AGENTS.md).

## What it will be

- **Two tiers.** `steelbore` holds the verbs that mean the same on every
  flavor: `steelbore theme list`, `steelbore caffeine enable`,
  `steelbore game play doom`. Each flavor's own binary implements the verbs
  whose mechanism is flavor-specific: `steelbore system rebuild` runs
  `bravais system rebuild` on Steelbore OS Bravais (NixOS). Guix and Arch
  flavors are planned.
- **A front for the Spacecraft tools.** `steelbore vacuum …`,
  `steelbore gitway …` and the rest pass straight through to the tool,
  unchanged.
- **Discovery.** `steelbore command list` and `steelbore command get <name>`
  read a drop-in registry that each package contributes to.
- **For agents too.** Every command follows the Spacecraft Software CLI
  Standard (`--json`, `schema`, `describe`), and `steelbore mcp` serves the
  same registry over the Model Context Protocol.

## Needs

Every requirement in `AGENTS.md` traces to one of these needs (Standard
§20.1).

Steelbore OS has grown commands in several places: Nushell functions in the
user's shell, small `steelbore-*` scripts behind keybindings and bars, a
rebuild orchestrator, and separate Spacecraft tools, each with its own name
and flags. Nothing lists them, and a second flavor of the OS would have to
reinvent every one.

The users are the maintainer at a terminal, the coding agents working on the
maintainer's machines, and later the users of other flavors. The environment is a Linux
workstation running one Steelbore OS flavor; the tool cannot assume Nix,
systemd or a particular privilege helper.

| ID | Need |
|---|---|
| SBC-NEED-001 | Find out, from one place, which Steelbore OS commands and Spacecraft tools exist and what each does, and run any of them |
| SBC-NEED-002 | Use the same commands on every flavor, with flavor-specific work done by the flavor |
| SBC-NEED-003 | Let coding agents use every command through structured output, without screen scraping and without being able to run a privileged action |
| SBC-NEED-004 | Keep today's names, keybindings, bars and shell aliases working while the commands move |
| SBC-NEED-005 | Keep the helpers that bars run every few seconds cheap |
| SBC-NEED-006 | Stay usable with a screen reader and without colour (Standard §18) |

## Building

```sh
nix develop                        # the pinned toolchain and every gate
cargo test --workspace --locked
nix build                          # the package: ./result/bin/steelbore
```

`AGENTS.md` lists every gate CI runs.

## Project Posture

Steelbore CLI is a **personal / hobby** project under the Spacecraft Software
umbrella (The Steelbore Standard §5.1). It is provided AS IS, without warranty
or liability; see [`NOTICE.md`](NOTICE.md). Contributions are welcome but
accepted at the maintainer's sole discretion; see
[`CONTRIBUTING.md`](CONTRIBUTING.md). Security findings go through
[`SECURITY.md`](SECURITY.md). **Support window:** best effort on the latest
release only, with no backports (§26).

**Assurance category (Standard §19): Category C.** A failure is visible,
contained and recoverable by running the command again. No subsystem is
raised: the MCP server never runs a privileged command (SBC-SRS-062), so the
privilege boundary stays with the privilege helper's own prompt.

Conforms to The Steelbore Standard v2.15 — Category C, tailored (§8, §21,
§22, §23, §24.2; see Compliance below).

Steelbore CLI has no graphical interface and declares no §13 component
system.

## Compliance

The §19.5 tailoring register. A clause not listed here is applied in full.

| Clause | Status | Justification | Date |
|---|---|---|---|
| §8 Texinfo manual | tailored | Pre-release: `doc/steelbore.texi` lands before v0.1 (PLAN P-074); until then this README and `AGENTS.md` are the documentation | 2026-12-05 |
| §21.3 Traceability matrix in CI | tailored | Recommended for Category C and adopted; it is generated before v0.1 (PLAN P-078). No requirement is implemented yet, so there is nothing to trace | 2026-12-05 |
| §22 Budgets and margins | tailored | Ceilings are declared as SBC-SRS-073 and SBC-SRS-074; their measurement in CI lands with PLAN P-076 | 2026-12-05 |
| §23 Interface control document | tailored | Recommended for Category C and adopted; the `Interfaces` node lands with the manual (PLAN P-074) | 2026-12-05 |
| §24.2 Toolchain pin | tailored | `flake.lock` pins rustc and CI installs the same version by number; there is no `rust-toolchain.toml` because a rustup toolchain does not run on NixOS without an FHS loader | 2026-12-05 |
| §6.2 Post-quantum cryptography | not-applicable | The tool performs no cryptography | 2026-12-05 |
| §10 Key bindings | not-applicable | No interactive screen; revisit if a TUI is added | 2026-12-05 |
| §13 Component system | not-applicable | No graphical interface | 2026-12-05 |

## License

Code is `GPL-3.0-or-later` and documents are `CC-BY-SA-4.0` (Standard
§4.1.1). `SKILL.md` is a skill, which §4.1.1 classes as software, so it
is `GPL-3.0-or-later`. The canonical GPL text is the regular file [`LICENSE`](LICENSE), and
`LICENSES/GPL-3.0-or-later.txt` links to it (§4.3).

## Maintainer

Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
<https://github.com/Spacecraft-Software/Steelbore-cli>

*— Built by Spacecraft Software —*
