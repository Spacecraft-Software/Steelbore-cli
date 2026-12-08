// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The structured error of CLI Standard §4 (SBC-SRS-008, 009).

use std::fmt;
use std::io::{self, Write};

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use crate::diagnostic::{Severity, write_tag};
use crate::exit::ExitStatus;
use crate::mode::Output;
use crate::text::printable;

/// The stable `error.code` values (CLI Standard exit-codes §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    /// The named resource does not exist (exit 3).
    NotFound,
    /// Insufficient privileges (exit 4).
    PermissionDenied,
    /// An argument failed validation (exit 2).
    InvalidArgument,
    /// A required argument is missing and no prompt is allowed (exit 2).
    MissingArgument,
    /// Conflict with existing state (exit 5).
    Conflict,
    /// A required external program is not installed (exit 127).
    DependencyMissing,
    /// A failure inside `steelbore` itself (exit 1).
    InternalError,
    /// The operation exists but is not available yet or here (exit 1).
    FeatureUnavailable,
}

impl ErrorCode {
    /// The exit status this code exits with.
    #[must_use]
    pub const fn exit_status(self) -> ExitStatus {
        match self {
            Self::NotFound => ExitStatus::NotFound,
            Self::PermissionDenied => ExitStatus::PermissionDenied,
            Self::InvalidArgument | Self::MissingArgument => ExitStatus::Usage,
            Self::Conflict => ExitStatus::Conflict,
            Self::DependencyMissing => ExitStatus::CommandNotFound,
            Self::InternalError | Self::FeatureUnavailable => ExitStatus::Failure,
        }
    }
}

/// A failure, as the caller sees it.
///
/// In machine mode it is written to stderr as one line,
/// `{"error":{"code",…,"hint",…}}`; in human mode as an `[ERROR]` line with
/// a `hint:` continuation. The `hint` is mandatory: it is a command the
/// caller can run next (SBC-SRS-009).
#[derive(Debug, Clone, Serialize)]
pub struct AppError {
    /// The stable error code.
    pub code: ErrorCode,
    /// The process exit code, equal to the status the process exits with.
    #[serde(serialize_with = "exit_code")]
    pub exit_code: ExitStatus,
    /// One sentence, no trailing full stop.
    pub message: String,
    /// A command the caller can run next; never prose.
    pub hint: String,
    /// When the error was produced (ISO 8601 UTC).
    pub timestamp: String,
    /// The invocation that failed.
    pub command: String,
    /// Documentation for this error, when there is a page for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub docs_url: Option<String>,
    /// Code-specific fields, written beside the standard ones.
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's serialize_with passes the field by reference"
)]
fn exit_code<S: Serializer>(status: &ExitStatus, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_u8(status.code())
}

impl AppError {
    /// An error stamped with the current time; its exit status follows from
    /// `code`.
    #[must_use]
    pub fn new(
        code: ErrorCode,
        message: impl Into<String>,
        hint: impl Into<String>,
        command: impl Into<String>,
    ) -> Self {
        Self {
            code,
            exit_code: code.exit_status(),
            message: message.into(),
            hint: hint.into(),
            timestamp: crate::time::now(),
            command: command.into(),
            docs_url: None,
            extensions: Map::new(),
        }
    }

    /// Adds a code-specific field.
    #[must_use]
    pub fn with_field(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.extensions.insert(key.to_owned(), value.into());
        self
    }

    /// Writes the error. Errors ignore the severity floor: `--quiet` never
    /// hides one.
    ///
    /// # Errors
    ///
    /// Returns the error of a failed write.
    pub fn write(&self, out: &Output, w: &mut impl Write) -> io::Result<()> {
        if out.mode.is_machine() {
            #[derive(Serialize)]
            struct Wrapper<'a> {
                error: &'a AppError,
            }
            // One line: PowerShell turns each stderr line into a record.
            serde_json::to_writer(&mut *w, &Wrapper { error: self })?;
            w.write_all(b"\n")
        } else {
            write_tag(w, Severity::Error, out.color)?;
            writeln!(w, " {}", printable(&self.message))?;
            writeln!(w, "  hint: {}", printable(&self.hint))?;
            if let Some(url) = &self.docs_url {
                writeln!(w, "  docs: {}", printable(url))?;
            }
            Ok(())
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (hint: {})", self.message, self.hint)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::{AppError, ErrorCode};
    use crate::env::Environment;
    use crate::mode::{Output, OutputFlags};

    #[test]
    fn machine_error_is_one_json_line_with_every_field() {
        let out = Output::resolve(&OutputFlags::default(), &Environment::empty());
        let err = AppError::new(
            ErrorCode::NotFound,
            "no command `x`",
            "steelbore --help",
            "steelbore x",
        );
        let mut buf = Vec::new();
        err.write(&out, &mut buf).expect("writes to memory");
        let text = String::from_utf8(buf).expect("UTF-8");
        assert_eq!(text.lines().count(), 1);
        let v: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        let e = &v["error"];
        assert_eq!(e["code"], "NOT_FOUND");
        assert_eq!(e["exit_code"], 3);
        for key in ["message", "hint", "timestamp", "command"] {
            assert!(e[key].is_string(), "{key} is present");
        }
    }

    #[test]
    fn every_code_maps_to_a_canonical_exit() {
        assert_eq!(ErrorCode::InvalidArgument.exit_status().code(), 2);
        assert_eq!(ErrorCode::MissingArgument.exit_status().code(), 2);
        assert_eq!(ErrorCode::PermissionDenied.exit_status().code(), 4);
        assert_eq!(ErrorCode::Conflict.exit_status().code(), 5);
        assert_eq!(ErrorCode::DependencyMissing.exit_status().code(), 127);
        assert_eq!(ErrorCode::InternalError.exit_status().code(), 1);
    }
}
