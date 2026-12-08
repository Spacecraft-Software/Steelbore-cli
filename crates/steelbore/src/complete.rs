// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shell completion (SBC-SRS-027, SBC-SRS-028; PLAN P-025).
//!
//! The scripts `completion` prints hold no command names. Each one hands
//! the words typed so far to `steelbore __complete -- <words…>` and offers
//! what comes back, so a drop-in installed after the script was written
//! completes at once. All the knowledge is here, in [`candidates`], and is
//! tested without a shell.
//!
//! Ion is the exception: its completer offers command names and paths and
//! has no hook for one command's words, so `completion ion` reports that
//! instead of printing a script that would do nothing.

use clap::{ArgAction, CommandFactory, ValueEnum};
use steelbore_core::Registry;

use crate::cli::{Cli, Shell};

/// The Bash script.
const BASH: &str = include_str!("completions/steelbore.bash");
/// The Zsh script.
const ZSH: &str = include_str!("completions/steelbore.zsh");
/// The Fish script.
const FISH: &str = include_str!("completions/steelbore.fish");
/// The Nushell script.
const NUSHELL: &str = include_str!("completions/steelbore.nu");

/// The completion script for `shell`, or `None` for a shell that offers no
/// way to complete one command's words.
pub const fn script(shell: Shell) -> Option<&'static str> {
    match shell {
        Shell::Bash => Some(BASH),
        Shell::Zsh => Some(ZSH),
        Shell::Fish => Some(FISH),
        Shell::Nushell => Some(NUSHELL),
        Shell::Ion => None,
    }
}

/// The name `completion` and its documentation use for `shell`.
pub fn shell_name(shell: Shell) -> String {
    shell
        .to_possible_value()
        .map_or_else(String::new, |v| v.get_name().to_owned())
}

/// The candidates for the last of `words`, sorted and each once.
///
/// `words` are the words after `steelbore`; the last is the one being
/// typed, empty when a new word starts. Flags and their values among the
/// earlier words are passed over, so `steelbore --json command g` still
/// completes `get`.
pub fn candidates(registry: &Registry, words: &[String]) -> Vec<String> {
    let (current, before) = match words.split_last() {
        Some((current, before)) => (current.as_str(), before),
        None => ("", &[][..]),
    };
    let mut root = Cli::command();
    root.build();
    let flags = Flags::of(&root);

    // After `--` no word is a flag, so neither flags nor their values are
    // offered.
    let separated = before.iter().any(|w| w == "--");
    // A flag's value: `--format j` offers the formats.
    if let Some(values) = before
        .last()
        .filter(|_| !separated)
        .and_then(|p| flags.values_of(p))
    {
        return finish(values.into_iter().filter(|v| v.starts_with(current)));
    }
    // The same value attached: `--format=j` offers `--format=json`.
    if let Some((flag, partial)) = current.split_once('=').filter(|_| !separated) {
        let values = flags.values_of(flag).unwrap_or_default();
        return finish(
            values
                .into_iter()
                .filter(|v| v.starts_with(partial))
                .map(|v| format!("{flag}={v}")),
        );
    }
    let path = positional(before, &flags);

    if current.starts_with('-') && !separated {
        let leaf = leaf_flags(&root, &path);
        return finish(
            flags
                .global
                .iter()
                .chain(leaf.iter())
                .filter(|f| f.starts_with(current))
                .cloned(),
        );
    }

    let words: Vec<&str> = path.iter().map(String::as_str).collect();
    let found = match words.as_slice() {
        ["completion"] => Shell::value_variants()
            .iter()
            .map(|&s| shell_name(s))
            .filter(|s| s.starts_with(current))
            .collect(),
        // These take a command's name, which may be several words.
        // `command get` finds internal helpers too; `schema` covers only
        // the listed commands.
        ["command", "get", rest @ ..] | ["explain", rest @ ..] => next_words(
            registry.entries().iter().map(|e| e.manifest.name.as_str()),
            rest,
            current,
        ),
        ["schema", rest @ ..] => next_words(
            registry.listed(false).map(|e| e.manifest.name.as_str()),
            rest,
            current,
        ),
        _ => next_words(
            registry.listed(false).map(|e| e.manifest.name.as_str()),
            &words,
            current,
        ),
    };
    finish(found.into_iter())
}

/// The next word of every name that begins with `typed`, when that word
/// begins with `current`.
fn next_words<'a>(
    names: impl Iterator<Item = &'a str>,
    typed: &[&str],
    current: &str,
) -> Vec<String> {
    names
        .filter_map(|name| {
            let parts: Vec<&str> = name.split(' ').collect();
            let next = parts.get(typed.len())?;
            (parts.get(..typed.len()) == Some(typed) && next.starts_with(current))
                .then(|| (*next).to_owned())
        })
        .collect()
}

/// `words` without flags and flag values.
fn positional(words: &[String], flags: &Flags) -> Vec<String> {
    let mut kept = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if word == "--" {
            kept.extend(words.by_ref().cloned());
            break;
        }
        if flags.takes_value(word) {
            words.next();
        } else if !word.starts_with('-') {
            kept.push(word.clone());
        }
    }
    kept
}

/// The flags of the builtin named by the leading words of `path`, beyond
/// the global ones. The path is followed through the parsed tree, so a
/// hidden spelling already typed (`commands`) finds its flags too.
fn leaf_flags(root: &clap::Command, path: &[String]) -> Vec<String> {
    let mut cmd = root;
    for word in path {
        match cmd.find_subcommand(word) {
            Some(sub) => cmd = sub,
            None => break,
        }
    }
    if std::ptr::eq(cmd, root) {
        return Vec::new();
    }
    cmd.get_arguments()
        .filter(|a| !a.is_global_set())
        .flat_map(flag_names)
        .collect()
}

/// `--long` and `-s`, whichever the argument has.
fn flag_names(arg: &clap::Arg) -> Vec<String> {
    let long = arg.get_long().map(|l| format!("--{l}"));
    let short = arg.get_short().map(|s| format!("-{s}"));
    long.into_iter().chain(short).collect()
}

/// Sorted and each once.
fn finish(found: impl Iterator<Item = String>) -> Vec<String> {
    let mut found: Vec<String> = found.collect();
    found.sort();
    found.dedup();
    found
}

/// The global flags, as completion needs them.
struct Flags {
    /// Every global long flag, with `--help`.
    global: Vec<String>,
    /// The global flags that take a value, with the values they accept
    /// (empty when any value is accepted).
    valued: Vec<(String, Vec<String>)>,
}

impl Flags {
    fn of(root: &clap::Command) -> Self {
        let mut global = vec!["--help".to_owned()];
        let mut valued = Vec::new();
        for arg in root.get_arguments() {
            if let Some(short) = arg.get_short() {
                global.push(format!("-{short}"));
            }
            let Some(long) = arg.get_long() else { continue };
            let name = format!("--{long}");
            if matches!(arg.get_action(), ArgAction::Set | ArgAction::Append) {
                let accepted = arg
                    .get_possible_values()
                    .iter()
                    .filter(|v| !v.is_hide_set())
                    .map(|v| v.get_name().to_owned())
                    .collect();
                valued.push((name.clone(), accepted));
            }
            global.push(name);
        }
        Self { global, valued }
    }

    /// Whether `word` is a flag whose value is the next word.
    fn takes_value(&self, word: &str) -> bool {
        self.valued.iter().any(|(name, _)| name == word)
    }

    /// The values `word` accepts as a flag, when it takes one.
    fn values_of(&self, word: &str) -> Option<Vec<String>> {
        self.valued
            .iter()
            .find(|(name, _)| name == word)
            .map(|(_, values)| values.clone())
    }
}

#[cfg(test)]
mod tests {
    use steelbore_core::{Group, Kind, Manifest, Registry};

    use super::{Shell, candidates, script};
    use crate::registry_cmd::{builtins, reserved_words};

    fn registry() -> Registry {
        let tool = |name: &str, kind: Kind, group: Group| Manifest {
            schema: 1,
            name: name.to_owned(),
            summary: "A tool".to_owned(),
            kind,
            group,
            exec: if kind == Kind::External {
                vec!["true".to_owned()]
            } else {
                Vec::new()
            },
            aliases: Vec::new(),
            flavors: vec!["*".to_owned()],
            mutates: false,
            privileged: false,
            describes: false,
            owner: "test".to_owned(),
            docs_url: None,
            examples: Vec::new(),
        };
        let mut all = builtins();
        all.push(tool("vacuum", Kind::External, Group::Tool));
        all.push(tool("net wifi", Kind::Provider, Group::Flavor));
        all.push(tool("bt-state", Kind::Internal, Group::Internal));
        Registry::load(all, &reserved_words(), &[]).0
    }

    fn complete(line: &[&str]) -> Vec<String> {
        let words: Vec<String> = line.iter().map(|&w| w.to_owned()).collect();
        candidates(&registry(), &words)
    }

    /// Verifies: SBC-SRS-028
    #[test]
    fn the_first_word_offers_builtins_and_drop_ins() {
        let first = complete(&[""]);
        for name in [
            "command",
            "completion",
            "describe",
            "schema",
            "vacuum",
            "net",
        ] {
            assert!(first.iter().any(|c| c == name), "{name} missing: {first:?}");
        }
        assert!(!first.iter().any(|c| c == "bt-state"), "internal offered");
        assert!(!first.iter().any(|c| c.starts_with("__")), "hidden offered");
        assert_eq!(complete(&["co"]), ["command", "completion"]);
    }

    #[test]
    fn later_words_follow_multi_word_names() {
        assert_eq!(complete(&["command", ""]), ["get", "list"]);
        assert_eq!(complete(&["net", "w"]), ["wifi"]);
        assert_eq!(complete(&["--json", "command", "g"]), ["get"]);
        assert_eq!(complete(&["vacuum", ""]), Vec::<String>::new());
    }

    #[test]
    fn name_arguments_complete_every_command_internal_included() {
        assert_eq!(complete(&["command", "get", "bt"]), ["bt-state"]);
        assert_eq!(complete(&["schema", "command", ""]), ["get", "list"]);
        assert_eq!(complete(&["explain", "va"]), ["vacuum"]);
        assert_eq!(complete(&["schema", "bt"]), Vec::<String>::new());
    }

    #[test]
    fn flags_and_their_values_complete() {
        let flags = complete(&["command", "list", "--"]);
        assert!(flags.iter().any(|f| f == "--all"), "{flags:?}");
        assert!(flags.iter().any(|f| f == "--json"), "{flags:?}");
        assert!(!complete(&["describe", "--"]).iter().any(|f| f == "--all"));
        // A hidden spelling already typed finds its own flags.
        assert_eq!(
            complete(&["commands", "--a"]),
            ["--absolute-time", "--accessible", "--all"]
        );
        let short = complete(&["-"]);
        for flag in ["-v", "-q", "-0", "--json"] {
            assert!(short.iter().any(|f| f == flag), "{flag}: {short:?}");
        }
        assert_eq!(
            complete(&["--format=j"]),
            ["--format=json", "--format=jsonl"]
        );
        assert_eq!(complete(&["--", "--format=j"]), Vec::<String>::new());
        assert_eq!(complete(&["--format", "j"]), ["json", "jsonl"]);
        assert_eq!(complete(&["--color", ""]), ["always", "auto", "never"]);
        assert_eq!(complete(&["--format", "yaml", "des"]), ["describe"]);
        assert_eq!(complete(&["--", "--format", ""]), Vec::<String>::new());
        assert_eq!(complete(&["--", "--"]), Vec::<String>::new());
    }

    #[test]
    fn completion_offers_the_shells_and_ion_has_no_script() {
        assert_eq!(
            complete(&["completion", ""]),
            ["bash", "fish", "ion", "nushell", "zsh"]
        );
        assert!(script(Shell::Ion).is_none());
        for shell in [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::Nushell] {
            let text = script(shell).expect("a script");
            assert!(text.contains("__complete --"), "{shell:?}");
        }
    }
}
