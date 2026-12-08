// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text written for a person at a terminal.
//!
//! Human mode shows text that came from elsewhere: a drop-in manifest, a
//! tool's answer, a file name. A control character in it would reach the
//! terminal as a command (an escape sequence can move the cursor, retitle
//! the window or hide what follows), so every such character is shown
//! escaped instead. Machine formats need none of this: JSON escapes control
//! characters itself.

use std::borrow::Cow;
use std::fmt::Write as _;

/// `text` with every control character except tab and newline written as
/// a Rust-style escape (`\u{1b}`), so it can be shown without effect.
///
/// # Examples
///
/// ```
/// use steelbore_core::printable;
///
/// assert_eq!(printable("plain\tline\n"), "plain\tline\n");
/// assert_eq!(printable("\u{1b}[2J"), "\\u{1b}[2J");
/// ```
#[must_use]
pub fn printable(text: &str) -> Cow<'_, str> {
    let unsafe_char = |c: char| c.is_control() && c != '\t' && c != '\n';
    if !text.chars().any(unsafe_char) {
        return Cow::Borrowed(text);
    }
    let mut shown = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        if unsafe_char(c) {
            // Writing to a String cannot fail.
            let _ = write!(shown, "\\u{{{:x}}}", u32::from(c));
        } else {
            shown.push(c);
        }
    }
    Cow::Owned(shown)
}

#[cfg(test)]
mod tests {
    use super::printable;

    #[test]
    fn c0_del_and_c1_are_escaped() {
        assert_eq!(printable("a\u{7}b\rc"), "a\\u{7}b\\u{d}c");
        assert_eq!(printable("\u{7f}\u{9b}"), "\\u{7f}\\u{9b}");
    }

    #[test]
    fn ordinary_text_is_borrowed() {
        assert!(matches!(
            printable("naïve — ok"),
            std::borrow::Cow::Borrowed(_)
        ));
    }
}
