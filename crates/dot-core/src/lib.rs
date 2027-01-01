//! Everything the Dotfiles app and the `dot` command do, without a window or a terminal.

pub mod diff;
pub mod hooks;
pub mod links;
pub mod manifest;
pub mod merge;
pub mod packages;
pub mod repo;
pub mod report;
pub mod scan;
pub mod seed;
pub mod system;
pub mod unity;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Macos,
    Linux,
    Windows,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        }
    }
}

/// The machine being configured. Tests and screenshots point `home` at a temporary folder.
#[derive(Debug, Clone)]
pub struct Machine {
    pub home: PathBuf,
    pub os: Os,
}

impl Machine {
    pub fn current() -> Result<Self> {
        let home = std::env::var_os("DOTFILES_HOME")
            .map(PathBuf::from)
            .or_else(std::env::home_dir)
            .context("could not find your home folder")?;
        Ok(Self {
            home,
            os: Os::current(),
        })
    }

    /// Turns `~/.zshrc` into a real path.
    pub fn expand(&self, path: &str) -> PathBuf {
        let under = |base: PathBuf, rest: &str| rest.split('/').fold(base, |p, s| p.join(s));
        // Only for the real home. A temporary one has its own Documents.
        if self.os == Os::Windows
            && let Some(rest) = path.strip_prefix("~/Documents/")
            && std::env::home_dir().as_ref() == Some(&self.home)
            && let Some(documents) = system::documents()
        {
            return under(documents, rest);
        }
        match path.strip_prefix("~/") {
            Some(rest) => under(self.home.clone(), rest),
            None => PathBuf::from(path),
        }
    }

    fn repo_file(&self) -> PathBuf {
        self.expand("~/.config/dotfiles/repo")
    }

    /// The repo saved by an earlier run, if it is still there.
    pub fn saved_repo(&self) -> Option<PathBuf> {
        let path = PathBuf::from(std::fs::read_to_string(self.repo_file()).ok()?.trim());
        is_repo(&path).then_some(path)
    }

    pub fn save_repo(&self, repo: &Path) -> Result<()> {
        if !is_repo(repo) {
            bail!("{} has no {}", repo.display(), manifest::FILE);
        }
        let file = self.repo_file();
        std::fs::create_dir_all(file.parent().expect("repo file has a parent"))?;
        std::fs::write(&file, format!("{}\n", repo.display()))
            .with_context(|| format!("could not write {}", file.display()))
    }
}

pub fn is_repo(path: &Path) -> bool {
    path.join(manifest::FILE).is_file()
}

/// `$DOTFILES`, then the current folder and its parents, then the saved repo.
pub fn find_repo(machine: &Machine) -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("DOTFILES").map(PathBuf::from) {
        if is_repo(&path) {
            return Ok(path);
        }
        bail!(
            "$DOTFILES is {}, which has no {}",
            path.display(),
            manifest::FILE
        );
    }
    let cwd = std::env::current_dir()?;
    if let Some(found) = cwd.ancestors().find(|p| is_repo(p)) {
        return Ok(found.to_path_buf());
    }
    machine
        .saved_repo()
        .context("could not find the dotfiles repo. Run this inside it, or pass --repo")
}
