// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command manifest: one `steelbore/commands.d/<name>.toml` file per
//! command (PRD §7.1, SBC-SRS-021 and SBC-SRS-022).
//!
//! The format is versioned by its integer `schema` field. This build reads
//! version [`MANIFEST_SCHEMA`] and rejects any other, and rejects unknown
//! keys, so a typo in a packager's file is reported rather than ignored.
//! `schemas/command-manifest.schema.json` is the published contract; a test
//! keeps its field list equal to this type's.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The manifest format version this build reads.
pub const MANIFEST_SCHEMA: u32 = 1;

/// The longest `summary`, in characters.
pub const SUMMARY_MAX: usize = 72;

/// How a command is executed (PRD §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Runs inside `steelbore`.
    Builtin,
    /// Runs as the flavor binary's verb of the same name.
    Provider,
    /// Runs another program, found on `PATH` when it is run.
    External,
    /// Runs a game through the flavor's launcher.
    Game,
    /// A helper reached through a `steelbore-<name>` link; hidden by default.
    Internal,
}

impl Kind {
    /// The name the manifest and the JSON output use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::Provider => "provider",
            Self::External => "external",
            Self::Game => "game",
            Self::Internal => "internal",
        }
    }
}

/// Where a command comes from, as `command list` groups it (SBC-SRS-023).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// The Steelbore OS line: the same on every flavor.
    Core,
    /// The installed flavor's own commands.
    Flavor,
    /// A Spacecraft Software tool.
    Tool,
    /// A game.
    Game,
    /// A helper; listed only with `--all`.
    Internal,
}

impl Group {
    /// Every group, in listing order.
    pub const ALL: [Self; 5] = [
        Self::Core,
        Self::Flavor,
        Self::Tool,
        Self::Game,
        Self::Internal,
    ];

    /// The name the manifest and the JSON output use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Flavor => "flavor",
            Self::Tool => "tool",
            Self::Game => "game",
            Self::Internal => "internal",
        }
    }
}

/// One command, as its manifest declares it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Manifest format version; must equal [`MANIFEST_SCHEMA`].
    pub schema: u32,
    /// Canonical command path, such as `theme set` or `vacuum`.
    pub name: String,
    /// One line, at most [`SUMMARY_MAX`] characters.
    pub summary: String,
    /// How the command runs.
    pub kind: Kind,
    /// Where the command comes from.
    pub group: Group,
    /// The argv prefix of an `external` or `game` command.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exec: Vec<String>,
    /// Human-mode aliases. Never shown in JSON, `schema` or `describe`.
    #[serde(default, skip_serializing)]
    pub aliases: Vec<String>,
    /// Flavors the entry applies to; `["*"]` for every flavor.
    #[serde(default = "every_flavor")]
    pub flavors: Vec<String>,
    /// Whether the command changes system or user state.
    #[serde(default)]
    pub mutates: bool,
    /// Whether the command needs root or a privilege helper.
    #[serde(default)]
    pub privileged: bool,
    /// Whether the command answers `describe --json` and `schema --json`.
    ///
    /// Setting it promises that both are side-effect free, as the CLI
    /// Standard requires: `steelbore` runs them during `command get`,
    /// `schema` and `describe`.
    #[serde(default)]
    pub describes: bool,
    /// The package or project that ships the command.
    pub owner: String,
    /// Documentation URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs_url: Option<String>,
    /// Example invocations, at least one of them with `--json`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<String>,
}

fn every_flavor() -> Vec<String> {
    vec!["*".to_owned()]
}

/// Why a manifest was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    /// The file is not valid TOML, or does not have the manifest's shape.
    Parse(String),
    /// The file was written for another format version.
    Schema(u32),
    /// A field has a value the format does not allow.
    Invalid(String),
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(e) => write!(f, "not a command manifest: {e}"),
            Self::Schema(v) => write!(
                f,
                "manifest format {v} is not supported; this steelbore reads format {MANIFEST_SCHEMA}"
            ),
            Self::Invalid(e) => write!(f, "invalid manifest: {e}"),
        }
    }
}

impl std::error::Error for ManifestError {}

impl Manifest {
    /// Parses and validates one manifest file's text.
    ///
    /// # Errors
    ///
    /// [`ManifestError`] when the text is not a valid manifest of format
    /// [`MANIFEST_SCHEMA`].
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        // The version is read first, so a newer file gets a message about
        // its version rather than about a field this build does not know.
        #[derive(Deserialize)]
        struct Version {
            schema: Option<u32>,
        }
        let version: Version =
            toml::from_str(text).map_err(|e| ManifestError::Parse(e.message().to_owned()))?;
        match version.schema {
            Some(MANIFEST_SCHEMA) => {}
            Some(other) => return Err(ManifestError::Schema(other)),
            None => return Err(ManifestError::Invalid("missing `schema`".to_owned())),
        }
        let manifest: Self =
            toml::from_str(text).map_err(|e| ManifestError::Parse(e.message().to_owned()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Checks the rules the types alone do not express.
    ///
    /// # Errors
    ///
    /// [`ManifestError::Invalid`] naming the first rule broken.
    pub fn validate(&self) -> Result<(), ManifestError> {
        let invalid = |msg: String| Err(ManifestError::Invalid(msg));
        if !is_command_path(&self.name) {
            return invalid(format!(
                "`name` {:?} must be lowercase words of a-z, 0-9 and '-', separated by single spaces",
                self.name
            ));
        }
        for alias in &self.aliases {
            if !is_command_path(alias) {
                return invalid(format!("alias {alias:?} is not a command path"));
            }
        }
        // Text that human mode prints to a terminal carries no control
        // characters: an escape sequence in a summary would run in the
        // reader's terminal, and a carriage return could rewrite the line.
        let texts = [
            ("summary", self.summary.as_str()),
            ("owner", self.owner.as_str()),
            ("docs_url", self.docs_url.as_deref().unwrap_or("")),
        ];
        let lists = [
            ("exec", &self.exec),
            ("examples", &self.examples),
            ("flavors", &self.flavors),
        ];
        let texts = texts.into_iter().chain(
            lists
                .into_iter()
                .flat_map(|(field, items)| items.iter().map(move |i| (field, i.as_str()))),
        );
        for (field, text) in texts {
            if text.chars().any(char::is_control) {
                return invalid(format!("`{field}` contains a control character"));
            }
        }
        if self.summary.trim().is_empty() {
            return invalid("`summary` must be one non-empty line".to_owned());
        }
        if self.summary.chars().count() > SUMMARY_MAX {
            return invalid(format!("`summary` is longer than {SUMMARY_MAX} characters"));
        }
        if self.owner.trim().is_empty() {
            return invalid("`owner` must not be empty".to_owned());
        }
        let runs_a_program = matches!(self.kind, Kind::External | Kind::Game);
        if runs_a_program && self.exec.first().is_none_or(String::is_empty) {
            return invalid(format!(
                "a `{}` command needs a non-empty `exec`",
                self.kind.name()
            ));
        }
        if !runs_a_program && !self.exec.is_empty() {
            return invalid(format!("a `{}` command takes no `exec`", self.kind.name()));
        }
        if (self.kind == Kind::Internal) != (self.group == Group::Internal) {
            return invalid("`kind` and `group` must both be `internal`, or neither".to_owned());
        }
        if self.flavors.is_empty() || self.flavors.iter().any(String::is_empty) {
            return invalid("`flavors` must name at least one flavor, or `*`".to_owned());
        }
        if let Some(url) = &self.docs_url
            && !url.starts_with("https://")
        {
            return invalid("`docs_url` must be an https:// URL".to_owned());
        }
        Ok(())
    }

    /// Whether `words` (a command path or an alias) names this command.
    #[must_use]
    pub fn answers_to(&self, words: &str) -> bool {
        self.name == words || self.aliases.iter().any(|a| a == words)
    }
}

/// Lowercase words of `a-z`, `0-9` and `-`, separated by single spaces,
/// each starting with a letter.
fn is_command_path(path: &str) -> bool {
    !path.is_empty()
        && path.split(' ').all(|word| {
            word.starts_with(|c: char| c.is_ascii_lowercase())
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

#[cfg(test)]
mod tests {
    use super::{Group, Kind, Manifest, ManifestError};

    const VACUUM: &str = r#"
schema = 1
name = "vacuum"
summary = "Recover disk space"
kind = "external"
group = "tool"
exec = ["vacuum"]
aliases = ["vac"]
mutates = true
describes = true
owner = "vacuum"
docs_url = "https://github.com/Spacecraft-Software/Vacuum"
examples = ["steelbore vacuum report", "steelbore vacuum report --json"]
"#;

    fn with(text: &str, from: &str, to: &str) -> String {
        assert!(text.contains(from), "fixture has {from:?}");
        text.replacen(from, to, 1)
    }

    #[test]
    fn a_full_manifest_parses_with_defaults() {
        let m = Manifest::parse(VACUUM).expect("valid");
        assert_eq!(m.kind, Kind::External);
        assert_eq!(m.group, Group::Tool);
        assert_eq!(m.flavors, ["*"]);
        assert!(m.mutates && m.describes && !m.privileged);
        assert!(m.answers_to("vac") && m.answers_to("vacuum"));
    }

    #[test]
    fn another_format_version_is_named_in_the_error() {
        let text = with(VACUUM, "schema = 1", "schema = 2\nnew_field = true");
        assert_eq!(Manifest::parse(&text), Err(ManifestError::Schema(2)));
        let text = with(VACUUM, "schema = 1\n", "");
        assert!(matches!(
            Manifest::parse(&text),
            Err(ManifestError::Invalid(_))
        ));
    }

    #[test]
    fn unknown_keys_and_bad_values_are_rejected() {
        let rejected = [
            with(VACUUM, "mutates", "mutate"),
            with(VACUUM, "\"external\"", "\"plugin\""),
            with(VACUUM, "\"vacuum\"\nsummary", "\"Vacuum\"\nsummary"),
            with(VACUUM, "\"vacuum\"\nsummary", "\"vacuum  clean\"\nsummary"),
            with(VACUUM, "Recover disk space", &"x".repeat(73)),
            with(VACUUM, "exec = [\"vacuum\"]\n", ""),
            with(VACUUM, "\"tool\"", "\"internal\""),
            with(VACUUM, "https://github", "http://github"),
            with(VACUUM, "\"vac\"", "\"Vac\""),
            with(
                VACUUM,
                "Recover disk space",
                "Recover\\u001b]52;c;eA==\\u0007",
            ),
            with(VACUUM, "Recover disk space", "Recover\\rspace"),
            with(VACUUM, "owner = \"vacuum\"", "owner = \"vac\\nuum\""),
            with(VACUUM, "report --json", "report\\u009b--json"),
            "not toml = = 1".to_owned(),
        ];
        for text in rejected {
            assert!(Manifest::parse(&text).is_err(), "accepted:\n{text}");
        }
    }

    #[test]
    fn a_builtin_takes_no_exec() {
        let text = with(VACUUM, "\"external\"", "\"builtin\"");
        assert!(matches!(
            Manifest::parse(&text),
            Err(ManifestError::Invalid(msg)) if msg.contains("takes no `exec`")
        ));
    }

    /// The committed JSON Schema and this type describe the same fields.
    ///
    /// Verifies: SBC-SRS-021, SBC-SRS-022
    #[test]
    fn the_published_schema_matches_the_type() {
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../schemas/command-manifest.schema.json"
        ))
        .expect("the schema is JSON");
        let props = schema["properties"].as_object().expect("properties");
        let mut published: Vec<&str> = props.keys().map(String::as_str).collect();
        published.sort_unstable();
        let mut fields = [
            "schema",
            "name",
            "summary",
            "kind",
            "group",
            "exec",
            "aliases",
            "flavors",
            "mutates",
            "privileged",
            "describes",
            "owner",
            "docs_url",
            "examples",
        ];
        fields.sort_unstable();
        assert_eq!(published, fields);
        assert_eq!(props["schema"]["const"], super::MANIFEST_SCHEMA);
        assert_eq!(props["summary"]["maxLength"], super::SUMMARY_MAX);
        let kinds: Vec<_> = [
            Kind::Builtin,
            Kind::Provider,
            Kind::External,
            Kind::Game,
            Kind::Internal,
        ]
        .map(|k| serde_json::Value::from(k.name()))
        .into();
        assert_eq!(props["kind"]["enum"], serde_json::Value::Array(kinds));
        let groups: Vec<_> = Group::ALL.map(|g| serde_json::Value::from(g.name())).into();
        assert_eq!(props["group"]["enum"], serde_json::Value::Array(groups));
        // Every field the schema requires is one parsing requires: dropping
        // it from a valid manifest fails.
        for field in schema["required"].as_array().expect("required") {
            let field = field.as_str().expect("a name");
            let prefix = format!("{field} =");
            let text = VACUUM
                .lines()
                .filter(|l| !l.starts_with(&prefix))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(Manifest::parse(&text).is_err(), "{field} is optional");
        }
    }

    #[test]
    fn aliases_never_reach_the_json() {
        let m = Manifest::parse(VACUUM).expect("valid");
        let v = serde_json::to_value(&m).expect("serializes");
        assert!(v.get("aliases").is_none());
        assert_eq!(v["kind"], "external");
    }
}
