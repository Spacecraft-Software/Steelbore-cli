<!--
SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
SPDX-License-Identifier: CC-BY-SA-4.0
-->

# CLAUDE.md

@AGENTS.md

> Record project knowledge in `AGENTS.md`, not here. This file holds only
> Claude-Code-only context (Standard §5.7).

## Skills to load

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
