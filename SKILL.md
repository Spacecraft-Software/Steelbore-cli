---
name: steelbore
description: >-
  The steelbore command: one front door to Steelbore OS. Lists, explains and
  runs the OS's own commands (theme, caffeine, games, version, rebuild through
  the flavor) and fronts the Spacecraft Software tools (vacuum, mcpctl, gitway,
  pathfinder, escapepod, gantry, engram). Pre-release: only --version and
  --help work today; consult this skill again as commands land.
license: GPL-3.0-or-later
homepage: https://github.com/Spacecraft-Software/Steelbore-cli
maintainer: Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
---

<!-- SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# steelbore — capability surface

`steelbore` is a dual-mode (human and agent) CLI that follows the Spacecraft
Software Dual-Mode Self-Documenting CLI Standard v1.1.0.

## Status

Pre-release (plan milestone M0). The binary answers only:

| Command | Purpose | Mutates? |
|---------|---------|----------|
| `steelbore --version` | Version, maintainer line and project URL | no |
| `steelbore --help` | Usage | no |

Any other input exits `2` (usage error) with an `[ERROR]` line and a `hint:`
line on stderr; stdout stays empty.

## Planned surface

Do not call these yet; they are listed so an agent knows what is coming.

- Discovery: `steelbore command list`, `steelbore command get <name>`,
  `steelbore schema`, `steelbore describe`.
- Generic verbs: `theme list|get|now`, `caffeine enable|disable|toggle|get`,
  `game list|play`, `version`, `shell suggest|rewrite|reference|env`.
- Flavor verbs, run by the flavor's own binary (`bravais` on Bravais):
  `system rebuild`, `theme set`, `app set`.
- External tools, passed through unchanged: `steelbore vacuum …`,
  `steelbore gitway …` and the others.
- `steelbore mcp`: an MCP server with `command_list`, `command_get` and
  `command_run`. `command_run` refuses privileged commands and needs
  `confirm: true` before a mutating one runs without `--dry-run`.

## Agent environment

`AI_AGENT` or `AGENT` set to any non-empty value, or a truthy `CI`, will
select JSON output with no colour and no prompt once output modes land,
unless a format flag is given.
