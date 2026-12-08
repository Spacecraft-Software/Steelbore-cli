// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `steelbore` command.
//!
//! Pre-release (PLAN M1): the CLI Standard plumbing is in place (global
//! flags, the output-mode cascade, the envelope, exit codes, structured
//! errors, `steelbore-<name>` links) and `--version` is the one data
//! command. The command surface arrives with the registry (PLAN M2).

mod cli;

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::Parser;
use clap::error::ErrorKind;
use serde_json::json;
use steelbore_core::multicall::{self, Invocation};
use steelbore_core::{
    AppError, ColorChoice, Diagnostic, Environment, ErrorCode, ExitStatus, MAINTAINER, Output,
    OutputFlags, RenderError, Response, Severity, VERSION, WEBSITE, write_response,
};

use crate::cli::{Cli, prescan};

/// Name of the tool, as `--version` and the JSON envelope report it: this
/// crate's package name in the workspace manifest.
const TOOL: &str = env!("CARGO_PKG_NAME");

/// The hint for a wrong invocation: the help is always runnable.
const HELP_HINT: &str = "steelbore --help";

fn main() -> ExitCode {
    let mut raw = std::env::args_os();
    let argv0 = raw.next().unwrap_or_else(|| OsString::from(TOOL));
    let args: Vec<OsString> = raw.collect();
    let env = Environment::capture();
    run(&argv0, args, &env).into()
}

/// Runs one invocation and returns its exit status. Every failure has been
/// reported on stderr by the time this returns.
fn run(argv0: &OsString, args: Vec<OsString>, env: &Environment) -> ExitStatus {
    let invocation = Invocation::of(argv0);
    let command = invocation_text(&invocation, &args);
    // Until the flags are parsed, report in the format and colour the raw
    // arguments ask for, so even a parse error reaches an agent as JSON and
    // `--no-color` holds for it.
    let early = Output::resolve(&prescan(&args), env);
    if !cfg!(test) {
        install_panic_report(early, command.clone());
    }

    // No link is mapped yet: the registry that maps them lands in PLAN M2.
    let args = match multicall::expand(&invocation, args, |_| None) {
        Ok(args) => args,
        Err(name) => {
            let err = AppError::new(
                ErrorCode::NotFound,
                format!(
                    "no command is mapped to the link `{}{name}`",
                    multicall::LINK_PREFIX
                ),
                HELP_HINT,
                command,
            );
            return report(&err, early);
        }
    };

    let cli = match Cli::try_parse_from(std::iter::once(OsString::from(TOOL)).chain(args)) {
        Ok(cli) => cli,
        Err(e) if e.kind() == ErrorKind::DisplayHelp => return emit_text(&e.render().to_string()),
        Err(e) => {
            let rendered = e.render().to_string();
            let message = rendered
                .lines()
                .next()
                .unwrap_or("invalid arguments")
                .trim_start_matches("error: ")
                .to_owned();
            let err = AppError::new(ErrorCode::InvalidArgument, message, HELP_HINT, command);
            return report(&err, early);
        }
    };

    let out = Output::resolve(&cli.global.output_flags(), env);
    if !cfg!(test) {
        install_panic_report(out, command.clone());
    }
    if let Some(fallback) = out.explore_fallback {
        let warning = Diagnostic::new(
            Severity::Warn,
            "TUI_FALLBACK",
            "interactive explore mode unavailable; falling back to `--format json`",
            command.clone(),
        )
        .with_field("reason", fallback.reason());
        // A diagnostic that cannot be written has nowhere to be reported.
        let _ = warning.write(&out, &mut io::stderr().lock());
    }

    if cli.version {
        return version(&cli, out, command);
    }

    // The flags after a command name belong to that command, so clap leaves
    // them in `cli.command`. Until a command takes them over, the
    // dispatcher's own error still honours the output flags among them.
    let out = Output::resolve(
        &with_command_flags(cli.global.output_flags(), &cli.command),
        env,
    );
    let err = match cli.command.first() {
        None => AppError::new(
            ErrorCode::MissingArgument,
            "no command given",
            HELP_HINT,
            command,
        ),
        Some(name) => AppError::new(
            ErrorCode::InvalidArgument,
            format!(
                "unknown command `{}`; no commands are implemented yet",
                name.to_string_lossy()
            ),
            HELP_HINT,
            command,
        ),
    };
    report(&err, out)
}

/// Fills in the format and colour that the global flags left open from
/// the arguments after the command name.
fn with_command_flags(mut flags: OutputFlags, command: &[OsString]) -> OutputFlags {
    let scanned = prescan(command);
    flags.format = flags.format.or(scanned.format);
    if flags.color == ColorChoice::Auto {
        flags.color = scanned.color;
    }
    flags
}

/// `--version`: name, version and attribution as data, so every format
/// carries the maintainer and URL (SBC-SRS-013); the JSON metadata repeats
/// the attribution.
fn version(cli: &Cli, out: Output, command: String) -> ExitStatus {
    let response = Response::new(
        TOOL,
        command.clone(),
        json!({
            "tool": TOOL,
            "version": VERSION,
            "maintainer": MAINTAINER,
            "website": WEBSITE,
        }),
    )
    .with_attribution()
    .dry_run(cli.global.dry_run);
    let human = [
        format!("{TOOL} {VERSION}"),
        format!("Maintained by {MAINTAINER}"),
        WEBSITE.to_owned(),
    ];
    let opts = cli.global.render_options();
    let mut stdout = io::stdout().lock();
    // The flush is checked here: a write error found only when the process
    // exits would be lost, and the run would report success.
    let written = write_response(&out, &opts, &response, &human, &mut stdout)
        .and_then(|()| stdout.flush().map_err(RenderError::Io));
    drop(stdout);
    match written {
        Ok(()) => ExitStatus::Success,
        Err(RenderError::UnknownField(name)) => {
            let err = AppError::new(
                ErrorCode::InvalidArgument,
                format!("no field `{name}` in the result"),
                "steelbore --version --json",
                command,
            );
            report(&err, out)
        }
        // The result is not retried: stdout already failed once. stderr may
        // still work, so the failure is reported there; the hint is the same
        // command, to run again once stdout can be written.
        Err(e @ (RenderError::Io(_) | RenderError::Serialize(_))) => {
            let err = AppError::new(
                ErrorCode::InternalError,
                e.to_string(),
                command.clone(),
                command,
            );
            report(&err, out)
        }
    }
}

/// The invocation as it appears in `metadata.command` and `error.command`:
/// the link name for a `steelbore-<name>` link, so the text reproduces the
/// call.
fn invocation_text(invocation: &Invocation, args: &[OsString]) -> String {
    let program = match invocation {
        Invocation::Direct => TOOL.to_owned(),
        Invocation::Link(name) => format!("{}{name}", multicall::LINK_PREFIX),
    };
    std::iter::once(program.into())
        .chain(args.iter().map(|a| a.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Writes `err` to stderr and returns its exit status.
fn report(err: &AppError, out: Output) -> ExitStatus {
    // A failed write to stderr has nowhere left to be reported; the exit
    // status still carries the failure.
    let _ = err.write(&out, &mut io::stderr().lock());
    err.exit_code
}

/// Writes help text to stdout. Help is text in every mode: agents read the
/// command surface from `schema` and `describe` (PLAN M2).
fn emit_text(text: &str) -> ExitStatus {
    let mut stdout = io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => ExitStatus::Success,
        Err(_) => ExitStatus::Failure,
    }
}

/// Reports a panic as an `INTERNAL_ERROR` in the caller's format before the
/// process exits (CLI Standard exit-codes §5), then exits with the code the
/// report names, so the status matches `error.exit_code` in every profile
/// (without the exit, release would die of SIGABRT and dev would exit 101). Unit tests leave the
/// default hook in place: a test's own expected panic is not a report.
fn install_panic_report(out: Output, command: String) {
    std::panic::set_hook(Box::new(move |info| {
        let err = AppError::new(
            ErrorCode::InternalError,
            format!("internal error: {info}"),
            "steelbore --version",
            command.clone(),
        )
        .with_field(
            "report",
            "https://github.com/Spacecraft-Software/Steelbore-cli/issues",
        );
        let _ = err.write(&out, &mut io::stderr().lock());
        std::process::exit(i32::from(err.exit_code.code()));
    }));
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use steelbore_core::{ColorChoice, Environment, ExitStatus, Format, OutputFlags};

    use super::run;

    fn status(argv0: &str, args: &[&str]) -> ExitStatus {
        let args = args.iter().map(OsString::from).collect();
        run(&OsString::from(argv0), args, &Environment::empty())
    }

    /// Fails when this build has overflow checks off (Standard §3.2.2).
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
    fn tool_name_is_the_package_name() {
        assert_eq!(super::TOOL, "steelbore");
    }

    #[test]
    fn exit_statuses_follow_the_map() {
        assert_eq!(status("steelbore", &["--version"]), ExitStatus::Success);
        assert_eq!(status("steelbore", &["--bogus"]), ExitStatus::Usage);
        assert_eq!(
            status("steelbore", &["-q", "-v", "--version"]),
            ExitStatus::Usage
        );
        assert_eq!(status("steelbore", &["frobnicate"]), ExitStatus::Usage);
        assert_eq!(status("steelbore", &[]), ExitStatus::Usage);
        assert_eq!(status("steelbore-nope", &[]), ExitStatus::NotFound);
        assert_eq!(
            status("steelbore", &["--version", "--fields", "nope"]),
            ExitStatus::Usage
        );
    }

    #[test]
    fn flags_after_a_command_name_still_shape_its_error() {
        let command: Vec<OsString> = ["frobnicate", "--json", "--no-color"]
            .iter()
            .map(OsString::from)
            .collect();
        let flags = super::with_command_flags(OutputFlags::default(), &command);
        assert_eq!(flags.format, Some(Format::Json));
        assert_eq!(flags.color, ColorChoice::Never);

        // A global flag before the command name is not overridden.
        let global = OutputFlags {
            format: Some(Format::Csv),
            ..OutputFlags::default()
        };
        assert_eq!(
            super::with_command_flags(global, &command).format,
            Some(Format::Csv)
        );
    }
}
