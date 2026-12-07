// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The argument surface: the CLI Standard §3 global flags (SBC-SRS-001) and
//! the help text (SBC-SRS-012).

use std::ffi::OsString;

use clap::{ArgAction, Args, Parser, ValueEnum};
use steelbore_core::{ColorChoice, Format, OutputFlags, RenderOptions};

/// Examples and footer for `--help`. Every subcommand's help carries at
/// least two examples, one with `--json`, and ends with the project URL and
/// the maintainer (CLI Standard §3).
const AFTER_HELP: &str = concat!(
    "Examples:\n",
    "  steelbore --version\n",
    "  steelbore --version --json\n",
    "\n",
    "Pre-release: no commands are implemented yet.\n",
    "\n",
    env!("CARGO_PKG_HOMEPAGE"),
    "\n",
    "Maintained by ",
    env!("CARGO_PKG_AUTHORS"),
);

/// `steelbore`: one front door to Steelbore OS's own commands and the
/// Spacecraft Software tools.
#[derive(Debug, Parser)]
#[command(
    name = "steelbore",
    disable_version_flag = true,
    disable_help_subcommand = true,
    after_help = AFTER_HELP,
)]
pub struct Cli {
    /// The flags every Spacecraft Software CLI accepts.
    #[command(flatten)]
    pub global: GlobalArgs,

    /// Print the version, maintainer and project URL.
    #[arg(long, global = true)]
    pub version: bool,

    /// A command and its arguments. None is implemented yet.
    #[arg(
        value_name = "COMMAND",
        trailing_var_arg = true,
        allow_hyphen_values = false
    )]
    pub command: Vec<OsString>,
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

/// The output format a raw argument list asks for, read before parsing so
/// that a parse error is reported in the format the caller wanted.
pub fn prescan_format(args: &[OsString]) -> Option<Format> {
    let mut iter = args.iter().filter_map(|a| a.to_str());
    let mut found = None;
    while let Some(arg) = iter.next() {
        if arg == "--" {
            break;
        } else if arg == "--json" {
            found = Some(Format::Json);
        } else if let Some(value) = arg.strip_prefix("--format=") {
            found = Format::parse(value).or(found);
        } else if arg == "--format" {
            found = iter.next().and_then(Format::parse).or(found);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use clap::{CommandFactory, Parser};
    use steelbore_core::Format;

    use super::{Cli, prescan_format};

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
    fn prescan_finds_the_requested_format() {
        assert_eq!(
            prescan_format(&args(&["--bogus", "--json"])),
            Some(Format::Json)
        );
        assert_eq!(
            prescan_format(&args(&["--format", "csv", "x"])),
            Some(Format::Csv)
        );
        assert_eq!(
            prescan_format(&args(&["--format=yaml"])),
            Some(Format::Yaml)
        );
        assert_eq!(prescan_format(&args(&["--", "--json"])), None);
        assert_eq!(prescan_format(&args(&["--format", "nope"])), None);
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
