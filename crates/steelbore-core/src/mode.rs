// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Output-mode detection: the CLI Standard §5 cascade (SBC-SRS-002, 003),
//! colour precedence (SBC-SRS-016), accessible mode (SBC-SRS-014) and the
//! severity floor.

use std::fmt;

use crate::diagnostic::Severity;
use crate::env::Environment;

/// A structured output format a caller can ask for with `--format`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// One JSON document in the §6 envelope.
    Json,
    /// One JSON record per line; the envelope's metadata is the first line.
    Jsonl,
    /// YAML. Written in flow style, which is the JSON text: every JSON
    /// document is a valid YAML 1.2 document.
    Yaml,
    /// RFC 4180 CSV of the data records.
    Csv,
    /// The full-screen explorer. It never opens for an agent or off a
    /// terminal, and until a command offers one it falls back to JSON.
    Explore,
}

impl Format {
    /// Every format, in the order `--help` lists them.
    pub const ALL: [Self; 5] = [
        Self::Json,
        Self::Jsonl,
        Self::Yaml,
        Self::Csv,
        Self::Explore,
    ];

    /// The name `--format` takes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Jsonl => "jsonl",
            Self::Yaml => "yaml",
            Self::Csv => "csv",
            Self::Explore => "explore",
        }
    }

    /// Parses a `--format` value; `None` for an unknown name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The `--color` choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorChoice {
    /// Colour when the environment allows it and stdout is a terminal.
    #[default]
    Auto,
    /// Colour even off a terminal (`FORCE_COLOR` also asks for this).
    Always,
    /// No colour (`--no-color`).
    Never,
}

/// How a command writes its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    /// Text for a person at a terminal.
    Human,
    /// A structured format for a program.
    Machine(Format),
}

impl OutputMode {
    /// Whether this mode is for a program, not a person.
    #[must_use]
    pub const fn is_machine(self) -> bool {
        matches!(self, Self::Machine(_))
    }
}

/// The global flags that decide how output looks, before resolution.
#[derive(Debug, Clone, Copy, Default)]
pub struct OutputFlags {
    /// `--format <fmt>`, or `--json`.
    pub format: Option<Format>,
    /// `--color` / `--no-color`.
    pub color: ColorChoice,
    /// `--quiet`: errors only on stderr.
    pub quiet: bool,
    /// `--verbose`: everything on stderr.
    pub verbose: bool,
    /// `--accessible` (`Some(true)`) or `--no-accessible` (`Some(false)`).
    pub accessible: Option<bool>,
}

/// Why `--format explore` gave way to JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExploreFallback {
    /// An agent is driving the process.
    Agent,
    /// stdout is not a terminal, or `TERM` is `dumb`.
    NotATerminal,
    /// The command has no explorer view yet.
    Unavailable,
}

impl ExploreFallback {
    /// The machine-readable reason, as the diagnostic's `reason` field.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Agent => "agent_detected",
            Self::NotATerminal => "not_a_terminal",
            Self::Unavailable => "not_implemented",
        }
    }
}

/// The resolved output settings every command writes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Output {
    /// Human or machine, and which format.
    pub mode: OutputMode,
    /// Whether ANSI colour may be written.
    pub color: bool,
    /// Accessible mode: linear output, no cursor movement, no animation.
    pub accessible: bool,
    /// The lowest severity written to stderr.
    pub floor: Severity,
    /// Whether the command may ask the user a question.
    pub interactive: bool,
    /// Set when `--format explore` was asked for and JSON is written
    /// instead; the caller reports it as a warning.
    pub explore_fallback: Option<ExploreFallback>,
}

impl Output {
    /// Resolves the settings from the flags and the environment.
    ///
    /// Output mode follows the CLI Standard §5 cascade, first match wins:
    /// an explicit format flag; an agent (`AI_AGENT`/`AGENT` non-empty) or a
    /// truthy `CI`; a terminal on stdout (human); otherwise JSON.
    #[must_use]
    pub fn resolve(flags: &OutputFlags, env: &Environment) -> Self {
        let automated = env.agent_detected() || env.ci_detected();
        let dumb = env.var("TERM") == Some("dumb");

        let mut explore_fallback = None;
        let mode = match flags.format {
            Some(Format::Explore) => {
                // No command has an explorer view yet (PLAN M1); once one
                // does, this branch opens it when none of these hold.
                explore_fallback = Some(if env.agent_detected() {
                    ExploreFallback::Agent
                } else if !env.stdout_is_terminal() || dumb {
                    ExploreFallback::NotATerminal
                } else {
                    ExploreFallback::Unavailable
                });
                OutputMode::Machine(Format::Json)
            }
            Some(format) => OutputMode::Machine(format),
            None if automated => OutputMode::Machine(Format::Json),
            None if env.stdout_is_terminal() => OutputMode::Human,
            None => OutputMode::Machine(Format::Json),
        };

        let accessible = flags
            .accessible
            .unwrap_or_else(|| env.is_truthy("SPACECRAFT_A11Y"));

        Self {
            mode,
            color: !mode.is_machine() && color_allowed(flags.color, env, dumb),
            accessible,
            floor: floor(*flags, env),
            interactive: !mode.is_machine()
                && !automated
                && env.stdin_is_terminal()
                && env.stdout_is_terminal(),
            explore_fallback,
        }
    }
}

/// Colour precedence: the flag, then `FORCE_COLOR` (on or off), `NO_COLOR`,
/// `CLICOLOR=0` and `TERM=dumb`, then whether stdout is a terminal.
fn color_allowed(choice: ColorChoice, env: &Environment, dumb: bool) -> bool {
    match choice {
        ColorChoice::Never => false,
        ColorChoice::Always => true,
        ColorChoice::Auto => {
            // FORCE_COLOR carries a value, as in Node.js and chalk: a truthy
            // one forces colour on, and `0` or `false` forces it off even at
            // a terminal. An empty value is ignored.
            if env.is_set("FORCE_COLOR") {
                env.is_truthy("FORCE_COLOR")
            } else if env.is_set("NO_COLOR") || env.var("CLICOLOR") == Some("0") || dumb {
                false
            } else {
                env.stdout_is_terminal()
            }
        }
    }
}

/// The severity floor: flags beat detection (CLI Standard diagnostics §4).
fn floor(flags: OutputFlags, env: &Environment) -> Severity {
    if flags.quiet {
        Severity::Error
    } else if flags.verbose {
        Severity::Info
    } else if env.agent_detected() {
        Severity::Warn
    } else {
        Severity::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::{ColorChoice, ExploreFallback, Format, Output, OutputFlags, OutputMode};
    use crate::diagnostic::Severity;
    use crate::env::Environment;

    fn resolve(flags: OutputFlags, env: &Environment) -> Output {
        Output::resolve(&flags, env)
    }

    #[test]
    fn explicit_format_wins_over_everything() {
        let env = Environment::empty()
            .with_var("AI_AGENT", "x")
            .with_terminals(true, true);
        let flags = OutputFlags {
            format: Some(Format::Csv),
            ..OutputFlags::default()
        };
        assert_eq!(resolve(flags, &env).mode, OutputMode::Machine(Format::Csv));
    }

    #[test]
    fn agent_and_ci_select_json_without_colour_or_prompt() {
        for env in [
            Environment::empty().with_var("AI_AGENT", "claude-code_2-1-218_agent"),
            Environment::empty().with_var("AGENT", "codex"),
            Environment::empty().with_var("CI", "true"),
        ] {
            let out = resolve(OutputFlags::default(), &env.with_terminals(true, true));
            assert_eq!(out.mode, OutputMode::Machine(Format::Json));
            assert!(!out.color);
            assert!(!out.interactive);
        }
    }

    #[test]
    fn terminal_is_human_and_pipe_is_json() {
        let tty = Environment::empty().with_terminals(true, true);
        let out = resolve(OutputFlags::default(), &tty);
        assert_eq!(out.mode, OutputMode::Human);
        assert!(out.color);
        assert!(out.interactive);

        let piped = Environment::empty().with_terminals(true, false);
        assert_eq!(
            resolve(OutputFlags::default(), &piped).mode,
            OutputMode::Machine(Format::Json)
        );
    }

    #[test]
    fn no_color_and_the_flag_turn_colour_off() {
        let tty = Environment::empty().with_terminals(true, true);
        assert!(
            !resolve(
                OutputFlags::default(),
                &tty.clone().with_var("NO_COLOR", "1")
            )
            .color
        );
        let never = OutputFlags {
            color: ColorChoice::Never,
            ..OutputFlags::default()
        };
        assert!(!resolve(never, &tty).color);
        // FORCE_COLOR=0 is off, so NO_COLOR still wins over it.
        let forced_off = tty
            .clone()
            .with_var("NO_COLOR", "1")
            .with_var("FORCE_COLOR", "0");
        assert!(!resolve(OutputFlags::default(), &forced_off).color);
        assert!(
            resolve(
                OutputFlags::default(),
                &tty.clone().with_var("FORCE_COLOR", "1")
            )
            .color
        );
        // FORCE_COLOR=0 turns colour off at a terminal on its own.
        assert!(
            !resolve(
                OutputFlags::default(),
                &tty.clone().with_var("FORCE_COLOR", "0")
            )
            .color
        );
        // NO_COLOR is presence-based too: an empty value does not count.
        assert!(resolve(OutputFlags::default(), &tty.with_var("NO_COLOR", "")).color);
    }

    #[test]
    fn explore_never_opens_for_an_agent() {
        let flags = OutputFlags {
            format: Some(Format::Explore),
            ..OutputFlags::default()
        };
        let env = Environment::empty()
            .with_var("AGENT", "x")
            .with_terminals(true, true);
        let out = resolve(flags, &env);
        assert_eq!(out.mode, OutputMode::Machine(Format::Json));
        assert_eq!(out.explore_fallback, Some(ExploreFallback::Agent));
    }

    #[test]
    fn floor_follows_flags_then_agent() {
        let agent = Environment::empty().with_var("AI_AGENT", "x");
        assert_eq!(
            resolve(OutputFlags::default(), &agent).floor,
            Severity::Warn
        );
        let quiet = OutputFlags {
            quiet: true,
            ..OutputFlags::default()
        };
        assert_eq!(resolve(quiet, &agent).floor, Severity::Error);
        let verbose = OutputFlags {
            verbose: true,
            ..OutputFlags::default()
        };
        assert_eq!(resolve(verbose, &agent).floor, Severity::Info);
        assert_eq!(
            resolve(OutputFlags::default(), &Environment::empty()).floor,
            Severity::Ok
        );
    }

    #[test]
    fn accessible_mode_from_flag_or_environment() {
        let env = Environment::empty().with_var("SPACECRAFT_A11Y", "1");
        assert!(resolve(OutputFlags::default(), &env).accessible);
        let off = OutputFlags {
            accessible: Some(false),
            ..OutputFlags::default()
        };
        assert!(!resolve(off, &env).accessible);
        assert!(!resolve(OutputFlags::default(), &Environment::empty()).accessible);
    }
}
