// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The process environment every decision reads, captured once.
//!
//! Output mode, colour, accessible mode and the severity floor all depend on
//! environment variables and on whether the standard streams are terminals.
//! Reading them through one value keeps those decisions pure functions that
//! tests drive without touching the real process (M-IMPL-IO).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::IsTerminal;

/// Environment variables and stream kinds, as seen at startup.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    vars: BTreeMap<String, OsString>,
    stdin_tty: bool,
    stdout_tty: bool,
}

impl Environment {
    /// Captures the running process's environment and stream kinds.
    #[must_use]
    pub fn capture() -> Self {
        let vars = std::env::vars_os()
            .filter_map(|(k, v)| k.into_string().ok().map(|k| (k, v)))
            .collect();
        Self {
            vars,
            stdin_tty: std::io::stdin().is_terminal(),
            stdout_tty: std::io::stdout().is_terminal(),
        }
    }

    /// An environment with no variables and no terminal, for tests and for
    /// building one up with [`Environment::with_var`].
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Returns this environment with `key` set to `value`.
    #[must_use]
    pub fn with_var(mut self, key: &str, value: &str) -> Self {
        self.vars.insert(key.to_owned(), value.into());
        self
    }

    /// Returns this environment with stdin and stdout marked as terminals or
    /// not.
    #[must_use]
    pub const fn with_terminals(mut self, stdin: bool, stdout: bool) -> Self {
        self.stdin_tty = stdin;
        self.stdout_tty = stdout;
        self
    }

    /// The value of `key` when it is set and valid UTF-8.
    #[must_use]
    pub fn var(&self, key: &str) -> Option<&str> {
        self.vars.get(key).and_then(|v| v.to_str())
    }

    /// Whether `key` is set to a non-empty value. `NO_COLOR` and the agent
    /// variables are presence-based: any non-empty value counts, whatever it
    /// says.
    #[must_use]
    pub fn is_set(&self, key: &str) -> bool {
        self.vars.get(key).is_some_and(|v| !v.is_empty())
    }

    /// Whether `key` holds a truthy value: set, and neither empty, `0` nor
    /// `false` (case-insensitive). `CI` and `SPACECRAFT_A11Y` read this way.
    #[must_use]
    pub fn is_truthy(&self, key: &str) -> bool {
        self.vars.get(key).is_some_and(|v| {
            let v = v.to_string_lossy();
            !(v.is_empty() || v == "0" || v.eq_ignore_ascii_case("false"))
        })
    }

    /// Whether stdin is a terminal.
    #[must_use]
    pub const fn stdin_is_terminal(&self) -> bool {
        self.stdin_tty
    }

    /// Whether stdout is a terminal.
    #[must_use]
    pub const fn stdout_is_terminal(&self) -> bool {
        self.stdout_tty
    }

    /// Whether a coding agent is driving the process: `AI_AGENT` or `AGENT`
    /// set to any non-empty value (CLI Standard §5, SBC-SRS-003).
    ///
    /// Detection is by presence, never by value: harnesses export
    /// descriptive strings such as `claude-code_2-1-218_agent`.
    #[must_use]
    pub fn agent_detected(&self) -> bool {
        self.is_set("AI_AGENT") || self.is_set("AGENT")
    }

    /// Whether a CI system is running the process: `CI` truthy.
    #[must_use]
    pub fn ci_detected(&self) -> bool {
        self.is_truthy("CI")
    }
}

#[cfg(test)]
mod tests {
    use super::Environment;

    #[test]
    fn agent_detection_is_presence_based() {
        let env = Environment::empty().with_var("AI_AGENT", "claude-code_2-1-218_agent");
        assert!(env.agent_detected());
        assert!(Environment::empty().with_var("AGENT", "0").agent_detected());
        assert!(!Environment::empty().with_var("AGENT", "").agent_detected());
        assert!(!Environment::empty().agent_detected());
    }

    #[test]
    fn ci_is_truthy_not_presence() {
        for (value, expected) in [("true", true), ("1", true), ("woodpecker", true)] {
            assert_eq!(
                Environment::empty().with_var("CI", value).ci_detected(),
                expected
            );
        }
        for value in ["", "0", "false", "FALSE"] {
            assert!(!Environment::empty().with_var("CI", value).ci_detected());
        }
    }
}
