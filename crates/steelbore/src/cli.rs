// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The argument surface: the CLI Standard §3 global flags (SBC-SRS-001),
//! the command tree and the help text (SBC-SRS-012).
//!
//! The tree is also the source of `steelbore schema` for the builtin
//! commands (`crate::registry_cmd`), so a flag added here appears there
//! without a second copy.

use std::ffi::OsString;

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};
use steelbore_core::{ColorChoice, Format, OutputFlags, RenderOptions};

/// The footer every help page ends with: project URL and maintainer (CLI
/// Standard §3).
macro_rules! footer {
    () => {
        concat!(
            "\n",
            env!("CARGO_PKG_HOMEPAGE"),
            "\n",
            "Maintained by ",
            env!("CARGO_PKG_AUTHORS"),
        )
    };
}

/// Examples heading plus the footer. Every page has at least two examples,
/// one with `--json`; `steelbore schema` reads them back from here.
macro_rules! after_help {
    ($($example:literal),+ $(,)?) => {
        concat!("Examples:\n", $("  ", $example, "\n",)+ footer!())
    };
}

/// One front door to Steelbore OS's own commands and the Spacecraft
/// Software tools.
#[derive(Debug, Parser)]
#[command(
    name = "steelbore",
    disable_version_flag = true,
    disable_help_subcommand = true,
    after_help = after_help!(
        "steelbore command list",
        "steelbore describe --json",
        "steelbore --version --json",
    ),
)]
pub struct Cli {
    /// The flags every Spacecraft Software CLI accepts.
    #[command(flatten)]
    pub global: GlobalArgs,

    /// Print the version, maintainer and project URL.
    #[arg(long, global = true)]
    pub version: bool,

    /// The command to run.
    #[command(subcommand)]
    pub command: Option<TopCommand>,
}

/// The first word of a command.
#[derive(Debug, Subcommand)]
pub enum TopCommand {
    /// Inspect the command registry.
    #[command(subcommand, after_help = after_help!(
        "steelbore command list",
        "steelbore command get vacuum --json",
    ))]
    Command(CommandVerb),

    /// List the commands; the human-mode alias of `command list`.
    #[command(hide = true, after_help = after_help!(
        "steelbore commands",
        "steelbore commands --all --json",
    ))]
    Commands(ListArgs),

    /// Show one command; the human-mode alias of `command get`.
    #[command(hide = true, after_help = after_help!(
        "steelbore explain schema",
        "steelbore explain command list --json",
    ))]
    Explain(GetArgs),

    /// Print the JSON Schema of every command, or of the commands under a path.
    #[command(after_help = after_help!(
        "steelbore schema --json",
        "steelbore schema command list --json",
    ))]
    Schema(SchemaArgs),

    /// Print a compact manifest of every command and the global flags.
    #[command(after_help = after_help!(
        "steelbore describe",
        "steelbore describe --json",
    ))]
    Describe,

    /// Print a shell completion script that completes every registry command.
    #[command(after_help = after_help!(
        "steelbore completion bash",
        "steelbore completion nushell --json",
    ))]
    Completion(CompletionArgs),

    /// The candidates for the last of `words`, one per line; called by the
    /// completion scripts.
    #[command(name = "__complete", hide = true)]
    Complete(CompleteArgs),

    /// Any other word: a registry command that runs elsewhere, or a typo.
    #[command(external_subcommand)]
    Other(Vec<OsString>),
}

/// `steelbore command <verb>`.
#[derive(Debug, Subcommand)]
pub enum CommandVerb {
    /// List the commands, grouped as core, flavor, tool and game.
    #[command(after_help = after_help!(
        "steelbore command list",
        "steelbore command list --all --json",
    ))]
    List(ListArgs),

    /// Show one command: what it is, what runs it and where it was declared.
    #[command(after_help = after_help!(
        "steelbore command get schema",
        "steelbore command get command list --json",
    ))]
    Get(GetArgs),
}

/// Arguments of `completion`.
#[derive(Debug, Args)]
pub struct CompletionArgs {
    /// The shell to complete for.
    #[arg(value_name = "SHELL", value_enum)]
    pub shell: Shell,
}

/// The shells `completion` writes for (SBC-SRS-027).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Shell {
    /// Bash 4 and later.
    Bash,
    /// Zsh.
    Zsh,
    /// Fish 3.1 and later.
    Fish,
    /// Nushell.
    Nushell,
    /// Ion, which has no hook for per-command completion.
    Ion,
}

/// Arguments of `__complete`.
#[derive(Debug, Args)]
pub struct CompleteArgs {
    /// The words after `steelbore`, the last being the one under the
    /// cursor (empty when a new word starts).
    #[arg(value_name = "WORDS", num_args = 0.., allow_hyphen_values = true, last = true)]
    pub words: Vec<String>,
}

/// Arguments of `command list`.
#[derive(Debug, Args)]
pub struct ListArgs {
    /// Include internal helpers.
    #[arg(long)]
    pub all: bool,
}

/// Arguments of `command get`.
#[derive(Debug, Args)]
pub struct GetArgs {
    /// The command's name or an alias; several words form one name.
    #[arg(value_name = "NAME", required = true, num_args = 1..)]
    pub name: Vec<String>,
}

/// Arguments of `schema`.
#[derive(Debug, Args)]
pub struct SchemaArgs {
    /// Only the commands under this path, such as `command` or `command list`.
    #[arg(value_name = "PATH", num_args = 0..)]
    pub path: Vec<String>,
}

/// `--format` values, as clap parses them.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum FormatArg {
    /// One JSON document in the envelope.
    Json,
    /// One JSON record per line.
    Jsonl,
    /// YAML (flow style).
    Yaml,
    /// CSV of the data records.
    Csv,
    /// Full-screen explorer; falls back to JSON where it cannot open.
    Explore,
}

impl From<FormatArg> for Format {
    fn from(arg: FormatArg) -> Self {
        match arg {
            FormatArg::Json => Self::Json,
            FormatArg::Jsonl => Self::Jsonl,
            FormatArg::Yaml => Self::Yaml,
            FormatArg::Csv => Self::Csv,
            FormatArg::Explore => Self::Explore,
        }
    }
}

/// `--color` values.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ColorArg {
    /// Colour at a terminal unless the environment says otherwise.
    Auto,
    /// Always colour.
    Always,
    /// Never colour.
    Never,
}

/// The CLI Standard §3 global flags, plus `--accessible` (Standard §18.1).
#[derive(Debug, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is one independent CLI Standard §3 flag"
)]
pub struct GlobalArgs {
    /// Write JSON; the same as `--format json`.
    #[arg(long, global = true, conflicts_with = "format")]
    pub json: bool,

    /// Output format.
    #[arg(long, global = true, value_name = "FMT", value_enum)]
    pub format: Option<FormatArg>,

    /// Keep only these fields of each record (comma-separated).
    #[arg(long, global = true, value_name = "F1,F2", value_delimiter = ',')]
    pub fields: Vec<String>,

    /// Show what would change, and change nothing.
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Write every diagnostic, including notes.
    #[arg(short, long, global = true, conflicts_with = "quiet")]
    pub verbose: bool,

    /// Write errors only.
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// No ANSI colour; the same as `--color never`.
    #[arg(long, global = true, conflicts_with = "color")]
    pub no_color: bool,

    /// When to colour.
    #[arg(long, global = true, value_name = "WHEN", value_enum)]
    pub color: Option<ColorArg>,

    /// Show times as ISO 8601 UTC, not relative ("3 minutes ago").
    #[arg(long, global = true)]
    #[expect(dead_code, reason = "read by the first command that shows a time")]
    pub absolute_time: bool,

    /// End each record with NUL instead of a newline.
    #[arg(short = '0', long, global = true)]
    pub print0: bool,

    /// Do not ask for confirmation.
    #[arg(long, global = true, visible_alias = "force")]
    #[expect(dead_code, reason = "read by the first command that asks")]
    pub yes: bool,

    /// Linear output for screen readers (also `SPACECRAFT_A11Y`).
    #[arg(long, global = true, overrides_with = "no_accessible")]
    pub accessible: bool,

    /// Turn accessible mode off even when `SPACECRAFT_A11Y` is set.
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub no_accessible: bool,
}

impl GlobalArgs {
    /// The flags that decide how output looks.
    pub fn output_flags(&self) -> OutputFlags {
        let format = if self.json {
            Some(Format::Json)
        } else {
            self.format.map(Format::from)
        };
        let color = match (self.no_color, self.color) {
            (true, _) | (false, Some(ColorArg::Never)) => ColorChoice::Never,
            (false, Some(ColorArg::Always)) => ColorChoice::Always,
            (false, Some(ColorArg::Auto) | None) => ColorChoice::Auto,
        };
        let accessible = if self.accessible {
            Some(true)
        } else if self.no_accessible {
            Some(false)
        } else {
            None
        };
        OutputFlags {
            format,
            color,
            quiet: self.quiet,
            verbose: self.verbose,
            accessible,
        }
    }

    /// The flags that shape the data written to stdout.
    pub fn render_options(&self) -> RenderOptions {
        RenderOptions {
            fields: self.fields.clone(),
            print0: self.print0,
        }
    }
}

/// The output flags a raw argument list asks for: the format and the
/// colour choice, read before parsing so that a parse error is reported the
/// way the caller wanted. Scanning stops at `--`.
pub fn prescan(args: &[OsString]) -> OutputFlags {
    let mut iter = args.iter().filter_map(|a| a.to_str()).peekable();
    let mut flags = OutputFlags::default();
    while let Some(arg) = iter.next() {
        match arg {
            "--" => break,
            "--json" => flags.format = Some(Format::Json),
            "--no-color" => flags.color = ColorChoice::Never,
            "--format" | "--color" => {
                // Take the next token only when it is a value: `--format
                // --json` leaves `--json` to be scanned as a flag.
                let value = iter.next_if(|next| !next.starts_with('-'));
                if arg == "--format" {
                    flags.format = value.and_then(Format::parse).or(flags.format);
                } else {
                    flags.color = value.and_then(parse_color).unwrap_or(flags.color);
                }
            }
            _ => {
                if let Some(value) = arg.strip_prefix("--format=") {
                    flags.format = Format::parse(value).or(flags.format);
                } else if let Some(value) = arg.strip_prefix("--color=") {
                    flags.color = parse_color(value).unwrap_or(flags.color);
                }
            }
        }
    }
    flags
}

fn parse_color(value: &str) -> Option<ColorChoice> {
    match value {
        "auto" => Some(ColorChoice::Auto),
        "always" => Some(ColorChoice::Always),
        "never" => Some(ColorChoice::Never),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use clap::{CommandFactory, Parser};
    use steelbore_core::{ColorChoice, Format};

    use super::{Cli, prescan};

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_command_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn every_cli_standard_global_flag_parses() {
        let cli = Cli::try_parse_from([
            "steelbore",
            "--format",
            "csv",
            "--fields",
            "a,b",
            "--dry-run",
            "-v",
            "--color",
            "never",
            "--absolute-time",
            "-0",
            "--force",
            "--accessible",
            "--version",
        ])
        .expect("parses");
        assert!(cli.command.is_none());
        assert_eq!(cli.global.fields, ["a", "b"]);
        assert!(cli.version && cli.global.dry_run && cli.global.print0 && cli.global.verbose);
        assert_eq!(cli.global.output_flags().format, Some(Format::Csv));
        assert_eq!(cli.global.output_flags().accessible, Some(true));
    }

    #[test]
    fn exclusive_flags_are_usage_errors() {
        for pair in [
            ["-q", "-v"],
            ["--json", "--format=csv"],
            ["--no-color", "--color=always"],
        ] {
            assert!(
                Cli::try_parse_from(["steelbore", pair[0], pair[1]]).is_err(),
                "{pair:?}"
            );
        }
    }

    #[test]
    fn prescan_finds_the_requested_format_and_colour() {
        let format = |list: &[&str]| prescan(&args(list)).format;
        assert_eq!(format(&["--bogus", "--json"]), Some(Format::Json));
        assert_eq!(format(&["--format", "csv", "x"]), Some(Format::Csv));
        assert_eq!(format(&["--format=yaml"]), Some(Format::Yaml));
        assert_eq!(format(&["--", "--json"]), None);
        assert_eq!(format(&["--format", "nope"]), None);
        // A missing value does not swallow the next flag.
        assert_eq!(format(&["--format", "--json"]), Some(Format::Json));

        let color = |list: &[&str]| prescan(&args(list)).color;
        assert_eq!(color(&["--no-color", "--bogus"]), ColorChoice::Never);
        assert_eq!(color(&["--color", "never"]), ColorChoice::Never);
        assert_eq!(color(&["--color=always"]), ColorChoice::Always);
        assert_eq!(color(&["--bogus"]), ColorChoice::Auto);
    }

    #[test]
    fn help_has_two_examples_one_with_json_and_the_footer() {
        let help = Cli::command().render_help().to_string();
        let examples: Vec<_> = help
            .lines()
            .filter(|l| l.trim_start().starts_with("steelbore "))
            .collect();
        assert!(examples.len() >= 2, "{help}");
        assert!(examples.iter().any(|l| l.contains("--json")));
        assert!(help.contains("Maintained by Mohamed Hammad"));
        assert!(help.contains("https://github.com/Spacecraft-Software/Steelbore-cli"));
    }
}
