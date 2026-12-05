// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the built `steelbore` binary and checks what a caller observes.

use std::process::Command;

#[expect(
    clippy::expect_used,
    reason = "a test helper; failing to spawn the binary is a test failure"
)]
fn steelbore(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_steelbore"))
        .args(args)
        .output()
        .expect("the steelbore binary runs")
}

#[test]
fn version_succeeds_with_attribution_on_stdout() {
    let out = steelbore(&["--version"]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8(out.stdout).expect("stdout is UTF-8");
    assert!(stdout.contains("Maintained by Mohamed Hammad"));
    assert!(out.stderr.is_empty(), "stderr stays empty on success");
}

#[test]
fn unknown_input_is_a_usage_error_on_stderr_only() {
    let out = steelbore(&["no-such-command"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty(), "stdout carries data only");
    let stderr = String::from_utf8(out.stderr).expect("stderr is UTF-8");
    assert!(stderr.starts_with("[ERROR] "));
    assert!(stderr.contains("hint: "));
}
