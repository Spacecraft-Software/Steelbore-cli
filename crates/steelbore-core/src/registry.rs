// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command registry: `steelbore`'s own commands plus every drop-in
//! manifest under `steelbore/commands.d/` on `XDG_DATA_DIRS` (PRD §4.4,
//! SBC-SRS-018 to SBC-SRS-020).
//!
//! Precedence, first match wins:
//!
//! 1. `steelbore`'s own commands. A drop-in cannot replace one; it is
//!    skipped with a warning.
//! 2. The directories of `XDG_DATA_DIRS`, in the order listed. A later
//!    directory's entry of the same name is skipped silently: that is how a
//!    user or a profile overrides a system entry (SBC-SRS-019).
//! 3. Within one directory, files in byte order of their names. Two files
//!    of one directory declaring one name are a packaging fault, reported as
//!    a warning.
//!
//! A file that cannot be read, parsed or validated is reported as a warning
//! and skipped; the rest still load (SBC-SRS-020).

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::env::Environment;
use crate::manifest::{Group, Manifest};

/// Where manifests live under each data directory.
pub const COMMANDS_DIR: &str = "steelbore/commands.d";

/// `XDG_DATA_DIRS` when it is unset or empty (XDG Base Directory
/// Specification).
pub const DEFAULT_DATA_DIRS: &str = "/usr/local/share:/usr/share";

/// The largest manifest read, in bytes. A manifest is a few hundred bytes;
/// anything far larger is not one, and is not read into memory whole.
pub const MANIFEST_MAX_BYTES: u64 = 64 * 1024;

/// Where an entry was declared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Compiled into `steelbore`.
    Builtin,
    /// A drop-in manifest file.
    File(PathBuf),
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Builtin => f.write_str("builtin"),
            Self::File(path) => write!(f, "{}", path.display()),
        }
    }
}

/// One command in the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The command as declared.
    pub manifest: Manifest,
    /// Where it was declared.
    pub source: Source,
}

/// A manifest that was skipped, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadWarning {
    /// The file.
    pub file: PathBuf,
    /// Why it was skipped.
    pub message: String,
}

/// Every command `steelbore` knows, sorted by group and then by name.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    entries: Vec<Entry>,
}

impl Registry {
    /// The data directories to search, from `XDG_DATA_DIRS`: absolute paths
    /// only, as the specification requires, each once, in order.
    #[must_use]
    pub fn data_dirs(env: &Environment) -> Vec<PathBuf> {
        let list = env
            .var("XDG_DATA_DIRS")
            .filter(|v| !v.is_empty())
            .unwrap_or(DEFAULT_DATA_DIRS);
        let mut seen = HashSet::new();
        list.split(':')
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && seen.insert(p.clone()))
            .collect()
    }

    /// Builds the registry from `builtins` and the drop-ins under
    /// `data_dirs`, returning every manifest it skipped.
    ///
    /// `reserved` holds the first words steelbore parses itself, hidden
    /// spellings included: a drop-in whose name begins with one could never
    /// be reached, so it is skipped with a warning.
    #[must_use]
    pub fn load(
        builtins: Vec<Manifest>,
        reserved: &[String],
        data_dirs: &[PathBuf],
    ) -> (Self, Vec<LoadWarning>) {
        let mut entries: Vec<Entry> = builtins
            .into_iter()
            .map(|manifest| Entry {
                manifest,
                source: Source::Builtin,
            })
            .collect();
        let mut warnings = Vec::new();
        for dir in data_dirs {
            let dir = dir.join(COMMANDS_DIR);
            let mut declared_here: HashSet<String> = HashSet::new();
            for file in manifest_files(&dir) {
                let manifest = match read_manifest(&file) {
                    Ok(m) => m,
                    Err(message) => {
                        warnings.push(LoadWarning { file, message });
                        continue;
                    }
                };
                let first_word = manifest.name.split(' ').next().unwrap_or_default();
                if reserved.iter().any(|r| r == first_word) {
                    warnings.push(LoadWarning {
                        message: format!(
                            "`{}` begins with `{first_word}`, a word steelbore keeps for itself",
                            manifest.name
                        ),
                        file,
                    });
                    continue;
                }
                let earlier = entries.iter().find(|e| e.manifest.name == manifest.name);
                match earlier.map(|e| &e.source) {
                    None => {}
                    Some(Source::Builtin) => {
                        warnings.push(LoadWarning {
                            file,
                            message: format!(
                                "`{}` is a steelbore command and cannot be replaced",
                                manifest.name
                            ),
                        });
                        continue;
                    }
                    Some(Source::File(first)) => {
                        if declared_here.contains(&manifest.name) {
                            warnings.push(LoadWarning {
                                message: format!(
                                    "`{}` is already declared by {} in the same directory",
                                    manifest.name,
                                    first.display()
                                ),
                                file,
                            });
                        }
                        continue;
                    }
                }
                declared_here.insert(manifest.name.clone());
                entries.push(Entry {
                    manifest,
                    source: Source::File(file),
                });
            }
        }
        entries.sort_by(|a, b| {
            (a.manifest.group, &a.manifest.name).cmp(&(b.manifest.group, &b.manifest.name))
        });
        (Self { entries }, warnings)
    }

    /// Every entry, sorted by group and then by name.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The entries a listing shows: every group but `internal`, unless
    /// `all` (SBC-SRS-024).
    pub fn listed(&self, all: bool) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(move |e| all || e.manifest.group != Group::Internal)
    }

    /// The entry `words` names: a canonical name first, then an alias.
    #[must_use]
    pub fn find(&self, words: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| e.manifest.name == words)
            .or_else(|| self.entries.iter().find(|e| e.manifest.answers_to(words)))
    }
}

/// The `.toml` files of `dir`, in byte order of their names. A directory
/// that does not exist or cannot be listed has no manifests.
fn manifest_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(listing) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = listing
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        // Only regular files (a symlink counts by its target): opening a
        // FIFO or a device would block, or read without end. An entry that
        // cannot be inspected, such as a broken link, is kept, so reading
        // it reports a warning instead of dropping it unseen.
        .filter(|p| !matches!(fs::metadata(p), Ok(m) if !m.is_file()))
        .collect();
    files.sort();
    files
}

fn read_manifest(file: &Path) -> Result<Manifest, String> {
    let handle = fs::File::open(file).map_err(|e| format!("cannot read: {e}"))?;
    let mut text = String::new();
    handle
        .take(MANIFEST_MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("cannot read: {e}"))?;
    if text.len() as u64 > MANIFEST_MAX_BYTES {
        return Err(format!("larger than {MANIFEST_MAX_BYTES} bytes"));
    }
    Manifest::parse(&text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{COMMANDS_DIR, Registry, Source};
    use crate::env::Environment;
    use crate::manifest::{Group, Manifest};

    /// A fresh directory for one test, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("steelbore-registry-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch dir");
            Self(dir)
        }

        /// Writes a manifest into data directory `data` and returns `data`.
        fn manifest(&self, data: &str, file: &str, text: &str) -> PathBuf {
            let root = self.0.join(data);
            let dir = root.join(COMMANDS_DIR);
            fs::create_dir_all(&dir).expect("commands.d");
            fs::write(dir.join(file), text).expect("write manifest");
            root
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn tool(name: &str, summary: &str) -> String {
        format!(
            "schema = 1\nname = \"{name}\"\nsummary = \"{summary}\"\nkind = \"external\"\n\
             group = \"tool\"\nexec = [\"{name}\"]\nowner = \"{name}\"\n"
        )
    }

    fn builtin(name: &str) -> Manifest {
        Manifest {
            schema: 1,
            name: name.to_owned(),
            summary: "built in".to_owned(),
            kind: crate::manifest::Kind::Builtin,
            group: Group::Core,
            exec: Vec::new(),
            aliases: Vec::new(),
            flavors: vec!["*".to_owned()],
            mutates: false,
            privileged: false,
            describes: false,
            owner: "steelbore".to_owned(),
            docs_url: None,
            examples: Vec::new(),
        }
    }

    fn summary_of<'a>(reg: &'a Registry, name: &str) -> Option<&'a str> {
        reg.find(name).map(|e| e.manifest.summary.as_str())
    }

    #[test]
    fn data_dirs_follow_xdg_order_and_defaults() {
        let env = Environment::empty().with_var("XDG_DATA_DIRS", "/a:relative::/b:/a");
        assert_eq!(
            Registry::data_dirs(&env),
            [PathBuf::from("/a"), PathBuf::from("/b")]
        );
        assert_eq!(
            Registry::data_dirs(&Environment::empty()),
            [
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share")
            ]
        );
    }

    /// Verifies: SBC-SRS-018, SBC-SRS-019
    #[test]
    fn every_directory_is_read_and_the_first_listed_wins() {
        let s = Scratch::new("precedence");
        let user = s.manifest("user", "vacuum.toml", &tool("vacuum", "User copy"));
        let system = s.manifest("system", "vacuum.toml", &tool("vacuum", "System copy"));
        s.manifest("system", "gitway.toml", &tool("gitway", "SSH agent"));
        let (reg, warnings) = Registry::load(Vec::new(), &[], &[user, system]);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(summary_of(&reg, "vacuum"), Some("User copy"));
        assert_eq!(summary_of(&reg, "gitway"), Some("SSH agent"));
    }

    /// Verifies: SBC-SRS-020
    #[test]
    fn a_broken_manifest_is_a_warning_and_the_rest_load() {
        let s = Scratch::new("broken");
        let data = s.manifest("d", "a-broken.toml", "schema = 1\nname = ");
        s.manifest("d", "b-good.toml", &tool("vacuum", "Recover space"));
        s.manifest("d", "notes.txt", "ignored: not a .toml file");
        let (reg, warnings) = Registry::load(Vec::new(), &[], &[data]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].file.ends_with("a-broken.toml"));
        assert!(reg.find("vacuum").is_some());
    }

    #[test]
    fn builtins_win_and_same_directory_duplicates_are_reported() {
        let s = Scratch::new("dupes");
        let data = s.manifest("d", "a.toml", &tool("vacuum", "First"));
        s.manifest("d", "b.toml", &tool("vacuum", "Second"));
        s.manifest("d", "c.toml", &tool("describe", "Imposter"));
        let (reg, warnings) = Registry::load(vec![builtin("describe")], &[], &[data]);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert_eq!(summary_of(&reg, "vacuum"), Some("First"));
        assert_eq!(
            reg.find("describe").map(|e| &e.source),
            Some(&Source::Builtin)
        );
    }

    /// Verifies: SBC-SRS-024
    #[test]
    fn internal_commands_are_listed_only_with_all() {
        let s = Scratch::new("internal");
        let data = s.manifest(
            "d",
            "bt.toml",
            "schema = 1\nname = \"bt-state\"\nsummary = \"Bluetooth state\"\n\
             kind = \"internal\"\ngroup = \"internal\"\nowner = \"bravais\"\n",
        );
        let (reg, _) = Registry::load(vec![builtin("describe")], &[], &[data]);
        assert_eq!(reg.listed(false).count(), 1);
        assert_eq!(reg.listed(true).count(), 2);
    }

    #[test]
    fn a_name_under_a_reserved_word_is_skipped() {
        let s = Scratch::new("reserved");
        let data = s.manifest("d", "a.toml", &tool("explain more", "Shadowed"));
        s.manifest("d", "b.toml", &tool("vacuum", "Recover space"));
        let (reg, warnings) = Registry::load(Vec::new(), &["explain".to_owned()], &[data]);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].message.contains("keeps for itself"));
        assert!(reg.find("explain more").is_none());
        assert!(reg.find("vacuum").is_some());
    }

    /// A FIFO named like a manifest would block the read; it is passed over.
    #[cfg(unix)]
    #[test]
    fn a_fifo_is_not_read() {
        let s = Scratch::new("fifo");
        let data = s.manifest("d", "good.toml", &tool("vacuum", "Recover space"));
        let fifo = data.join(super::COMMANDS_DIR).join("pipe.toml");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo runs");
        assert!(made.success());
        let (reg, warnings) = Registry::load(Vec::new(), &[], &[data]);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(reg.find("vacuum").is_some());
    }

    /// A broken link is still reported, not silently dropped.
    #[cfg(unix)]
    #[test]
    fn a_broken_link_is_a_warning() {
        let s = Scratch::new("dangling");
        let data = s.manifest("d", "good.toml", &tool("vacuum", "Recover space"));
        let link = data.join(super::COMMANDS_DIR).join("gone.toml");
        std::os::unix::fs::symlink("/nonexistent/steelbore.toml", &link).expect("symlink");
        let (reg, warnings) = Registry::load(Vec::new(), &[], &[data]);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].file.ends_with("gone.toml"));
        assert!(reg.find("vacuum").is_some());
    }

    #[test]
    fn an_oversized_file_is_skipped() {
        let s = Scratch::new("oversized");
        let padding = "#".repeat(70 * 1024);
        let data = s.manifest("d", "big.toml", &padding);
        let (_, warnings) = Registry::load(Vec::new(), &[], &[data]);
        assert!(warnings[0].message.contains("larger than"));
        assert!(Path::new(&warnings[0].file).ends_with("big.toml"));
    }
}
