// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The registry commands: `command list`, `command get`, `schema` and
//! `describe` (PLAN P-022 to P-024).
//!
//! `steelbore`'s own commands are read off the clap tree in `crate::cli`:
//! name, summary, examples and parameters all come from the parser itself,
//! so `schema` cannot drift from what the parser accepts (CLI Standard
//! schema-introspection §5). Drop-in commands come from their manifests;
//! one that `describes` itself is asked for its own description, all such
//! tools at once.

use clap::{ArgAction, CommandFactory};
use serde_json::{Map, Value, json};
use steelbore_core::probe::{self, Probe, Question};
use steelbore_core::{
    AppError, Diagnostic, Entry, ErrorCode, Group, Kind, Manifest, Registry, Severity, Source,
    VERSION, WEBSITE,
};

use crate::cli::Cli;

/// The tool's name in command paths.
const TOOL: &str = env!("CARGO_PKG_NAME");

/// Draft 2020-12, as the CLI Standard requires of `schema`.
const JSON_SCHEMA_DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// The hint wherever a command name was not found.
const LIST_HINT: &str = "steelbore command list";

/// What a registry command produced: the data, its text rendering, and the
/// warnings met on the way.
#[derive(Debug)]
pub struct Reply {
    /// The result, for the envelope.
    pub data: Value,
    /// The result as text, one line per entry.
    pub human: Vec<String>,
    /// Warnings to write on stderr before the result.
    pub warnings: Vec<Diagnostic>,
}

/// `steelbore`'s own commands, as manifests: every visible leaf of the clap
/// tree except the catch-all for other words.
pub fn builtins() -> Vec<Manifest> {
    leaves()
        .into_iter()
        .map(|(name, cmd)| Manifest {
            schema: steelbore_core::MANIFEST_SCHEMA,
            summary: cmd.get_about().map(ToString::to_string).unwrap_or_default(),
            examples: examples(&cmd),
            name,
            kind: Kind::Builtin,
            group: Group::Core,
            exec: Vec::new(),
            aliases: Vec::new(),
            flavors: vec!["*".to_owned()],
            mutates: false,
            privileged: false,
            describes: false,
            owner: TOOL.to_owned(),
            docs_url: None,
        })
        .collect()
}

/// The first words steelbore parses itself, hidden spellings included: a
/// drop-in cannot take a name that begins with one.
pub fn reserved_words() -> Vec<String> {
    Cli::command()
        .get_subcommands()
        .flat_map(|s| std::iter::once(s.get_name()).chain(s.get_all_aliases()))
        .map(str::to_owned)
        .collect()
}

/// Visible leaf commands with their space-separated paths.
///
/// The tree is built first, so each leaf carries the global flags it
/// accepts as well as its own.
pub fn leaves() -> Vec<(String, clap::Command)> {
    fn walk(prefix: &str, cmd: &clap::Command, out: &mut Vec<(String, clap::Command)>) {
        for sub in cmd
            .get_subcommands()
            .filter(|s| !s.is_hide_set() && s.get_name() != "help")
        {
            let path = if prefix.is_empty() {
                sub.get_name().to_owned()
            } else {
                format!("{prefix} {}", sub.get_name())
            };
            if sub.has_subcommands() {
                walk(&path, sub, out);
            } else {
                out.push((path, sub.clone()));
            }
        }
    }
    let mut root = Cli::command();
    root.build();
    let mut out = Vec::new();
    walk("", &root, &mut out);
    out
}

/// The example lines of a help page's `after_help`.
fn examples(cmd: &clap::Command) -> Vec<String> {
    cmd.get_after_help()
        .map(|text| {
            text.to_string()
                .lines()
                .map(str::trim)
                .filter(|l| l.starts_with("steelbore "))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The JSON Schema of a builtin's own arguments, usable as an LLM tool's
/// input schema: every property typed, no external references.
fn parameters(cmd: &clap::Command) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    // `--help` and `--version` answer in place of the command, so they are
    // not its parameters. steelbore's `--version` is a plain flag that
    // `main` checks first, so it is left out by name.
    for arg in cmd.get_arguments().filter(|a| {
        !matches!(a.get_action(), ArgAction::Help | ArgAction::Version)
            && a.get_id().as_str() != "version"
    }) {
        let id = arg.get_id().as_str();
        let many = matches!(arg.get_action(), ArgAction::Append)
            || arg.get_num_args().is_some_and(|n| n.max_values() > 1);
        let values: Vec<Value> = arg
            .get_possible_values()
            .iter()
            .map(|v| Value::from(v.get_name()))
            .collect();
        let mut prop = if matches!(arg.get_action(), ArgAction::SetTrue) {
            json!({ "type": "boolean", "default": false })
        } else if many {
            json!({ "type": "array", "items": { "type": "string" } })
        } else if values.is_empty() {
            json!({ "type": "string" })
        } else {
            json!({ "type": "string", "enum": values })
        };
        if let Some(help) = arg.get_help() {
            prop["description"] = Value::from(help.to_string());
        }
        if arg.is_required_set() {
            required.push(Value::from(id));
            if many {
                let least = arg.get_num_args().map_or(1, |n| n.min_values()).max(1);
                prop["minItems"] = Value::from(least);
            }
        }
        properties.insert(id.to_owned(), prop);
    }
    json!({ "type": "object", "properties": properties, "required": required })
}

/// The `parameters` of a command that runs another program: its arguments,
/// passed through unchanged.
fn passthrough_parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "args": {
                "type": "array",
                "items": { "type": "string" },
                "description": "Arguments passed to the command unchanged"
            }
        },
        "required": []
    })
}

/// The `data` shape of each builtin's JSON output.
fn output_schema(name: &str) -> Value {
    let summary_row = json!({
        "type": "object",
        "properties": {
            "name": { "type": "string" },
            "summary": { "type": "string" },
            "kind": { "type": "string" },
            "group": { "type": "string" },
            "owner": { "type": "string" },
            "mutates": { "type": "boolean" },
            "privileged": { "type": "boolean" }
        }
    });
    match name {
        "command list" => json!({ "type": "array", "items": summary_row }),
        "schema" => json!({ "type": "array", "items": { "type": "object" } }),
        "completion" => json!({
            "type": "object",
            "properties": {
                "shell": { "type": "string" },
                "script": { "type": "string" }
            }
        }),
        _ => json!({ "type": "object" }),
    }
}

/// The exit codes each builtin can return.
fn exit_codes(name: &str) -> Value {
    let mut codes = json!({
        "0": "SUCCESS",
        "1": "FAILURE — the result could not be written",
        "2": "USAGE_ERROR — invalid arguments"
    });
    if matches!(name, "command get" | "schema") {
        codes["3"] = Value::from("NOT_FOUND — no command by that name");
    }
    codes
}

/// The full command path as a caller types it.
fn full_name(m: &Manifest) -> String {
    format!("{TOOL} {}", m.name)
}

/// Whether a command that runs elsewhere can be asked to describe itself.
fn askable(m: &Manifest) -> bool {
    m.describes && !m.exec.is_empty()
}

/// A warning for every manifest the registry skipped.
pub fn load_warnings(warnings: &[steelbore_core::LoadWarning], command: &str) -> Vec<Diagnostic> {
    warnings
        .iter()
        .map(|w| {
            Diagnostic::new(
                Severity::Warn,
                "MANIFEST_SKIPPED",
                format!("skipped {}: {}", w.file.display(), w.message),
                command,
            )
            .with_field("file", w.file.display().to_string())
        })
        .collect()
}

fn ask_failed(m: &Manifest, reason: &str, command: &str) -> Diagnostic {
    Diagnostic::new(
        Severity::Warn,
        "TOOL_DESCRIBE_FAILED",
        format!("`{}` did not describe itself: {reason}", m.name),
        command,
    )
    .with_field("tool", m.name.clone())
}

/// Asks every askable entry the same question at once. The answers line up
/// with `entries`; an entry that is not askable gets `None`.
fn ask_all(
    entries: &[&Entry],
    probe: &dyn Probe,
    question: Question,
    command: &str,
    warnings: &mut Vec<Diagnostic>,
) -> Vec<Option<Value>> {
    let asked: Vec<&Entry> = entries
        .iter()
        .copied()
        .filter(|e| askable(&e.manifest))
        .collect();
    let execs: Vec<&[String]> = asked.iter().map(|e| e.manifest.exec.as_slice()).collect();
    let mut answers = probe::query_all(probe, &execs, question).into_iter();
    entries
        .iter()
        .map(|e| {
            if !askable(&e.manifest) {
                return None;
            }
            match answers.next() {
                Some(Ok(value)) => Some(value),
                Some(Err(reason)) => {
                    warnings.push(ask_failed(&e.manifest, &reason, command));
                    None
                }
                None => None,
            }
        })
        .collect()
}

/// `command list [--all]` (SBC-SRS-023, SBC-SRS-024).
pub fn list(registry: &Registry, all: bool) -> Reply {
    let rows: Vec<&Entry> = registry.listed(all).collect();
    let data = rows
        .iter()
        .map(|e| {
            let m = &e.manifest;
            json!({
                "name": m.name,
                "summary": m.summary,
                "kind": m.kind.name(),
                "group": m.group.name(),
                "owner": m.owner,
                "mutates": m.mutates,
                "privileged": m.privileged,
            })
        })
        .collect();
    let width = rows
        .iter()
        .map(|e| e.manifest.name.len())
        .max()
        .unwrap_or(0);
    let mut human = Vec::new();
    for group in Group::ALL {
        let members: Vec<&&Entry> = rows.iter().filter(|e| e.manifest.group == group).collect();
        if members.is_empty() {
            continue;
        }
        if !human.is_empty() {
            human.push(String::new());
        }
        human.push(format!("{}:", heading(group)));
        for e in members {
            human.push(format!(
                "  {:<width$}  {}",
                e.manifest.name, e.manifest.summary
            ));
        }
    }
    Reply {
        data: Value::Array(data),
        human,
        warnings: Vec::new(),
    }
}

const fn heading(group: Group) -> &'static str {
    match group {
        Group::Core => "Core",
        Group::Flavor => "Flavor",
        Group::Tool => "Tools",
        Group::Game => "Games",
        Group::Internal => "Internal",
    }
}

/// `command get <name>` (SBC-SRS-025, SBC-SRS-026).
///
/// # Errors
///
/// `NOT_FOUND` when no command has that name or alias.
pub fn get(
    registry: &Registry,
    words: &[String],
    probe: &dyn Probe,
    command: &str,
) -> Result<Reply, Box<AppError>> {
    let name = words.join(" ");
    let entry = registry.find(&name).ok_or_else(|| {
        Box::new(AppError::new(
            ErrorCode::NotFound,
            format!("no command named `{name}`"),
            LIST_HINT,
            command,
        ))
    })?;
    let m = &entry.manifest;
    let mut warnings = Vec::new();
    let description = ask_all(&[entry], probe, Question::Describe, command, &mut warnings)
        .pop()
        .flatten();
    let mut data = json!({
        "name": m.name,
        "summary": m.summary,
        "kind": m.kind.name(),
        "group": m.group.name(),
        "owner": m.owner,
        "source": entry.source.to_string(),
        "flavors": m.flavors,
        "mutates": m.mutates,
        "privileged": m.privileged,
        "describes": m.describes,
        "examples": m.examples,
    });
    if !m.exec.is_empty() {
        data["exec"] = json!(m.exec);
    }
    if let Some(url) = &m.docs_url {
        data["docs_url"] = Value::from(url.clone());
    }
    if let Some(description) = description {
        data["description"] = description;
    }
    let mut human = vec![
        format!("{}: {}", full_name(m), m.summary),
        format!("kind: {}", m.kind.name()),
        format!("group: {}", m.group.name()),
        format!("owner: {}", m.owner),
        format!("source: {}", entry.source),
    ];
    if !m.exec.is_empty() {
        human.push(format!("runs: {}", m.exec.join(" ")));
    }
    if m.mutates {
        human.push("mutates: yes".to_owned());
    }
    if m.privileged {
        human.push("privileged: yes".to_owned());
    }
    if let Some(url) = &m.docs_url {
        human.push(format!("docs: {url}"));
    }
    if !m.examples.is_empty() {
        human.push("examples:".to_owned());
        human.extend(m.examples.iter().map(|e| format!("  {e}")));
    }
    if let Some(description) = data.get("description") {
        // The tool's own words, as it gave them; JSON escapes any control
        // character it may contain.
        human.push("description (from the tool):".to_owned());
        let text = serde_json::to_string_pretty(description).unwrap_or_default();
        human.extend(text.lines().map(|l| format!("  {l}")));
    }
    Ok(Reply {
        data,
        human,
        warnings,
    })
}

/// The entries `schema` and `describe` cover: every command but internal
/// helpers (SBC-SRS-010, SBC-SRS-011).
fn surface(registry: &Registry) -> Vec<&Entry> {
    registry.listed(false).collect()
}

/// `schema [<path>…]` (SBC-SRS-010).
///
/// # Errors
///
/// `NOT_FOUND` when no command lies under `path`.
pub fn schema(
    registry: &Registry,
    path: &[String],
    probe: &dyn Probe,
    command: &str,
) -> Result<Reply, Box<AppError>> {
    let prefix = path.join(" ");
    let entries: Vec<&Entry> = surface(registry)
        .into_iter()
        .filter(|e| {
            prefix.is_empty()
                || e.manifest.name == prefix
                || e.manifest.name.starts_with(&format!("{prefix} "))
        })
        .collect();
    if entries.is_empty() {
        return Err(Box::new(AppError::new(
            ErrorCode::NotFound,
            format!("no command under `{prefix}`"),
            LIST_HINT,
            command,
        )));
    }
    let builtin: Vec<(String, clap::Command)> = leaves();
    let mut warnings = Vec::new();
    let answers = ask_all(&entries, probe, Question::Schema, command, &mut warnings);
    let data: Vec<Value> = entries
        .iter()
        .zip(answers)
        .map(|(e, answer)| {
            let m = &e.manifest;
            let clap_cmd = builtin.iter().find(|(name, _)| *name == m.name);
            let mut doc = json!({
                "$schema": JSON_SCHEMA_DIALECT,
                "command": full_name(m),
                "description": m.summary,
                "kind": m.kind.name(),
                "parameters": clap_cmd.map_or_else(passthrough_parameters, |(_, c)| parameters(c)),
                "output_schema": if clap_cmd.is_some() { output_schema(&m.name) } else { json!({}) },
                "exit_codes": if clap_cmd.is_some() { exit_codes(&m.name) } else { json!({}) },
                "examples": m.examples.iter().map(|c| json!({ "command": c })).collect::<Vec<_>>(),
                "supports_json": e.source == Source::Builtin || m.describes || m.kind == Kind::Provider,
                "supports_dry_run": m.mutates,
                "idempotent": !m.mutates,
                "destructive": m.mutates,
            });
            if let Some(answer) = answer {
                doc["tool_schema"] = answer;
            }
            doc
        })
        .collect();
    let human = data
        .iter()
        .map(|d| serde_json::to_string_pretty(d).unwrap_or_default())
        .collect();
    Ok(Reply {
        data: Value::Array(data),
        human,
        warnings,
    })
}

/// `describe` (SBC-SRS-011): the compact manifest an agent reads first.
pub fn describe(registry: &Registry, probe: &dyn Probe, command: &str) -> Reply {
    let entries = surface(registry);
    let mut warnings = Vec::new();
    let answers = ask_all(&entries, probe, Question::Describe, command, &mut warnings);
    let commands: Vec<Value> = entries
        .iter()
        .zip(answers)
        .map(|(e, answer)| {
            let m = &e.manifest;
            let mut row = json!({
                "name": full_name(m),
                "description": m.summary,
                "kind": m.kind.name(),
                "group": m.group.name(),
                "supports_json": e.source == Source::Builtin || m.describes || m.kind == Kind::Provider,
                "supports_dry_run": m.mutates,
                "idempotent": !m.mutates,
                "destructive": m.mutates,
            });
            if let Some(answer) = answer {
                row["tool"] = answer;
            }
            row
        })
        .collect();
    let human = entries
        .iter()
        .map(|e| format!("{}  {}", full_name(&e.manifest), e.manifest.summary))
        .collect();
    let data = json!({
        "tool": TOOL,
        "version": VERSION,
        "description": Cli::command().get_about().map(ToString::to_string),
        "license": env!("CARGO_PKG_LICENSE"),
        "homepage": WEBSITE,
        "commands": commands,
        "global_flags": global_flags(),
        "output_formats": steelbore_core::Format::ALL.map(steelbore_core::Format::name),
        "mcp_available": false,
        "schema_command": format!("{TOOL} schema"),
        "context_files": ["CLAUDE.md", "AGENTS.md", "SKILL.md", "CONTRIBUTING.md"],
    });
    Reply {
        data,
        human,
        warnings,
    }
}

/// Every global flag's long form, read off the parser.
fn global_flags() -> Vec<String> {
    let mut flags: Vec<String> = Cli::command()
        .get_arguments()
        .flat_map(|a| {
            a.get_long()
                .into_iter()
                .chain(a.get_visible_aliases().unwrap_or_default())
                .map(|l| format!("--{l}"))
        })
        .collect();
    flags.push("--help".to_owned());
    flags
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::{Value, json};
    use steelbore_core::probe::{Probe, Question};
    use steelbore_core::{Group, Kind, Manifest, Registry};

    use super::{builtins, describe, get, list, schema};

    /// Answers every question with the tool's name and the question.
    struct FakeProbe(AtomicUsize);

    impl Probe for FakeProbe {
        fn ask(&self, exec: &[String], question: Question) -> Result<Value, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            if exec[0] == "broken" {
                return Err("exit status 1".to_owned());
            }
            Ok(json!({ "tool": exec[0], "asked": question.verb() }))
        }
    }

    fn probe() -> FakeProbe {
        FakeProbe(AtomicUsize::new(0))
    }

    fn tool(name: &str, describes: bool, group: Group, kind: Kind) -> Manifest {
        let mut m = builtins().remove(0);
        m.name = name.to_owned();
        m.summary = format!("The {name} tool");
        m.kind = kind;
        m.group = group;
        m.exec = if kind == Kind::External {
            vec![name.to_owned()]
        } else {
            Vec::new()
        };
        m.describes = describes;
        m.owner = name.to_owned();
        m.examples = Vec::new();
        m
    }

    fn registry() -> Registry {
        let mut all = builtins();
        all.push(tool("vacuum", true, Group::Tool, Kind::External));
        all.push(tool("broken", true, Group::Tool, Kind::External));
        all.push(tool("plain", false, Group::Tool, Kind::External));
        all.push(tool("bt-state", false, Group::Internal, Kind::Internal));
        Registry::load(all, &[], &[]).0
    }

    #[test]
    fn builtins_are_valid_manifests_with_two_examples_one_json() {
        let names: Vec<String> = builtins().into_iter().map(|m| m.name).collect();
        assert_eq!(
            names,
            [
                "command list",
                "command get",
                "schema",
                "describe",
                "completion"
            ]
        );
        for m in builtins() {
            m.validate().expect("valid");
            assert!(m.examples.len() >= 2, "{}", m.name);
            assert!(
                m.examples.iter().any(|e| e.contains("--json")),
                "{}",
                m.name
            );
        }
    }

    /// A builtin's parameters carry the global flags it accepts, but not
    /// `--help` or `--version`, which answer in place of the command.
    #[test]
    fn parameters_include_globals_but_not_help_or_version() {
        let (_, cmd) = super::leaves()
            .into_iter()
            .find(|(name, _)| name == "command list")
            .expect("command list");
        let params = super::parameters(&cmd);
        let props = params["properties"].as_object().expect("properties");
        assert!(props.contains_key("all") && props.contains_key("json"));
        assert!(!props.contains_key("help") && !props.contains_key("version"));
    }

    /// Verifies: SBC-SRS-023, SBC-SRS-024
    #[test]
    fn list_groups_and_hides_internal_helpers() {
        let reply = list(&registry(), false);
        let groups: Vec<&str> = reply
            .data
            .as_array()
            .expect("rows")
            .iter()
            .filter_map(|r| r["group"].as_str())
            .collect();
        assert!(groups.windows(2).all(|w| w[0] <= w[1] || w[0] == "core"));
        assert!(!groups.contains(&"internal"));
        assert!(reply.human.contains(&"Core:".to_owned()));
        assert!(reply.human.contains(&"Tools:".to_owned()));
        assert_eq!(
            list(&registry(), true).data.as_array().map(Vec::len),
            Some(9)
        );
    }

    /// Verifies: SBC-SRS-025, SBC-SRS-026
    #[test]
    fn get_reports_the_entry_and_the_tools_own_description() {
        let p = probe();
        let reply = get(&registry(), &["vacuum".to_owned()], &p, "t").expect("found");
        assert!(
            reply
                .human
                .iter()
                .any(|l| l.contains("\"asked\": \"describe\"")),
            "the human view shows the tool's description too"
        );
        assert_eq!(reply.data["kind"], "external");
        assert_eq!(reply.data["source"], "builtin");
        assert_eq!(reply.data["description"]["asked"], "describe");

        let reply = get(
            &registry(),
            &["command".to_owned(), "list".to_owned()],
            &p,
            "t",
        )
        .expect("found");
        assert!(reply.data.get("description").is_none());
        assert!(
            reply.data["examples"]
                .as_array()
                .is_some_and(|e| e.len() >= 2)
        );
        assert_eq!(
            p.0.load(Ordering::SeqCst),
            1,
            "only a describing tool is asked"
        );

        let err = get(&registry(), &["nope".to_owned()], &p, "t").expect_err("missing");
        assert_eq!(err.exit_code.code(), 3);
        assert_eq!(err.hint, "steelbore command list");
    }

    #[test]
    fn a_failed_description_is_a_warning_not_an_error() {
        let reply = get(&registry(), &["broken".to_owned()], &probe(), "t").expect("found");
        assert!(reply.data.get("description").is_none());
        assert_eq!(reply.warnings.len(), 1);
    }

    /// Verifies: SBC-SRS-010
    #[test]
    fn schema_covers_every_listed_command_with_typed_parameters() {
        let reply = schema(&registry(), &[], &probe(), "t").expect("schema");
        let docs = reply.data.as_array().expect("array");
        assert_eq!(docs.len(), 8);
        for doc in docs {
            assert_eq!(
                doc["$schema"],
                "https://json-schema.org/draft/2020-12/schema"
            );
            let props = doc["parameters"]["properties"].as_object().expect("props");
            assert!(props.values().all(|p| p["type"].is_string()), "{doc}");
        }
        let get_doc = docs
            .iter()
            .find(|d| d["command"] == "steelbore command get")
            .expect("command get");
        assert_eq!(get_doc["parameters"]["required"], json!(["name"]));
        assert_eq!(get_doc["parameters"]["properties"]["name"]["type"], "array");
        let list_doc = docs
            .iter()
            .find(|d| d["command"] == "steelbore command list")
            .expect("command list");
        assert_eq!(
            list_doc["parameters"]["properties"]["all"]["type"],
            "boolean"
        );
        let vacuum = docs
            .iter()
            .find(|d| d["command"] == "steelbore vacuum")
            .expect("vacuum");
        assert_eq!(vacuum["tool_schema"]["asked"], "schema");
    }

    #[test]
    fn schema_narrows_to_a_path_and_reports_an_empty_one() {
        let path = ["command".to_owned()];
        let reply = schema(&registry(), &path, &probe(), "t").expect("schema");
        assert_eq!(reply.data.as_array().map(Vec::len), Some(2));
        let err = schema(&registry(), &["comm".to_owned()], &probe(), "t").expect_err("none");
        assert_eq!(err.exit_code.code(), 3);
    }

    /// Verifies: SBC-SRS-011
    #[test]
    fn describe_lists_every_command_and_the_global_flags() {
        let reply = describe(&registry(), &probe(), "t");
        let commands = reply.data["commands"].as_array().expect("commands");
        assert_eq!(commands.len(), 8);
        assert!(commands.iter().all(|c| c.get("aliases").is_none()));
        let flags = reply.data["global_flags"].as_array().expect("flags");
        for flag in [
            "--json",
            "--format",
            "--fields",
            "--dry-run",
            "--version",
            "--help",
        ] {
            assert!(flags.contains(&Value::from(flag)), "{flag}");
        }
        assert_eq!(reply.warnings.len(), 1, "the broken tool");
    }
}
