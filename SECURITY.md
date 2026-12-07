<!--
SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
SPDX-License-Identifier: CC-BY-SA-4.0
-->

# Security Policy

The current pre-release binary answers only `--help` and `--version`; it
runs no other program and serves no MCP server. As planned, `steelbore` will
run other programs: the flavor's own binary, the external tools its registry
names and, through its MCP server, commands an AI agent asks for. What it may
run, with which arguments and with what consent will be the main attack
surface. This is The Steelbore Standard §26.1 statement of how to report a
finding and what to expect.

## Reporting channel

Report privately through **GitHub's private vulnerability reporting** on this
repository (Security → Report a vulnerability). If that is unavailable to you,
email **Mohamed.Hammad@SpacecraftSoftware.org**; a PGP key is available on
request. **Never open a public issue** for a security finding.

## Acknowledgement target

This is a hobby project (Standard §5.1). You will receive an acknowledgement
within **14 days**.

## Scope

In scope: the `steelbore` and `steelbore-core` crates, the registry and
flavor manifest formats, the MCP server, the packaging definitions and the CI
workflows. These findings are of particular interest:

- the MCP server running a command whose manifest marks it `privileged`, or a
  `mutates` command without `--dry-run` and without `confirm: true`;
- a way to make `steelbore` execute a program other than the one a manifest
  names, or to inject arguments the caller did not pass;
- a manifest or an `/etc/os-release` value that changes which binary a
  builtin or provider verb runs;
- data from one command leaking into another command's output or into an
  error message.

Out of scope: the external tools and flavor binaries themselves, and the
privilege helper. Report those to their own projects.

## Supported versions

Best effort on the **latest release only**. No backports. Pre-release
snapshots receive fixes on `main`.

## Coordinated disclosure

The maintainer honours a **90-day** embargo from acknowledgement, extendable
by mutual agreement. After that the finding is published regardless of fix
status. A fixed vulnerability is published as a GitHub Security Advisory that
names the affected versions, the fixed version, the impact and the
workaround, and cites the release SBOM (Standard §26.2).

## Credit

Reporters are credited in the advisory unless they ask not to be.
