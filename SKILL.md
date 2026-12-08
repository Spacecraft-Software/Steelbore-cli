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

Pre-release (plan milestone M1). The binary answers only:

| Command | Purpose | Mutates? |
|---------|---------|----------|
| `steelbore --version` | Tool, version, maintainer and project URL as data | no |
| `steelbore --help` | Usage, with examples | no |

Every global flag of the CLI Standard is accepted: `--json`,
`--format json|jsonl|yaml|csv|explore`, `--fields`, `--dry-run`,
`-v`/`-q`, `--color`/`--no-color`, `--absolute-time`, `-0`/`--print0`,
`--yes`/`--force`, plus `--accessible`.

Results go to stdout. `json` (the default for agents) and `yaml` write one
`{"metadata":{…},"data":…}` document; `jsonl` writes a `{"metadata":…}`
line, then one line per record; `csv` writes a header and one row per
record, with no metadata; human mode writes text. A failure writes one
line `{"error":{"code","exit_code","message","hint","timestamp","command"}}`
to stderr (in machine mode) and exits with the CLI Standard code: `2` for a
usage error, `3` for not found. Run the `hint` as the next step. Any command
name exits `2` until commands land.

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

`AI_AGENT` or `AGENT` set to any non-empty value, or a truthy `CI`, selects
JSON output with no colour and no prompt, unless a format flag is given.
Piped stdout also selects JSON. `--format explore` never opens a screen for
an agent: it writes JSON and a `TUI_FALLBACK` warning on stderr (`-q`
suppresses the warning, not the fallback).
