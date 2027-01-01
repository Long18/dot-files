//! Comparing the repo with the machine, and making the machine match.

use crate::manifest::{Item, Kind};
use crate::merge::merge;
use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Already matches the repo.
    Ok,
    /// Nothing at the target yet.
    Missing,
    /// A link to somewhere else, or a merged file that lost a repo setting.
    Drift,
    /// A real file is in the way.
    Conflict,
}

/// What `apply` did, or would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub target: PathBuf,
    pub status: Status,
    /// Where the previous file went.
    pub backup: Option<PathBuf>,
}

pub fn status(item: &Item) -> Result<Status> {
    let meta = match fs::symlink_metadata(&item.target) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Status::Missing),
        Err(e) => {
            return Err(e).with_context(|| format!("could not read {}", item.target.display()));
        }
    };
    match item.kind {
        Kind::Link if meta.is_symlink() => {
            let same = fs::canonicalize(&item.target)
                .is_ok_and(|t| fs::canonicalize(&item.source).is_ok_and(|s| s == t));
            Ok(if same { Status::Ok } else { Status::Drift })
        }
        Kind::Link => Ok(Status::Conflict),
        Kind::Merge => {
            let (current, merged) = merged(item)?;
            Ok(if current == merged {
                Status::Ok
            } else {
                Status::Drift
            })
        }
    }
}

/// Safe to run again and again: an item that already matches is left alone.
pub fn apply(item: &Item, dry_run: bool) -> Result<Change> {
    let status = status(item)?;
    let backup = match (item.kind, status) {
        (Kind::Link, Status::Conflict) | (Kind::Merge, Status::Drift) => {
            Some(free_backup(&item.target))
        }
        _ => None,
    };
    if status != Status::Ok && !dry_run {
        if let Some(parent) = item.target.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("could not create {}", parent.display()))?;
        }
        match item.kind {
            Kind::Link => link(item, status, backup.as_deref())?,
            Kind::Merge => write_merged(item, backup.as_deref())?,
        }
    }
    Ok(Change {
        target: item.target.clone(),
        status,
        backup,
    })
}

/// The file that was here before the newest `apply`, when it can go back.
pub fn previous(item: &Item) -> Option<PathBuf> {
    if item.kind != Kind::Link || !matches!(status(item), Ok(Status::Ok)) {
        return None;
    }
    backups(&item.target)
        .take_while(|p| fs::symlink_metadata(p).is_ok())
        .last()
}

/// Takes the link away and puts that file back. The repo keeps its own copy.
pub fn undo(item: &Item) -> Result<PathBuf> {
    let Some(backup) = previous(item) else {
        bail!("{} has no earlier file to put back", item.target.display());
    };
    remove_link(&item.target)
        .and_then(|()| fs::rename(&backup, &item.target))
        .with_context(|| format!("could not put back {}", backup.display()))?;
    Ok(backup)
}

/// The new link is made next to the target first, so a failure never touches the old file.
fn link(item: &Item, status: Status, backup: Option<&Path>) -> Result<()> {
    let staged = with_suffix(&item.target, ".dot-new");
    if fs::symlink_metadata(&staged).is_ok() {
        remove_link(&staged)?;
    }
    symlink(&item.source, &staged)
        .with_context(|| format!("could not link {}", item.target.display()))?;
    let swap = || -> io::Result<()> {
        if let Some(backup) = backup {
            fs::rename(&item.target, backup)?;
        } else if status == Status::Drift {
            remove_link(&item.target)?;
        }
        fs::rename(&staged, &item.target)
    };
    swap().with_context(|| format!("could not replace {}", item.target.display()))
}

fn merged(item: &Item) -> Result<(Value, Value)> {
    let current = read_json(&item.target)?;
    let mut next = current.clone();
    merge(&mut next, &read_json(&item.source)?);
    Ok((current, next))
}

/// The file as it is, when there is one, and as `apply` would write it.
pub(crate) fn merged_text(item: &Item) -> Result<(Option<String>, String)> {
    let (now, next) = if item.target.exists() {
        let (current, next) = merged(item)?;
        let now = fs::read_to_string(&item.target)?;
        // Already has every setting, so it is left alone, whatever its layout.
        if current == next {
            return Ok((Some(now.clone()), now));
        }
        (Some(now), next)
    } else {
        (None, read_json(&item.source)?)
    };
    Ok((now, serde_json::to_string_pretty(&next)? + "\n"))
}

fn write_merged(item: &Item, backup: Option<&Path>) -> Result<()> {
    let (_, next) = merged_text(item)?;
    if let Some(backup) = backup {
        fs::copy(&item.target, backup)
            .with_context(|| format!("could not back up {}", item.target.display()))?;
    }
    // Written in place, so a file that is itself a link stays one. The backup covers a bad write.
    fs::write(&item.target, next)
        .with_context(|| format!("could not write {}", item.target.display()))
}

fn read_json(path: &Path) -> Result<Value> {
    let text =
        fs::read_to_string(path).with_context(|| format!("could not read {}", path.display()))?;
    let value: Value = serde_json::from_str(&text)
        .with_context(|| format!("{} is not valid JSON", path.display()))?;
    if !value.is_object() {
        bail!("{} is not a JSON object", path.display());
    }
    Ok(value)
}

/// Backup names in the order they get used.
fn backups(target: &Path) -> impl Iterator<Item = PathBuf> {
    let target = target.to_path_buf();
    (0..).map(move |n| match n {
        0 => with_suffix(&target, ".old"),
        n => with_suffix(&target, &format!(".old.{n}")),
    })
}

/// `.zshrc.old`, or `.zshrc.old.1` and up when earlier backups exist.
fn free_backup(target: &Path) -> PathBuf {
    backups(target)
        .find(|p| fs::symlink_metadata(p).is_err())
        .expect("there is always a free name")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(unix)]
fn symlink(source: &Path, target: &Path) -> Result<()> {
    Ok(std::os::unix::fs::symlink(source, target)?)
}

#[cfg(windows)]
fn symlink(source: &Path, target: &Path) -> Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    const PRIVILEGE_NOT_HELD: i32 = 1314;
    let made = if source.is_dir() {
        symlink_dir(source, target)
    } else {
        symlink_file(source, target)
    };
    match made {
        Err(e) if e.raw_os_error() == Some(PRIVILEGE_NOT_HELD) => {
            bail!(
                "Windows does not allow links yet. Turn on Developer Mode in Settings, then try again"
            )
        }
        other => Ok(other?),
    }
}

#[cfg(unix)]
fn remove_link(path: &Path) -> io::Result<()> {
    fs::remove_file(path)
}

#[cfg(windows)]
fn remove_link(path: &Path) -> io::Result<()> {
    // A link to a folder has to be removed as a folder. Neither call follows the link.
    fs::remove_file(path).or_else(|_| fs::remove_dir(path))
}
