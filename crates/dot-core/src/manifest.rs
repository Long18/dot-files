//! `dotfiles.toml`: what goes where, and which packages to install.

use crate::{Machine, Os};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "dotfiles.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(default, rename = "link")]
    links: Vec<Entry>,
    #[serde(default, rename = "merge")]
    merges: Vec<Entry>,
    #[serde(default, rename = "package")]
    pub packages: Vec<Package>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    source: String,
    /// Link these files inside `source` one by one, so the target folder stays a real folder.
    #[serde(default)]
    files: Vec<String>,
    /// Keys: `macos`, `linux`, `windows`, `unix`, `all`. No match means "not on this system".
    target: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub name: String,
    pub about: String,
    /// The command it installs, when that differs from `name`.
    pub bin: Option<String>,
    pub brew: Option<String>,
    pub scoop: Option<String>,
    pub apt: Option<String>,
    pub pacman: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Link,
    Merge,
}

/// One entry resolved for this machine.
#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub kind: Kind,
    pub source: PathBuf,
    pub target: PathBuf,
}

impl Manifest {
    pub fn load(repo: &Path) -> Result<Self> {
        let path = repo.join(FILE);
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("could not read {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("{} is not valid", path.display()))
    }

    /// Entries for this system. Fails when the repo misses a file the manifest names.
    pub fn items(&self, repo: &Path, machine: &Machine) -> Result<Vec<Item>> {
        let mut items = Vec::new();
        let all = self
            .links
            .iter()
            .map(|e| (Kind::Link, e))
            .chain(self.merges.iter().map(|e| (Kind::Merge, e)));
        for (kind, entry) in all {
            let Some(target) = target_for(&entry.target, machine.os) else {
                continue;
            };
            let source = repo.join(&entry.source);
            let target = machine.expand(target);
            let pairs = if entry.files.is_empty() {
                vec![(source, target)]
            } else {
                entry
                    .files
                    .iter()
                    .map(|f| (source.join(f), target.join(f)))
                    .collect()
            };
            for (source, target) in pairs {
                if !source.exists() {
                    bail!("{} is in {FILE} but not in the repo", source.display());
                }
                items.push(Item {
                    name: entry.name.clone(),
                    kind,
                    source,
                    target,
                });
            }
        }
        Ok(items)
    }
}

pub(crate) fn target_for(targets: &BTreeMap<String, String>, os: Os) -> Option<&str> {
    let keys: &[&str] = match os {
        Os::Macos => &["macos", "unix", "all"],
        Os::Linux => &["linux", "unix", "all"],
        Os::Windows => &["windows", "all"],
    };
    keys.iter()
        .find_map(|k| targets.get(*k))
        .map(String::as_str)
}
