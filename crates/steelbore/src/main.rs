// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `steelbore` command.
//!
//! Pre-release skeleton (PLAN M0). It answers `--version` and `--help` and
//! refuses everything else with a usage error, so packaging, CI and the flake
//! have a real binary to build and test. The command surface arrives in M1
//! (global flags, output modes, exit codes) and later milestones.

use std::io::{self, Write};
use std::process::ExitCode;

use steelbore_core::{MAINTAINER, VERSION, WEBSITE};

/// Name of the tool, as `--version` and the JSON envelope report it: this
/// crate's package name in the workspace manifest.
const TOOL: &str = env!("CARGO_PKG_NAME");

/// Canonical usage-error exit code (Spacecraft CLI Standard §4).
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [arg] if arg == "--version" => emit(&version_text()),
        [arg] if arg == "--help" || arg == "-h" => emit(&help_text()),
        _ => {
            // stderr: a usage error is a diagnostic, never data (CLI
            // Standard §1 rule 7). A failed write to stderr has nowhere
            // left to be reported, so its result is deliberately dropped.
            let _ = writeln!(
                io::stderr().lock(),
                "[ERROR] {TOOL}: no commands are implemented yet\n\
                 hint: run `{TOOL} --help`"
            );
            ExitCode::from(EXIT_USAGE)
        }
    }
}

/// Writes `text` to stdout; a closed or failing stdout is a general failure.
fn emit(text: &str) -> ExitCode {
    let mut out = io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// The `--version` text, with the attribution Standard §15.2 requires.
fn version_text() -> String {
    format!("{TOOL} {VERSION}\nMaintained by {MAINTAINER}\n{WEBSITE}\n")
}

/// The `--help` text for the pre-release skeleton.
fn help_text() -> String {
    format!(
        "{TOOL} {VERSION} (pre-release: no commands yet)\n\
         \n\
         Usage:\n  \
           {TOOL} --version\n  \
           {TOOL} --help\n\
         \n\
         Maintained by {MAINTAINER}\n\
         {WEBSITE}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::{help_text, version_text};

    /// Fails when this build has overflow checks off (Standard §3.2.2).
    #[test]
    fn overflow_checks_are_on() {
        let wrapped =
            std::panic::catch_unwind(|| std::hint::black_box(u8::MAX) + std::hint::black_box(1_u8));
        assert!(
            wrapped.is_err(),
            "overflow checks are off in this build (Standard §3.2.2)"
        );
    }

    #[test]
    fn version_carries_the_attribution() {
        let text = version_text();
        assert!(text.starts_with("steelbore "));
        assert!(
            text.contains("Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>")
        );
        assert!(text.contains("https://github.com/Spacecraft-Software/Steelbore-cli"));
    }

    #[test]
    fn help_names_the_maintainer_and_project() {
        let text = help_text();
        assert!(text.contains("Maintained by"));
        assert!(text.contains("https://"));
    }
}
