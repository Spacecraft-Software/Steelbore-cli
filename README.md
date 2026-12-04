<!-- SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Steelbore CLI

`steelbore` — one front door to Steelbore OS: it lists, explains and runs the
OS's own commands and the Spacecraft Software tools, on every Steelbore OS
flavor.

> **Status: planning.** No code yet. The requirements and the plan are kept in
> [Spacecraft-Software/Docs](https://github.com/Spacecraft-Software/Docs).

## What it will be

- **Two tiers.** `steelbore` holds the verbs that mean the same on every
  flavor — `steelbore theme list`, `steelbore caffeine enable`,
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

Written in Rust.

## Project posture

A personal hobby project, offered as is, with no warranty and no liability.
Contributions are accepted at the maintainer's sole discretion; please open an
issue before a non-trivial change.

## License

GPL-3.0-or-later — see [`LICENSE`](LICENSE).

---

*Maintainer:* Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
*Project:* <https://github.com/Spacecraft-Software/Steelbore-cli>
