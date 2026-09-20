//! The `dot` command. Thin: every decision lives in `dot-core`.

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use dot_core::links::{self, Status};
use dot_core::manifest::Manifest;
use dot_core::packages::{self, Elevate};
use dot_core::{Machine, find_repo, hooks, seed, system, unity};
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "dot",
    version,
    about = "Link, check and install these dotfiles"
)]
struct Cli {
    /// The dotfiles repo. Found automatically after the first `dot apply`.
    #[arg(long, global = true)]
    repo: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show what this computer is, and what it needs before the first apply
    System,
    /// Show how this machine compares with the repo
    Status,
    /// Like status, but exits with 1 when something does not match
    Check,
    /// Make this machine match the repo
    Apply {
        /// Show what would change, and change nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// List the packages, or install the missing ones
    Packages {
        #[arg(long)]
        install: bool,
    },
    /// Git worktrees for Unity, with Library already imported
    Unity {
        #[command(subcommand)]
        command: UnityCmd,
    },
    /// Copy the files in .worktreeinclude into a worktree
    Seed { path: PathBuf },
    /// Called by Claude Code
    #[command(hide = true)]
    Hook {
        #[command(subcommand)]
        command: HookCmd,
    },
}

#[derive(Subcommand)]
enum UnityCmd {
    /// Create a worktree for a branch
    New {
        branch: String,
        /// Where a new branch starts. Defaults to the current commit
        #[arg(long)]
        base: Option<String>,
    },
    /// List worktrees and whether they are safe to reuse
    List,
    /// Switch a worktree to another branch and keep its Library
    Recycle {
        path: PathBuf,
        branch: String,
        #[arg(long)]
        base: Option<String>,
    },
    /// Delete a worktree. The branch stays
    Remove { path: PathBuf },
}

#[derive(Subcommand)]
enum HookCmd {
    Unity,
    Seed,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("dot: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let here = std::env::current_dir()?;
    match cli.command {
        Cmd::System => {
            show_system()?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Status => show(cli.repo).map(|_| ExitCode::SUCCESS),
        Cmd::Check => show(cli.repo).map(|matches| ExitCode::from(u8::from(!matches))),
        Cmd::Apply { dry_run } => apply(cli.repo, dry_run),
        Cmd::Packages { install } => list_packages(cli.repo, install),
        Cmd::Unity { command } => run_unity(command, &here),
        Cmd::Seed { path } => {
            let copied = seed::seed(&unity::main_checkout(&path)?, &path)?;
            copied
                .iter()
                .for_each(|p| println!("copied {}", p.display()));
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Hook { command } => {
            run_hook(command);
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn open(repo: Option<PathBuf>) -> Result<(PathBuf, Manifest, Machine)> {
    let machine = Machine::current()?;
    let repo = match repo {
        Some(path) => std::path::absolute(path)?,
        None => find_repo(&machine)?,
    };
    let manifest = Manifest::load(&repo)?;
    Ok((repo, manifest, machine))
}

fn show_system() -> Result<()> {
    let machine = Machine::current()?;
    let found = system::detect(&machine);
    let wsl = if found.wsl { " on WSL" } else { "" };
    println!("{:<9} {}{wsl}, {}", "system", found.name, found.arch);
    if let Some(shell) = found.shell {
        println!("{:<9} {shell}", "shell");
    }
    if let Some((_, program)) = packages::detect(&machine) {
        println!("{:<9} {}", "packages", program.display());
    }
    for need in found.needs {
        match need {
            system::Need::Manager { name, command } => {
                println!(
                    "{:<9} {name}. Install it with:\n{:<9} {command}",
                    "needs", ""
                )
            }
            system::Need::DeveloperMode => println!(
                "{:<9} Developer Mode. Turn it on in Settings > System > For developers",
                "needs"
            ),
        }
    }
    Ok(())
}

fn show(repo: Option<PathBuf>) -> Result<bool> {
    let (repo, manifest, machine) = open(repo)?;
    let mut matches = true;
    for item in manifest.items(&repo, &machine)? {
        let status = links::status(&item)?;
        matches &= status == Status::Ok;
        println!("{:<9} {}", label(status), item.target.display());
    }
    Ok(matches)
}

fn apply(repo: Option<PathBuf>, dry_run: bool) -> Result<ExitCode> {
    let (repo, manifest, machine) = open(repo)?;
    let mut failed = false;
    for item in manifest.items(&repo, &machine)? {
        match links::apply(&item, dry_run) {
            Ok(change) => {
                let verb = match (change.status, dry_run) {
                    (Status::Ok, _) => "ok",
                    (_, true) => "would set",
                    (_, false) => "set",
                };
                println!("{verb:<9} {}", change.target.display());
                if let Some(backup) = change.backup {
                    println!("{:<9} backup: {}", "", backup.display());
                }
            }
            Err(error) => {
                failed = true;
                eprintln!("failed    {}: {error:#}", item.target.display());
            }
        }
    }
    if !dry_run {
        machine.save_repo(&repo)?;
    }
    Ok(ExitCode::from(u8::from(failed)))
}

fn list_packages(repo: Option<PathBuf>, install: bool) -> Result<ExitCode> {
    let (_, manifest, machine) = open(repo)?;
    let (manager, program) =
        packages::detect(&machine).context("no supported package manager found")?;
    let states = packages::states(&manifest.packages, manager, &program, &machine);
    for state in &states {
        let mark = if state.installed { "ok" } else { "missing" };
        println!("{mark:<9} {:<24} {}", state.name, state.about);
    }
    if install {
        let missing: Vec<String> = states
            .into_iter()
            .filter(|s| !s.installed)
            .map(|s| s.name)
            .collect();
        if let Some(mut command) = packages::install(
            &manifest.packages,
            &missing,
            manager,
            &program,
            Elevate::Sudo,
        ) && !command.status()?.success()
        {
            bail!("the package manager failed");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn run_unity(command: UnityCmd, here: &std::path::Path) -> Result<ExitCode> {
    match command {
        UnityCmd::New { branch, base } => {
            let made = unity::create(here, &branch, base.as_deref())?;
            println!("{}", made.path.display());
            match made.library_from {
                Some(from) => println!("Library copied from {}", from.display()),
                None => println!("No Library to copy. Unity will import from scratch"),
            }
            for path in made.seeded {
                println!("copied {}", path.display());
            }
        }
        UnityCmd::List => {
            for tree in unity::list(here)? {
                let mut notes = Vec::new();
                for (on, note) in [
                    (tree.main, "main"),
                    (tree.has_library, "library"),
                    (tree.editor_open, "editor open"),
                    (tree.dirty, "uncommitted changes"),
                ] {
                    if on {
                        notes.push(note);
                    }
                }
                let branch = tree.branch.as_deref().unwrap_or("(detached)");
                println!("{}  {branch}  [{}]", tree.path.display(), notes.join(", "));
            }
        }
        UnityCmd::Recycle { path, branch, base } => {
            unity::recycle(here, &path, &branch, base.as_deref())?;
            println!("{} is now on {branch}", path.display());
        }
        UnityCmd::Remove { path } => {
            if here.starts_with(std::path::absolute(&path)?) {
                bail!("leave {} first", path.display());
            }
            unity::remove(here, &path)?;
            println!("removed {}", path.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn run_hook(command: HookCmd) {
    match command {
        HookCmd::Unity => {
            let dir = std::env::var_os("CLAUDE_PROJECT_DIR")
                .map(PathBuf::from)
                .or_else(|| std::env::current_dir().ok());
            if let Some(note) = dir.and_then(|d| hooks::unity_note(&d)) {
                println!("{note}");
            }
        }
        HookCmd::Seed => {
            let mut payload = String::new();
            if std::io::stdin().read_to_string(&mut payload).is_ok() {
                hooks::seed_from_payload(&payload);
            }
        }
    }
}

fn label(status: Status) -> &'static str {
    match status {
        Status::Ok => "ok",
        Status::Missing => "missing",
        Status::Drift => "drift",
        Status::Conflict => "conflict",
    }
}
