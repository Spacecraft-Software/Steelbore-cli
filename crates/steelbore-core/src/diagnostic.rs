// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Diagnostics on stderr: the severity ladder and its text tags
//! (CLI Standard diagnostics; Standard §18.2.1, SBC-SRS-015).

use std::fmt;
use std::io::{self, Write};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::mode::Output;
use crate::text::printable;

/// How serious a diagnostic is. Ordered: `Info < Ok < Warn < Error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Narration; written only under `--verbose`.
    Info,
    /// A side effect that succeeded.
    Ok,
    /// A degradation the caller may want to act on.
    Warn,
    /// A failure; never suppressed.
    Error,
}

impl Severity {
    /// The text tag that carries the severity without colour.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Info => "[INFO]",
            Self::Ok => "[OK]",
            Self::Warn => "[WARN]",
            Self::Error => "[ERROR]",
        }
    }

    /// The ANSI SGR parameters for the tag: the 4-bit slots of the
    /// `steelbore-mono` theme, so the user's terminal palette supplies the
    /// hue (Standard §11.1.1). Palette-true colour arrives with the theme
    /// registry.
    const fn sgr(self) -> &'static str {
        match self {
            Self::Info => "34",
            Self::Ok => "32",
            Self::Warn => "1;33",
            Self::Error => "1;31",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.tag())
    }
}

/// Writes `severity`'s tag, coloured when `color` is set. The tag text is
/// always present: colour is never the only carrier of meaning.
pub(crate) fn write_tag(w: &mut impl Write, severity: Severity, color: bool) -> io::Result<()> {
    if color {
        write!(w, "\x1b[{}m{}\x1b[0m", severity.sgr(), severity.tag())
    } else {
        w.write_all(severity.tag().as_bytes())
    }
}

/// A warning, success confirmation or note for stderr.
///
/// Errors use [`crate::AppError`], which adds the exit code and a mandatory
/// hint.
#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    /// `info`, `ok` or `warn`.
    pub severity: Severity,
    /// Stable upper-snake-case identifier, such as `TUI_FALLBACK`.
    pub code: &'static str,
    /// One sentence, no trailing full stop.
    pub message: String,
    /// A command the caller can run next.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// When the diagnostic was produced (ISO 8601 UTC).
    pub timestamp: String,
    /// The invocation that produced it.
    pub command: String,
    /// Code-specific fields, written beside the standard ones.
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

impl Diagnostic {
    /// A diagnostic stamped with the current time.
    #[must_use]
    pub fn new(
        severity: Severity,
        code: &'static str,
        message: impl Into<String>,
        command: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            code,
            message: message.into(),
            hint: None,
            timestamp: crate::time::now(),
            command: command.into(),
            extensions: Map::new(),
        }
    }

    /// Adds a hint.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Adds a code-specific field.
    #[must_use]
    pub fn with_field(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.extensions.insert(key.to_owned(), value.into());
        self
    }

    /// Writes the diagnostic when its severity is at or above the floor:
    /// one JSON line `{"diagnostic":{…}}` in machine mode, a tagged line in
    /// human mode.
    ///
    /// # Errors
    ///
    /// Returns the error of a failed write.
    pub fn write(&self, out: &Output, w: &mut impl Write) -> io::Result<()> {
        if self.severity < out.floor {
            return Ok(());
        }
        if out.mode.is_machine() {
            #[derive(Serialize)]
            struct Wrapper<'a> {
                diagnostic: &'a Diagnostic,
            }
            serde_json::to_writer(&mut *w, &Wrapper { diagnostic: self })?;
            w.write_all(b"\n")
        } else {
            write_tag(w, self.severity, out.color)?;
            writeln!(w, " {}", printable(&self.message))?;
            if let Some(hint) = &self.hint {
                writeln!(w, "  hint: {}", printable(hint))?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Diagnostic, Severity};
    use crate::env::Environment;
    use crate::mode::{Output, OutputFlags};

    fn written(diag: &Diagnostic, out: Output) -> String {
        let mut buf = Vec::new();
        diag.write(&out, &mut buf).expect("writes to memory");
        String::from_utf8(buf).expect("UTF-8")
    }

    #[test]
    fn below_the_floor_is_not_written() {
        let agent = Output::resolve(
            &OutputFlags::default(),
            &Environment::empty().with_var("AGENT", "x"),
        );
        let ok = Diagnostic::new(Severity::Ok, "DONE", "done", "steelbore");
        assert_eq!(written(&ok, agent), "", "below the floor");
        let warn = Diagnostic::new(Severity::Warn, "TUI_FALLBACK", "no explorer", "steelbore");
        assert!(written(&warn, agent).starts_with("{\"diagnostic\":{\"severity\":\"warn\""));
    }

    #[test]
    fn human_mode_carries_the_tag_without_colour() {
        let flags = OutputFlags {
            color: crate::ColorChoice::Never,
            ..OutputFlags::default()
        };
        let out = Output::resolve(&flags, &Environment::empty().with_terminals(true, true));
        let diag = Diagnostic::new(Severity::Warn, "X", "careful", "steelbore")
            .with_hint("steelbore --help");
        assert_eq!(
            written(&diag, out),
            "[WARN] careful\n  hint: steelbore --help\n"
        );
    }
}
