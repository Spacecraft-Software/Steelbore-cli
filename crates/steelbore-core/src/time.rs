// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Timestamps: ISO 8601 in UTC with the `Z` suffix, whole seconds
//! (Standard §14, SBC-SRS-006).

/// The current time as `YYYY-MM-DDTHH:MM:SSZ`.
#[must_use]
pub fn now() -> String {
    format(jiff::Timestamp::now())
}

/// Formats `at` as `YYYY-MM-DDTHH:MM:SSZ`, dropping sub-second digits.
#[must_use]
pub fn format(at: jiff::Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn utc_with_z_and_whole_seconds() {
        let at = jiff::Timestamp::from_millisecond(1_796_644_800_123).expect("in range");
        assert_eq!(super::format(at), "2026-12-07T12:00:00Z");
    }

    #[test]
    fn now_has_the_iso_shape() {
        let now = super::now();
        assert_eq!(now.len(), "2026-12-07T12:00:00Z".len());
        assert!(now.ends_with('Z'));
        assert_eq!(now.as_bytes().get(10), Some(&b'T'));
    }
}
