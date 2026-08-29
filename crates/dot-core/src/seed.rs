//! Copying local-only files (ignored by Git) into a fresh worktree.
//! `.worktreeinclude` in the main checkout lists them, one path per line.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const FILE: &str = ".worktreeinclude";

/// Paths from `.worktreeinclude`. Anything that could leave the repo is skipped.
pub fn entries(main: &Path) -> Result<Vec<PathBuf>> {
    let file = main.join(FILE);
    if !file.exists() {
        return Ok(Vec::new());
    }
    let text =
        fs::read_to_string(&file).with_context(|| format!("could not read {}", file.display()))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(PathBuf::from)
        .filter(|p| p.components().all(|c| matches!(c, Component::Normal(_))))
        .collect())
}

/// Copies what the worktree does not have yet. Returns the copied paths.
pub fn seed(main: &Path, worktree: &Path) -> Result<Vec<PathBuf>> {
    let mut copied = Vec::new();
    for entry in entries(main)? {
        let (from, to) = (main.join(&entry), worktree.join(&entry));
        if from.exists() && fs::symlink_metadata(&to).is_err() {
            copy_tree(&from, &to)?;
            copied.push(entry);
        }
    }
    Ok(copied)
}

/// On APFS `fs::copy` clones, so a copied folder shares its disk space until a file changes.
pub fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    if meta.is_symlink() {
        copy_link(from, to)
    } else if meta.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to)
            .map(|_| ())
            .with_context(|| format!("could not copy {}", from.display()))
    }
}

#[cfg(unix)]
fn copy_link(from: &Path, to: &Path) -> Result<()> {
    Ok(std::os::unix::fs::symlink(fs::read_link(from)?, to)?)
}

#[cfg(windows)]
fn copy_link(from: &Path, to: &Path) -> Result<()> {
    let real = fs::canonicalize(from)?;
    copy_tree(&real, to)
}

/// True when both sides hold the same files with the same content.
pub fn same_tree(a: &Path, b: &Path) -> bool {
    let list = |p: &Path| -> Option<Vec<_>> {
        let mut names: Vec<_> = fs::read_dir(p)
            .ok()?
            .filter_map(|e| Some(e.ok()?.file_name()))
            .collect();
        names.sort();
        Some(names)
    };
    if a.is_dir() && b.is_dir() {
        let (left, right) = (list(a), list(b));
        left.is_some()
            && left == right
            && left
                .unwrap_or_default()
                .iter()
                .all(|n| same_tree(&a.join(n), &b.join(n)))
    } else {
        matches!((fs::read(a), fs::read(b)), (Ok(x), Ok(y)) if x == y)
    }
}
