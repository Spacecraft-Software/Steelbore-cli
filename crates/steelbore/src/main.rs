// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `steelbore` command.
//!
//! Pre-release (PLAN M2): the CLI Standard plumbing (global flags, the
//! output-mode cascade, the envelope, exit codes, structured errors,
//! `steelbore-<name>` links) and the command registry with its four
//! commands: `command list`, `command get`, `schema` and `describe`.
//! Running a registered command that lives elsewhere arrives in PLAN M3.

mod cli;
mod complete;
mod registry_cmd;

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

use steelbore_core::probe::ProcessProbe;
use steelbore_core::{Kind, Registry};

use crate::cli::{Cli, CommandVerb, TopCommand, prescan};
use crate::registry_cmd::Reply;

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
    let fields_hint = without_fields(&invocation, &args);
    // Until the flags are parsed, report in the format and colour the raw
    // arguments ask for, so even a parse error reaches an agent as JSON and
    // `--no-color` holds for it.
    let early = Output::resolve(&prescan(&args), env);
    if !cfg!(test) {
        install_panic_report(early, command.clone());
    }

    // Links reach internal helpers, the first of which arrive in PLAN M8;
    // until then no link is mapped.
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
        return version(&cli, out, command, &fields_hint);
    }

    let Some(sub) = cli.command.as_ref() else {
        let err = AppError::new(
            ErrorCode::MissingArgument,
            "no command given",
            HELP_HINT,
            command,
        );
        return report(&err, out);
    };
    let (registry, skipped) = Registry::load(
        registry_cmd::builtins(),
        &registry_cmd::reserved_words(),
        &Registry::data_dirs(env),
    );
    let mut warnings = registry_cmd::load_warnings(&skipped, &command);
    if let Some(status) = plain_text(&cli, sub, &registry, &warnings, &command, out) {
        return status;
    }
    let result = dispatch(sub, &registry, &command);
    let out = match sub {
        // The flags after an unknown command name belong to that command, so
        // clap leaves them in its words. Until a command takes them over,
        // the dispatcher's own error still honours the output flags among
        // them.
        TopCommand::Other(words) => {
            Output::resolve(&with_command_flags(cli.global.output_flags(), words), env)
        }
        _ => out,
    };
    for warning in &warnings {
        // A diagnostic that cannot be written has nowhere to be reported.
        let _ = warning.write(&out, &mut io::stderr().lock());
    }
    warnings.clear();
    match result {
        Ok(reply) => respond(&cli, out, command, &fields_hint, reply),
        Err(err) => report(&err, out),
    }
}

/// Runs a command that answers with a result.
fn dispatch(sub: &TopCommand, registry: &Registry, command: &str) -> Result<Reply, Box<AppError>> {
    let probe = ProcessProbe::default();
    match sub {
        TopCommand::Command(CommandVerb::List(args)) | TopCommand::Commands(args) => {
            Ok(registry_cmd::list(registry, args.all))
        }
        TopCommand::Command(CommandVerb::Get(args)) | TopCommand::Explain(args) => {
            registry_cmd::get(registry, &args.name, &probe, command)
        }
        TopCommand::Schema(args) => registry_cmd::schema(registry, &args.path, &probe, command),
        TopCommand::Describe => Ok(registry_cmd::describe(registry, &probe, command)),
        TopCommand::Completion(args) => completion(args.shell, command).map(|script| Reply {
            data: serde_json::json!({
                "shell": complete::shell_name(args.shell),
                "script": script,
            }),
            human: vec![script.trim_end().to_owned()],
            warnings: Vec::new(),
        }),
        // Answered by `plain_text` before this is reached; an empty reply
        // keeps the match whole without a panic.
        TopCommand::Complete(_) => Ok(Reply {
            data: serde_json::Value::Array(Vec::new()),
            human: Vec::new(),
            warnings: Vec::new(),
        }),
        TopCommand::Other(words) => Err(Box::new(other_command(registry, words, command))),
    }
}

/// Answers the commands whose output a shell reads as it is, not as a
/// result: the candidates for `__complete`, and the script `completion`
/// prints unless a format is named. `None` for every other command.
fn plain_text(
    cli: &Cli,
    sub: &TopCommand,
    registry: &Registry,
    warnings: &[Diagnostic],
    command: &str,
    out: Output,
) -> Option<ExitStatus> {
    // A format, or `--fields`, asks for a result: the envelope path.
    let as_result = cli.global.json || cli.global.format.is_some() || !cli.global.fields.is_empty();
    match sub {
        // This runs on every Tab: it answers with words or nothing, and a
        // broken manifest is reported by the commands, not at the prompt.
        TopCommand::Complete(args) => {
            let mut words = complete::candidates(registry, &args.words).join("\n");
            if !words.is_empty() {
                words.push('\n');
            }
            Some(emit_text(&words))
        }
        TopCommand::Completion(args) if !as_result => {
            // A broken manifest is still named, on stderr, so the script
            // on stdout stays sourceable.
            for warning in warnings {
                let _ = warning.write(&out, &mut io::stderr().lock());
            }
            Some(match completion(args.shell, command) {
                Ok(script) => emit_script(script, command, out),
                Err(err) => report(&err, out),
            })
        }
        _ => None,
    }
}

/// The completion script for `shell`, or why there is none.
fn completion(shell: cli::Shell, command: &str) -> Result<&'static str, Box<AppError>> {
    complete::script(shell).ok_or_else(|| {
        Box::new(AppError::new(
            ErrorCode::FeatureUnavailable,
            format!(
                "no completion for `{}`: that shell's completer offers only command \
                 names and paths, with no hook for one command's words",
                complete::shell_name(shell)
            ),
            "steelbore completion nushell",
            command,
        ))
    })
}

/// The error for a first word clap does not know: a registered command
/// whose kind runs elsewhere, which arrives in PLAN M3, or a typo.
fn other_command(registry: &Registry, words: &[OsString], command: &str) -> AppError {
    let words: Vec<String> = words
        .iter()
        .take_while(|w| !w.to_string_lossy().starts_with('-'))
        .map(|w| w.to_string_lossy().into_owned())
        .collect();
    // The longest run of leading words that names a command.
    let found = (1..=words.len())
        .rev()
        .find_map(|n| registry.find(&words[..n].join(" ")));
    match found {
        // A builtin lands here only when `--` kept clap from matching it.
        Some(entry) if entry.manifest.kind == Kind::Builtin => AppError::new(
            ErrorCode::InvalidArgument,
            format!(
                "`{}` is a steelbore command; give it without `--`",
                entry.manifest.name
            ),
            format!("steelbore {}", entry.manifest.name),
            command,
        ),
        Some(entry) => AppError::new(
            ErrorCode::FeatureUnavailable,
            format!(
                "`{}` is a registered {} command; running it is not implemented yet",
                entry.manifest.name,
                entry.manifest.kind.name()
            ),
            format!("steelbore command get {}", entry.manifest.name),
            command,
        ),
        None => AppError::new(
            ErrorCode::InvalidArgument,
            format!(
                "unknown command `{}`",
                words.first().map_or("", String::as_str)
            ),
            "steelbore command list",
            command,
        ),
    }
}

/// Writes a registry command's reply.
fn respond(cli: &Cli, out: Output, command: String, fields_hint: &str, reply: Reply) -> ExitStatus {
    for warning in &reply.warnings {
        let _ = warning.write(&out, &mut io::stderr().lock());
    }
    let response = Response::new(TOOL, command.clone(), reply.data).dry_run(cli.global.dry_run);
    write_result(cli, out, command, fields_hint, &response, &reply.human)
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
fn version(cli: &Cli, out: Output, command: String, fields_hint: &str) -> ExitStatus {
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
    write_result(cli, out, command, fields_hint, &response, &human)
}

/// Writes `response` to stdout and returns the run's status. A wrong
/// `--fields` name, or a result stdout will not take, is reported on stderr
/// with `fields_hint` (see [`without_fields`]) as the way out.
fn write_result(
    cli: &Cli,
    out: Output,
    command: String,
    fields_hint: &str,
    response: &Response<serde_json::Value>,
    human: &[String],
) -> ExitStatus {
    let opts = cli.global.render_options();
    let mut stdout = io::stdout().lock();
    // The flush is checked here: a write error found only when the process
    // exits would be lost, and the run would report success.
    let written = write_response(&out, &opts, response, human, &mut stdout)
        .and_then(|()| stdout.flush().map_err(RenderError::Io));
    drop(stdout);
    match written {
        Ok(()) => ExitStatus::Success,
        Err(RenderError::UnknownField(name)) => {
            // Without `--fields`, the same command shows every field there is.
            let err = AppError::new(
                ErrorCode::InvalidArgument,
                format!("no field `{name}` in the result"),
                fields_hint,
                command,
            );
            report(&err, out)
        }
        // The reader went away (`steelbore describe | head`): what it wanted
        // it has, so the run ends quietly, as POSIX filters do.
        Err(RenderError::Io(e)) if e.kind() == io::ErrorKind::BrokenPipe => ExitStatus::Success,
        // serde_json writes straight to stdout, so a closed pipe can also
        // arrive wrapped as a serialization error.
        Err(RenderError::Serialize(e)) if e.io_error_kind() == Some(io::ErrorKind::BrokenPipe) => {
            ExitStatus::Success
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

/// The invocation with its `--fields` option removed, and `--json` added
/// when no format is given, so the hint shows every field by name.
///
/// It is built from the argument list, not from the joined text, so a value
/// that holds a space stays one word: such a word is quoted for a POSIX
/// shell.
fn without_fields(invocation: &Invocation, args: &[OsString]) -> String {
    let mut words = args.iter().map(|a| a.to_string_lossy());
    let mut kept: Vec<String> = Vec::new();
    while let Some(word) = words.next() {
        if word == "--" {
            // What follows belongs to another command and is kept whole.
            kept.push(word.into_owned());
            kept.extend(words.by_ref().map(std::borrow::Cow::into_owned));
            break;
        }
        if word == "--fields" {
            words.next();
        } else if !word.starts_with("--fields=") {
            kept.push(word.into_owned());
        }
    }
    let has_format = kept
        .iter()
        .any(|w| w == "--json" || w == "-E" || w.starts_with("--format"));
    if !has_format {
        let at = kept.iter().position(|w| w == "--").unwrap_or(kept.len());
        kept.insert(at, "--json".to_owned());
    }
    let program = invocation_text(invocation, &[]);
    std::iter::once(program)
        .chain(kept.iter().map(|w| shell_word(w)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `word` as one POSIX shell word: unchanged when it is plain, otherwise in
/// single quotes.
fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_=.,/:@%+".contains(c));
    if plain {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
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

/// Writes a completion script to stdout. A closed pipe ends quietly, as
/// for any result; any other failure is reported on stderr.
fn emit_script(script: &str, command: &str, out: Output) -> ExitStatus {
    let mut stdout = io::stdout().lock();
    let written = stdout
        .write_all(script.as_bytes())
        .and_then(|()| stdout.flush());
    drop(stdout);
    match written {
        Ok(()) => ExitStatus::Success,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitStatus::Success,
        Err(e) => {
            let err = AppError::new(
                ErrorCode::InternalError,
                format!("cannot write the script: {e}"),
                command,
                command,
            );
            report(&err, out)
        }
    }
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

    use super::{run, without_fields};
    use steelbore_core::multicall::Invocation;

    fn status(argv0: &str, args: &[&str]) -> ExitStatus {
        let args = args.iter().map(OsString::from).collect();
        run(&OsString::from(argv0), args, &Environment::empty())
    }

    /// The `--fields` hint keeps each argument one shell word.
    #[test]
    fn the_fields_hint_keeps_each_argument_one_word() {
        let args: Vec<OsString> = ["command", "get", "my tool", "--fields", "x,y", "--fields=z"]
            .iter()
            .map(OsString::from)
            .collect();
        assert_eq!(
            without_fields(&Invocation::Direct, &args),
            "steelbore command get 'my tool' --json"
        );
        let args: Vec<OsString> = ["--format", "yaml", "--fields", "x", "--", "it's"]
            .iter()
            .map(OsString::from)
            .collect();
        assert_eq!(
            without_fields(&Invocation::Direct, &args),
            r"steelbore --format yaml -- 'it'\''s'"
        );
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
        // `--` keeps clap from matching a builtin; that is a usage error.
        assert_eq!(status("steelbore", &["--", "describe"]), ExitStatus::Usage);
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
