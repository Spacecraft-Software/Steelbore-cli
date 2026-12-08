<!--
SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
SPDX-License-Identifier: CC-BY-SA-4.0
-->

# Contributing to Steelbore CLI

Thank you for your interest. Please read this before opening an issue or pull
request; it sets honest expectations for both sides.

## Project Stance

Steelbore CLI is a **personal hobby project** under the Spacecraft Software
umbrella, shaped around the maintainer's own Steelbore OS machines and
developed at hobby pace. It is not community-driven, but outside input is
welcome within the bounds below.

## What Is Welcome

- **Bug reports**: reproducible, with the flavor (`VARIANT_ID` from
  `/etc/os-release`), the shell, the `steelbore --version` output and the
  command that failed.
- **Suggestions**: commands, flavors, naming (new names draw from aerospace
  and astronomy, sci-fi and AI vocabulary, per The Steelbore Standard §2).
- **Pull requests**: small, focused and in line with The Steelbore Standard.
- **Documentation fixes** and **test coverage**.

## What Is Not Guaranteed

- **PR acceptance.** Direction, scope and quality bar are set by the
  maintainer alone. A correct, passing contribution is still not a promised
  merge; a declined PR is a judgment of fit, not of the work.
- **Response time.** Expect days to weeks, not hours.
- **Roadmap influence.** Suggestions may inform direction but do not override
  the plan.
- **Stability before 1.0.** Interfaces may change in any pre-1.0 release.

## Before Opening a PR

1. **Open an issue first** for anything non-trivial.
2. **Read `AGENTS.md`.** It has the gates, the invariants, the forbidden
   patterns and the requirement list. A change that alters a requirement
   changes its row in its own pull request.
3. **Follow the Spacecraft Software CLI Standard** for anything a user or an
   agent sees: flags, output modes, exit codes, errors.
4. **Run every gate locally** (`nix develop`, then the commands in
   `AGENTS.md`). PRs that do not pass CI are not reviewed. The dev shell
   carries the pinned compiler and Python, but not the MSRV compiler. On a
   distribution where rustup toolchains run, run the MSRV test with one:

   ```sh
   rustup toolchain install 1.88.0 --profile minimal
   rustup run 1.88.0 cargo test --workspace --locked
   ```

   Run it outside `nix develop`: the dev shell's `cargo` is not rustup's
   proxy, so it cannot switch toolchains.

   On NixOS a rustup toolchain does not run (it expects an FHS dynamic
   loader); leave the MSRV test to CI's `msrv` job there and say so in the
   PR.
5. **Sign your commits** with an SSH or GPG key registered on GitHub, so they
   show as Verified. A DCO `Signed-off-by:` line is welcome, but it does not
   replace the signature.

## Commit Style

- Conventional Commits prefix (`feat:`, `fix:`, `docs:`, `refactor:`,
  `test:`, `chore:`, `perf:`, `build:`, `ci:`).
- Subject at most 72 characters, imperative mood ("add", not "added").
- Body wrapped at 72 columns; explain *why*, not only *what*.
- Reference issues by number (`Closes #42`).

## Forking

If your needs diverge from the maintainer's, **fork it**. That is what
GPL-3.0-or-later is for: keep the source open under a compatible license,
preserve the copyright notices and pass the same freedoms on.

## Reporting Security Issues

Never open a public issue for a security finding. Follow
[`SECURITY.md`](SECURITY.md).

## License of Contributions

By submitting a contribution you agree that code is licensed under
**GPL-3.0-or-later** and documents under **CC-BY-SA-4.0**, the same terms as
the project. You keep the copyright in your contribution; no CLA is required.

---

**Maintainer:** Mohamed Hammad &lt;Mohamed.Hammad@SpacecraftSoftware.org&gt;
**License:** GPL-3.0-or-later (code), CC-BY-SA-4.0 (documents)
**Website:** <https://github.com/Spacecraft-Software/Steelbore-cli>

*— Built by Spacecraft Software —*
