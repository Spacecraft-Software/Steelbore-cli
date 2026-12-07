// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The canonical exit-code map of CLI Standard §4 (SBC-SRS-008).

use std::fmt;

/// A process exit status from the CLI Standard §4 map.
///
/// Agents branch on these numbers, so a failure always exits with the most
/// specific one that fits. `steelbore` defines no tool-specific code
/// (6–125) yet; when it does, `steelbore schema` documents it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitStatus {
    /// 0: success.
    Success,
    /// 1: a failure no narrower code describes.
    Failure,
    /// 2: the invocation is wrong; retrying it unchanged cannot succeed.
    Usage,
    /// 3: the named resource does not exist.
    NotFound,
    /// 4: permission denied.
    PermissionDenied,
    /// 5: conflict with existing state.
    Conflict,
    /// 126: a program was found but cannot be executed (POSIX).
    NotExecutable,
    /// 127: a program was not found (POSIX).
    CommandNotFound,
}

impl ExitStatus {
    /// The numeric exit code.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Failure => 1,
            Self::Usage => 2,
            Self::NotFound => 3,
            Self::PermissionDenied => 4,
            Self::Conflict => 5,
            Self::NotExecutable => 126,
            Self::CommandNotFound => 127,
        }
    }
}

impl fmt::Display for ExitStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code())
    }
}

impl From<ExitStatus> for std::process::ExitCode {
    fn from(status: ExitStatus) -> Self {
        Self::from(status.code())
    }
}

#[cfg(test)]
mod tests {
    use super::ExitStatus;

    #[test]
    fn codes_match_the_cli_standard_map() {
        let map = [
            (ExitStatus::Success, 0),
            (ExitStatus::Failure, 1),
            (ExitStatus::Usage, 2),
            (ExitStatus::NotFound, 3),
            (ExitStatus::PermissionDenied, 4),
            (ExitStatus::Conflict, 5),
            (ExitStatus::NotExecutable, 126),
            (ExitStatus::CommandNotFound, 127),
        ];
        for (status, code) in map {
            assert_eq!(status.code(), code);
        }
    }
}
