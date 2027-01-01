//! The `dot` command. Thin: every decision lives in `dot-core`.

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use dot_core::diff::{self, Block, Line};
use dot_core::links::{self, Status};
use dot_core::manifest::{Item, Manifest};
use dot_core::packages::{self, Elevate};
use dot_core::scan::Event;
use dot_core::{Machine, find_repo, hooks, report, scan, seed, system, unity};
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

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
    /// Find your dotfiles, or make new ones from the configs here. Asks before each step
    Setup,
    /// Show what this computer is, and what it needs before the first apply
    System,
    /// Let Windows make links without being an administrator. Asks for permission once
    AllowLinks,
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
    /// Show what apply would change inside the files
    Diff {
        /// Only this one, such as ~/.zshrc
        path: Option<PathBuf>,
    },
    /// Put back the file that was there before apply
    Undo {
        /// Such as ~/.zshrc
        path: PathBuf,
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
            if let Ok(machine) = Machine::current() {
                report::log(&machine, "error", &format!("dot: {error:#}"));
            }
            eprintln!("dot: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let here = std::env::current_dir()?;
    match cli.command {
        Cmd::Setup => setup(),
        Cmd::System => {
            show_system()?;
            Ok(ExitCode::SUCCESS)
        }
        Cmd::AllowLinks => {
            system::allow_links()?;
            println!("Links are allowed");
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Status => show(cli.repo).map(|_| ExitCode::SUCCESS),
        Cmd::Check => show(cli.repo).map(|matches| ExitCode::from(u8::from(!matches))),
        Cmd::Apply { dry_run } => apply(cli.repo, dry_run),
        Cmd::Diff { path } => show_diff(cli.repo, path),
        Cmd::Undo { path } => undo(cli.repo, &path),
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

fn setup() -> Result<ExitCode> {
    if !std::io::stdin().is_terminal() {
        bail!("setup asks questions, so it needs a terminal");
    }
    let machine = Machine::current()?;
    for repo in search(&machine) {
        if ask(&format!("Found {}. Is this yours?", repo.display()))? {
            return preview_and_apply(repo);
        }
    }
    println!("No dotfiles to use.");
    let (keep, secret): (Vec<_>, Vec<_>) =
        scan::configs(&machine).into_iter().partition(|c| !c.secret);
    for config in &keep {
        println!("{:<9} {}", "copy", config.target);
    }
    for config in &secret {
        println!("{:<9} {}  looks like it holds a key", "skip", config.target);
    }
    let path = scan::new_repo(&machine);
    if !ask(&format!("Create {} from these?", path.display()))? {
        return Ok(ExitCode::SUCCESS);
    }
    let targets: Vec<String> = keep.iter().map(|c| c.target.to_string()).collect();
    scan::create(&machine, &path, &targets)?;
    println!("{:<9} {}", "created", path.display());
    preview_and_apply(path)
}

/// Every local drive. It takes under a minute, and a repo can be anywhere.
fn search(machine: &Machine) -> Vec<PathBuf> {
    let roots = scan::roots(machine);
    let found = scan::search(machine, roots, &AtomicBool::new(false), |event| {
        if let Event::Looking { folders, .. } = event {
            print!("\rLooked in {folders} folders");
            let _ = std::io::stdout().flush();
        }
    });
    println!();
    found
}

fn preview_and_apply(repo: PathBuf) -> Result<ExitCode> {
    Machine::current()?.save_repo(&repo)?;
    // Problems are printed line by line, and the question below still makes sense.
    apply(Some(repo.clone()), true).map(drop)?;
    if ask("Apply this?")? {
        apply(Some(repo), false)
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

/// Only a clear yes counts.
fn ask(question: &str) -> Result<bool> {
    print!("{question} [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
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
            system::Need::Links => println!(
                "{:<9} Permission to make links. Run: dot allow-links",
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
    // Asked before anything changes, so it is all or nothing.
    if !dry_run && !system::links_allowed() {
        if !std::io::stdin().is_terminal()
            || !ask("Windows needs your permission to make links. Ask it now?")?
        {
            bail!(
                "Windows does not allow links yet. Run `dot allow-links` first. Nothing was changed"
            );
        }
        system::allow_links()?;
    }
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

/// The item whose target is `path`.
fn find(items: Vec<Item>, path: &Path) -> Result<Item> {
    // The folder may be reached through a link. The file itself is one, so only its folder is resolved.
    let real = |p: &Path| {
        let folder = p.parent().and_then(|f| f.canonicalize().ok());
        folder.zip(p.file_name()).map(|(f, name)| f.join(name))
    };
    let path = std::path::absolute(path)?;
    let wanted = real(&path);
    items
        .into_iter()
        .find(|i| i.target == path || (wanted.is_some() && real(&i.target) == wanted))
        .with_context(|| format!("{} is not in dotfiles.toml", path.display()))
}

fn show_diff(repo: Option<PathBuf>, path: Option<PathBuf>) -> Result<ExitCode> {
    let (repo, manifest, machine) = open(repo)?;
    let mut items = manifest.items(&repo, &machine)?;
    if let Some(path) = path {
        items = vec![find(items, &path)?];
    }
    let colour = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    for item in items {
        for file in diff::diff(&item)? {
            println!(
                "{}",
                painted(
                    colour,
                    "1",
                    &format!(
                        "{}  +{} -{}",
                        diff::join(&item.target, &file.path).display(),
                        file.added,
                        file.removed
                    )
                )
            );
            if let Some(note) = file.note {
                println!("  {note}");
            }
            print_blocks(&file.blocks, colour);
            println!();
        }
    }
    Ok(ExitCode::SUCCESS)
}

const AROUND: usize = 3;

fn print_blocks(blocks: &[Block], colour: bool) {
    let text = |line: &Line| {
        line.parts
            .iter()
            .map(|p| p.text.as_str())
            .collect::<String>()
    };
    for (i, block) in blocks.iter().enumerate() {
        match block {
            Block::Same { lines } => {
                // Only the lines next to a change are worth the space.
                let head = if i == 0 { 0 } else { AROUND.min(lines.len()) };
                let tail = if i + 1 == blocks.len() { 0 } else { AROUND };
                let tail = lines.len().saturating_sub(tail).max(head);
                lines[..head].iter().for_each(|l| println!("  {}", text(l)));
                if tail > head {
                    println!(
                        "{}",
                        painted(
                            colour,
                            "2",
                            &format!("  ... {} lines the same", tail - head)
                        )
                    );
                }
                lines[tail..].iter().for_each(|l| println!("  {}", text(l)));
            }
            Block::Change { old, new, .. } => {
                for line in old {
                    println!("{}", painted(colour, "31", &format!("- {}", text(line))));
                }
                for line in new {
                    println!("{}", painted(colour, "32", &format!("+ {}", text(line))));
                }
            }
        }
    }
}

fn painted(colour: bool, code: &str, text: &str) -> String {
    if colour {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

fn undo(repo: Option<PathBuf>, path: &Path) -> Result<ExitCode> {
    let (repo, manifest, machine) = open(repo)?;
    let item = find(manifest.items(&repo, &machine)?, path)?;
    links::undo(&item)?;
    println!("{:<9} {}", "restored", item.target.display());
    Ok(ExitCode::SUCCESS)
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
