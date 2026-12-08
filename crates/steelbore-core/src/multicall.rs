// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! argv\[0\] dispatch: a link named `steelbore-<name>` runs the subcommand
//! the registry maps `<name>` to (SBC-SRS-017).
//!
//! Today's `steelbore-*` scripts behind keybindings and bars keep their
//! names: each becomes a link to the one binary. The lookup is passed in,
//! so this module knows nothing about where the map comes from (the
//! drop-in registry, PLAN M2).

use std::ffi::{OsStr, OsString};
use std::path::Path;

/// The prefix that marks a link to `steelbore`.
pub const LINK_PREFIX: &str = "steelbore-";

/// How the binary was invoked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    /// Under its own name (or any name without the link prefix).
    Direct,
    /// Through a `steelbore-<name>` link; holds `<name>`.
    Link(String),
}

impl Invocation {
    /// Classifies `argv0` by its file name.
    #[must_use]
    pub fn of(argv0: &OsStr) -> Self {
        Path::new(argv0)
            .file_name()
            .and_then(OsStr::to_str)
            .and_then(|name| name.strip_prefix(LINK_PREFIX))
            .filter(|name| !name.is_empty())
            .map_or(Self::Direct, |name| Self::Link(name.to_owned()))
    }
}

/// Rewrites a link invocation into the equivalent direct one.
///
/// `lookup` maps a link name to the subcommand words it stands for. The
/// result is the argument list after argv\[0\]: the subcommand words, then
/// the caller's own arguments. A direct invocation passes through
/// unchanged.
///
/// # Errors
///
/// Returns the link name when `lookup` does not know it.
pub fn expand(
    invocation: &Invocation,
    args: Vec<OsString>,
    lookup: impl Fn(&str) -> Option<Vec<String>>,
) -> Result<Vec<OsString>, String> {
    match invocation {
        Invocation::Direct => Ok(args),
        Invocation::Link(name) => {
            let words = lookup(name).ok_or_else(|| name.clone())?;
            Ok(words.into_iter().map(OsString::from).chain(args).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};

    use super::{Invocation, expand};

    #[test]
    fn classifies_by_file_name_only() {
        assert_eq!(
            Invocation::of(OsStr::new("/usr/bin/steelbore")),
            Invocation::Direct
        );
        assert_eq!(
            Invocation::of(OsStr::new("/run/current-system/sw/bin/steelbore-caffeine")),
            Invocation::Link("caffeine".to_owned())
        );
        assert_eq!(Invocation::of(OsStr::new("steelbore-")), Invocation::Direct);
        assert_eq!(
            Invocation::of(OsStr::new("/opt/steelbore-x/bin/tool")),
            Invocation::Direct
        );
    }

    #[test]
    fn link_expands_to_subcommand_then_arguments() {
        let link = Invocation::Link("caffeine".to_owned());
        let args = vec![OsString::from("--json")];
        let got = expand(&link, args, |n| {
            (n == "caffeine").then(|| vec!["caffeine".into(), "toggle".into()])
        });
        assert_eq!(
            got,
            Ok(vec!["caffeine".into(), "toggle".into(), "--json".into()])
        );
    }

    #[test]
    fn unknown_link_is_reported_by_name() {
        let link = Invocation::Link("nope".to_owned());
        assert_eq!(expand(&link, Vec::new(), |_| None), Err("nope".to_owned()));
    }
}
