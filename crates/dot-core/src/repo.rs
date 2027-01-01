//! The dotfiles repo as a Git repo. Configs are links into it, so editing one changes the repo.

use crate::system::hidden;
use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct State {
    pub branch: Option<String>,
    /// Files changed and not committed.
    pub changed: usize,
    /// Commits only this computer has.
    pub ahead: usize,
    /// Commits to get, as of the last time Git asked the server.
    pub behind: usize,
    /// There is a server to get changes from.
    pub remote: bool,
}

/// `None` for a folder that is not a Git repo.
pub fn state(repo: &Path) -> Option<State> {
    let out = git(repo, &["status", "--porcelain=v2", "--branch"])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| parse(&String::from_utf8_lossy(&out.stdout)))
}

fn parse(text: &str) -> State {
    let mut state = State::default();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("# branch.head ") {
            state.branch = (name != "(detached)").then(|| name.to_string());
        } else if line.starts_with("# branch.upstream ") {
            state.remote = true;
        } else if let Some(counts) = line.strip_prefix("# branch.ab ") {
            let mut counts = counts
                .split(' ')
                .map(|n| n.trim_start_matches(['+', '-']).parse().unwrap_or(0));
            state.ahead = counts.next().unwrap_or(0);
            state.behind = counts.next().unwrap_or(0);
        } else if !line.starts_with('#') {
            state.changed += 1;
        }
    }
    state
}

/// Gets the newest commits. Refuses when that would need a merge.
pub fn pull(repo: &Path) -> Result<()> {
    let out = git(repo, &["pull", "--ff-only", "--quiet"])
        // A window has nowhere to type a password.
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .context("could not run git")?;
    if !out.status.success() {
        bail!(
            "git could not get the latest version.\n{}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

fn git(repo: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    hidden(&mut command).arg("-C").arg(repo).args(args);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_branch_changes_and_distance() {
        let text = "# branch.oid abc\n# branch.head dev\n# branch.upstream origin/dev\n# branch.ab +2 -1\n1 .M N... 100644 100644 100644 a a shell/zshrc\n? notes.txt\n";
        assert_eq!(
            parse(text),
            State {
                branch: Some("dev".into()),
                changed: 2,
                ahead: 2,
                behind: 1,
                remote: true
            }
        );
        assert_eq!(parse("# branch.head (detached)\n"), State::default());
    }
}
