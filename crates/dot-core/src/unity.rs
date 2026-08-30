//! Git worktrees for Unity projects that start with an imported `Library`.
//!
//! `Library` is always copied, never shared: Unity allows one Editor per `Library`, and one
//! corrupted copy would take every checkout down with it.

use crate::seed;
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const VERSION_FILE: &str = "ProjectSettings/ProjectVersion.txt";

#[derive(Debug, Clone)]
pub struct Worktree {
    pub path: PathBuf,
    /// `None` when detached.
    pub branch: Option<String>,
    pub main: bool,
    pub dirty: bool,
    pub editor_open: bool,
    pub has_library: bool,
}

#[derive(Debug)]
pub struct Created {
    pub path: PathBuf,
    /// The checkout `Library` came from. `None` means Unity imports from scratch.
    pub library_from: Option<PathBuf>,
    pub seeded: Vec<PathBuf>,
}

pub fn list(from: &Path) -> Result<Vec<Worktree>> {
    let main = main_checkout(from)?;
    let text = git(&main, &["worktree", "list", "--porcelain"])?;
    let mut found = Vec::new();
    for (index, block) in text.split("\n\n").enumerate() {
        let field = |name: &str| block.lines().find_map(|l| l.strip_prefix(name));
        let Some(path) = field("worktree ").map(PathBuf::from) else {
            continue;
        };
        if !path.exists() {
            continue; // deleted by hand; `git worktree prune` clears it
        }
        let project = project_in(&path);
        found.push(Worktree {
            branch: field("branch refs/heads/").map(str::to_string),
            main: index == 0,
            dirty: is_dirty(&main, &path)?,
            editor_open: project.as_deref().is_some_and(editor_open),
            has_library: project.is_some_and(|p| p.join("Library").is_dir()),
            path,
        });
    }
    Ok(found)
}

/// Creates `<repo>-<branch>` next to the main checkout.
pub fn create(from: &Path, branch: &str, base: Option<&str>) -> Result<Created> {
    let main = main_checkout(from)?;
    let name = main
        .file_name()
        .context("the repo has no folder name")?
        .to_string_lossy();
    let slug = branch.replace(['/', '\\', ' '], "-");
    let path = main.with_file_name(format!("{name}-{slug}"));
    if path.exists() {
        bail!("{} already exists", path.display());
    }
    let path_text = path.to_string_lossy().into_owned();
    if branch_exists(&main, branch) {
        git(&main, &["worktree", "add", &path_text, branch])?;
    } else {
        let base = base.unwrap_or("HEAD");
        git(&main, &["worktree", "add", "-b", branch, &path_text, base])?;
    }
    let library_from = copy_library(&main, &path)?;
    let seeded = seed::seed(&main, &path)?;
    Ok(Created {
        path,
        library_from,
        seeded,
    })
}

/// Points an existing worktree at another branch and keeps its `Library`.
pub fn recycle(from: &Path, path: &Path, branch: &str, base: Option<&str>) -> Result<()> {
    let main = main_checkout(from)?;
    let path = guard(&main, path)?;
    if branch_exists(&main, branch) {
        git(&path, &["switch", branch])?;
    } else {
        git(&path, &["switch", "-c", branch, base.unwrap_or("HEAD")])?;
    }
    seed::seed(&main, &path)?;
    Ok(())
}

/// Deletes the worktree and its `Library`. The branch stays.
pub fn remove(from: &Path, path: &Path) -> Result<()> {
    let main = main_checkout(from)?;
    let path = guard(&main, path)?;
    // --force because Git refuses seeded files and submodules. `guard` has checked the rest.
    git(
        &main,
        &["worktree", "remove", "--force", &path.to_string_lossy()],
    )?;
    Ok(())
}

/// Refuses anything that would lose work.
fn guard(main: &Path, path: &Path) -> Result<PathBuf> {
    let wanted =
        fs::canonicalize(path).with_context(|| format!("{} does not exist", path.display()))?;
    let tree = list(main)?
        .into_iter()
        .find(|w| fs::canonicalize(&w.path).is_ok_and(|p| p == wanted))
        .with_context(|| format!("{} is not a worktree of this repo", path.display()))?;
    let shown = tree.path.display();
    if tree.main {
        bail!("{shown} is the main checkout");
    }
    if tree.editor_open {
        bail!("Unity is open in {shown}");
    }
    if tree.dirty {
        bail!("{shown} has uncommitted changes");
    }
    let has_remote = !git(main, &["remote"])?.trim().is_empty();
    if has_remote || tree.branch.is_none() {
        let mut args = vec!["rev-list", "--count", "HEAD", "--not", "--remotes"];
        if tree.branch.is_none() {
            args.push("--branches");
        }
        if git(&tree.path, &args)?.trim() != "0" {
            bail!("{shown} has commits that are not pushed");
        }
    }
    Ok(tree.path)
}

fn copy_library(main: &Path, worktree: &Path) -> Result<Option<PathBuf>> {
    let Some(project) = project_in(worktree) else {
        return Ok(None);
    };
    let version = version_of(&project);
    let donor = list(main)?
        .into_iter()
        .filter(|w| w.path != worktree && w.has_library && !w.editor_open)
        .filter_map(|w| project_in(&w.path))
        .find(|p| version_of(p) == version);
    let Some(donor) = donor else {
        return Ok(None);
    };
    // Copied under another name first, so an interrupted copy is never taken for a full import.
    let partial = project.join("Library.partial");
    seed::copy_tree(&donor.join("Library"), &partial)?;
    fs::rename(&partial, project.join("Library"))?;
    Ok(Some(donor))
}

/// The Unity project in `root`, or one folder below it.
pub fn project_in(root: &Path) -> Option<PathBuf> {
    let is_project = |p: &Path| p.join(VERSION_FILE).is_file();
    if is_project(root) {
        return Some(root.to_path_buf());
    }
    fs::read_dir(root)
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .find(|p| is_project(p))
}

/// Only the version itself: Git on Windows may check the file out with other line endings.
pub fn version_of(project: &Path) -> Option<String> {
    let text = fs::read_to_string(project.join(VERSION_FILE)).ok()?;
    let version = text
        .lines()
        .find_map(|l| l.strip_prefix("m_EditorVersion:"))?;
    Some(version.trim().to_string())
}

fn editor_open(project: &Path) -> bool {
    project.join("Temp/UnityLockfile").exists()
}

/// Seeded files do not count, as long as they still match the main checkout.
fn is_dirty(main: &Path, path: &Path) -> Result<bool> {
    let mut args = vec![
        "status".to_string(),
        "--porcelain".into(),
        "--".into(),
        ".".into(),
    ];
    for entry in seed::entries(main)? {
        if path != main && seed::same_tree(&main.join(&entry), &path.join(&entry)) {
            args.push(format!(
                ":(exclude){}",
                entry.to_string_lossy().replace('\\', "/")
            ));
        }
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    Ok(!git(path, &args)?.trim().is_empty())
}

fn branch_exists(repo: &Path, branch: &str) -> bool {
    git(
        repo,
        &[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .is_ok()
}

/// The main checkout, also when called from inside a worktree.
pub fn main_checkout(from: &Path) -> Result<PathBuf> {
    let text = git(from, &["worktree", "list", "--porcelain"])?;
    text.lines()
        .find_map(|l| l.strip_prefix("worktree "))
        .map(PathBuf::from)
        .context("could not find the main checkout")
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .context("could not run git")?;
    if !output.status.success() {
        bail!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
