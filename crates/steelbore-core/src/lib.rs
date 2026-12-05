// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared core of the `steelbore` command.
//!
//! The `steelbore` binary is a thin front end; everything it decides lives
//! here so that it can be tested without spawning a process. As the plan
//! lands this crate grows the Spacecraft CLI Standard plumbing (output-mode
//! detection, the JSON envelope, exit codes), the command registry read from
//! `steelbore/commands.d/` on `XDG_DATA_DIRS`, and flavor detection from
//! `/etc/os-release`.
//!
//! Today it carries only the project identity that `--version` reports
//! (Standard §15.2). The values come from the workspace manifest, so there is
//! one place to change them.
//!
//! # Examples
//!
//! ```
//! assert_eq!(steelbore_core::TOOL, "steelbore");
//! assert!(steelbore_core::MAINTAINER.contains("Mohamed Hammad"));
//! ```

/// Name of the tool, as `--version` and the JSON envelope report it.
pub const TOOL: &str = "steelbore";

/// Version of the workspace, taken from the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Maintainer line that every Spacecraft Software CLI prints with `--version`.
pub const MAINTAINER: &str = "Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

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
    }
}
