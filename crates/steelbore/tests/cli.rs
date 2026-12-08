// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the built `steelbore` binary and checks what a caller observes.
//!
//! One section per compliance category of the CLI Standard
//! (testing-compliance; PLAN P-017). A category that needs something the
//! repository does not have yet is an ignored test naming what it waits
//! for, so the gap stays visible in every `cargo test` run.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

/// Variables that would change the output mode; every test starts clean.
const DETECTION_VARS: [&str; 7] = [
    "AI_AGENT",
    "AGENT",
    "CI",
    "NO_COLOR",
    "FORCE_COLOR",
    "CLICOLOR",
    "SPACECRAFT_A11Y",
];

#[expect(
    clippy::expect_used,
    reason = "a test helper; failing to spawn the binary is a test failure"
)]
fn run_as(program: &Path, args: &[&str], vars: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(program);
    cmd.args(args);
    for var in DETECTION_VARS {
        cmd.env_remove(var);
    }
    cmd.envs(vars.iter().copied());
    cmd.output().expect("the steelbore binary runs")
}

fn steelbore(args: &[&str], vars: &[(&str, &str)]) -> Output {
    run_as(Path::new(env!("CARGO_BIN_EXE_steelbore")), args, vars)
}

#[expect(
    clippy::expect_used,
    reason = "a test helper; output that is not JSON is a test failure"
)]
fn json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).expect("one JSON document")
}

// --- JSON schema: the §6 envelope -------------------------------------------

/// Verifies: SBC-SRS-004, SBC-SRS-006, SBC-SRS-013
#[test]
fn version_json_is_the_envelope_with_attribution() {
    let out = steelbore(&["--version", "--json"], &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.is_empty(), "stderr stays empty on success");
    let v = json(&out.stdout);
    let meta = &v["metadata"];
    assert_eq!(meta["tool"], "steelbore");
    assert_eq!(meta["command"], "steelbore --version --json");
    assert!(meta["timestamp"].as_str().is_some_and(|t| t.ends_with('Z')));
    assert!(
        meta["maintainer"]
            .as_str()
            .is_some_and(|m| m.starts_with("Mohamed Hammad"))
    );
    assert!(
        meta["website"]
            .as_str()
            .is_some_and(|w| w.starts_with("https://"))
    );
    assert_eq!(v["data"]["tool"], "steelbore");
}

// --- Exit codes and structured errors --------------------------------------

/// Verifies: SBC-SRS-005, SBC-SRS-008, SBC-SRS-009
#[test]
fn unknown_flag_is_a_structured_usage_error_on_stderr_only() {
    let out = steelbore(&["--bogus", "--json"], &[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty(), "stdout carries data only");
    let err = &json(&out.stderr)["error"];
    assert_eq!(err["code"], "INVALID_ARGUMENT");
    assert_eq!(err["exit_code"], 2);
    assert_eq!(err["hint"], "steelbore --help");
}

/// Verifies: SBC-SRS-001, SBC-SRS-008
#[test]
fn quiet_and_verbose_together_are_a_usage_error() {
    let out = steelbore(&["-q", "-v", "--version"], &[]);
    assert_eq!(out.status.code(), Some(2));
}

/// Verifies: SBC-SRS-017 (dispatch; the registry's map lands in M2)
#[test]
fn unmapped_link_is_not_found() {
    let dir = std::env::temp_dir().join(format!("steelbore-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let link = dir.join("steelbore-no-such-helper");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_steelbore"), &link).expect("symlink");
    let out = run_as(&link, &["--json"], &[]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(3));
    let err = &json(&out.stderr)["error"];
    assert_eq!(err["code"], "NOT_FOUND");
    // The command names the link, so it reproduces the failed call.
    assert_eq!(err["command"], "steelbore-no-such-helper --json");
}

/// Verifies: SBC-SRS-008, SBC-SRS-009
#[cfg(target_os = "linux")]
#[test]
fn a_failed_result_write_is_reported_on_stderr() {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("/dev/full opens");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_steelbore"));
    for var in DETECTION_VARS {
        cmd.env_remove(var);
    }
    let out = cmd
        .args(["--version", "--format", "csv", "--print0"])
        .stdout(full)
        .output()
        .expect("the steelbore binary runs");
    assert_eq!(out.status.code(), Some(1));
    let err = &json(&out.stderr)["error"];
    assert_eq!(err["code"], "INTERNAL_ERROR");
    assert_eq!(err["exit_code"], 1);
    assert_eq!(err["hint"], "steelbore --version --format csv --print0");
}

// --- TTY and non-TTY --------------------------------------------------------

/// Verifies: SBC-SRS-002
#[test]
fn piped_stdout_defaults_to_json() {
    let out = steelbore(&["--version"], &[]);
    assert_eq!(json(&out.stdout)["data"]["tool"], "steelbore");
}

#[test]
#[ignore = "needs a pseudo-terminal harness (portable-pty), PLAN P-017 follow-up"]
fn terminal_stdout_defaults_to_text() {}

// --- Agent environment ------------------------------------------------------

/// Verifies: SBC-SRS-002, SBC-SRS-003, SBC-SRS-016
#[test]
fn descriptive_agent_values_select_json_and_no_colour() {
    for (var, value) in [
        ("AI_AGENT", "claude-code_2-1-218_agent"),
        ("AGENT", "codex"),
        ("CI", "true"),
    ] {
        let out = steelbore(&["--version", "--color", "auto"], &[(var, value)]);
        assert_eq!(json(&out.stdout)["data"]["tool"], "steelbore", "{var}");
        assert!(!out.stdout.contains(&0x1b), "{var}: no ANSI escape");
    }
}

/// Verifies: SBC-SRS-002, SBC-SRS-003
#[test]
fn explore_falls_back_to_json_with_a_warning_for_an_agent() {
    let out = steelbore(&["--version", "--format", "explore"], &[("AI_AGENT", "x")]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(json(&out.stdout)["data"]["tool"], "steelbore");
    let diag = &json(&out.stderr)["diagnostic"];
    assert_eq!(diag["code"], "TUI_FALLBACK");
    assert_eq!(diag["reason"], "agent_detected");
}

// --- Idempotency ------------------------------------------------------------

#[test]
fn repeating_a_read_gives_the_same_data() {
    let first = json(&steelbore(&["--version"], &[]).stdout);
    let second = json(&steelbore(&["--version"], &[]).stdout);
    assert_eq!(first["data"], second["data"]);
}

// --- Input validation -------------------------------------------------------

/// Verifies: SBC-SRS-001, SBC-SRS-009
#[test]
fn unknown_field_is_rejected_with_a_hint() {
    let out = steelbore(&["--version", "--fields", "nope"], &[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty(), "stdout carries data only");
    assert_eq!(json(&out.stderr)["error"]["code"], "INVALID_ARGUMENT");
}

/// Verifies: SBC-SRS-013
#[test]
fn version_csv_carries_the_attribution() {
    let out = steelbore(&["--version", "--format", "csv"], &[]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).expect("UTF-8");
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("tool,version,maintainer,website"));
    assert!(
        lines
            .next()
            .is_some_and(|row| row.contains("Mohamed Hammad"))
    );
}

/// Verifies: SBC-SRS-001
#[test]
fn fields_narrow_the_data() {
    let out = steelbore(&["--version", "--fields", "version"], &[]);
    let data = &json(&out.stdout)["data"];
    assert!(data["version"].is_string());
    assert!(data.get("tool").is_none());
}

// --- Cross-shell ------------------------------------------------------------

#[test]
#[ignore = "needs Nushell, Brush and Ion in the test environment, PLAN M7"]
fn output_round_trips_through_every_first_class_shell() {}

// --- Encoding ---------------------------------------------------------------

/// Verifies: SBC-SRS-007
#[test]
fn output_is_utf8_without_a_byte_order_mark() {
    for format in ["json", "jsonl", "yaml", "csv"] {
        let out = steelbore(&["--version", "--format", format], &[]);
        assert_eq!(out.status.code(), Some(0), "{format}");
        assert!(std::str::from_utf8(&out.stdout).is_ok(), "{format}");
        assert!(!out.stdout.starts_with(b"\xef\xbb\xbf"), "{format}: no BOM");
    }
}

/// Verifies: SBC-SRS-012, SBC-SRS-013
#[test]
fn help_is_text_with_examples_and_attribution() {
    let out = steelbore(&["--help"], &[]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).expect("UTF-8");
    assert!(text.contains("steelbore --version --json"));
    assert!(text.contains("Maintained by Mohamed Hammad"));
}
