// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared core of the `steelbore` command.
//!
//! The `steelbore` binary is a thin front end; everything it decides lives
//! here so that it can be tested without spawning a process. This crate
//! carries the Spacecraft Software CLI Standard plumbing:
//!
//! - [`Environment`]: the variables and stream kinds every decision reads.
//! - [`Output`]: the §5 output-mode cascade, colour, accessible mode and
//!   the severity floor.
//! - [`Response`] and [`write_response`]: the §6 envelope on stdout.
//! - [`AppError`] and [`ExitStatus`]: the §4 structured error and exit
//!   codes; [`Diagnostic`] for warnings and notes.
//! - [`multicall`]: `steelbore-<name>` links.
//! - [`Manifest`] and [`Registry`]: the drop-in command manifests under
//!   `steelbore/commands.d/` on `XDG_DATA_DIRS`.
//! - [`probe`]: asking an external tool to describe itself.
//! - [`printable`]: outside text made safe to show at a terminal.
//!
//! Flavor detection from `/etc/os-release` arrives in a later milestone.
//!
//! Every identity value comes from the workspace manifest, so there is one
//! place to change it. The tool's name is not here: it is the binary
//! crate's package name, which only that crate can read.
//!
//! # Examples
//!
//! ```
//! use steelbore_core::{Environment, Format, Output, OutputFlags, OutputMode};
//!
//! // An agent gets JSON even at a terminal.
//! let env = Environment::empty()
//!     .with_var("AI_AGENT", "claude-code_2-1-218_agent")
//!     .with_terminals(true, true);
//! let out = Output::resolve(&OutputFlags::default(), &env);
//! assert_eq!(out.mode, OutputMode::Machine(Format::Json));
//! assert_eq!(steelbore_core::MAINTAINER, env!("CARGO_PKG_AUTHORS"));
//! ```

mod diagnostic;
mod env;
mod envelope;
mod error;
mod exit;
mod manifest;
mod mode;
pub mod multicall;
pub mod probe;
mod registry;
mod text;
pub mod time;

pub use diagnostic::{Diagnostic, Severity};
pub use env::Environment;
pub use envelope::{Metadata, RenderError, RenderOptions, Response, write_response};
pub use error::{AppError, ErrorCode};
pub use exit::ExitStatus;
pub use manifest::{Group, Kind, MANIFEST_SCHEMA, Manifest, ManifestError, SUMMARY_MAX};
pub use mode::{ColorChoice, ExploreFallback, Format, Output, OutputFlags, OutputMode};
pub use registry::{COMMANDS_DIR, DEFAULT_DATA_DIRS, Entry, LoadWarning, Registry, Source};
pub use text::printable;

/// Version of the workspace, taken from the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Maintainer line that every Spacecraft Software CLI prints with `--version`,
/// taken from the workspace manifest's `authors`.
///
/// Cargo joins several authors with `:`; the manifest names exactly one, and
/// a test keeps it that way.
pub const MAINTAINER: &str = env!("CARGO_PKG_AUTHORS");

/// Project URL, taken from the workspace manifest's `homepage`.
pub const WEBSITE: &str = env!("CARGO_PKG_HOMEPAGE");

#[cfg(test)]
mod tests {
    /// Fails when this build has overflow checks off (Standard §3.2.2).
    ///
    /// A host-wide `RUSTFLAGS="-C opt-level=…"` switches the checks off in
    /// every `cargo test`, and the suite would then pass because the defects
    /// it exists to catch are no longer reported. This test makes such a
    /// build report itself.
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
    fn identity_comes_from_the_manifest() {
        assert_eq!(super::VERSION, env!("CARGO_PKG_VERSION"));
        assert!(super::WEBSITE.starts_with("https://"));
        assert_eq!(super::MAINTAINER, env!("CARGO_PKG_AUTHORS"));
        assert!(
            !super::MAINTAINER.contains(':'),
            "one maintainer: Cargo joins several authors with ':'"
        );
    }
}
