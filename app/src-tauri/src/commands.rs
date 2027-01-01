//! What the UI can ask for. Thin wrappers over `dot_core`; the shapes match `app/src/lib/types.ts`.

use dot_core::diff::{self, FileDiff, Keep};
use dot_core::links::{self, Status};
use dot_core::manifest::{Item, Kind, Manifest};
use dot_core::packages::{self as pkg, Elevate, Manager, PackageState};
use dot_core::repo;
use dot_core::report::{self, Draft, GitHub, Sent};
use dot_core::scan::{self, Event};
use dot_core::system::{self, System};
use dot_core::{Machine, Os, find_repo};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use tauri::ipc::Channel;

type CmdResult<T> = Result<T, String>;

fn text(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    system: System,
    repo: Option<String>,
    git: Option<repo::State>,
    links: Vec<LinkRow>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkRow {
    id: String,
    name: String,
    /// Path inside the repo.
    source: String,
    target: String,
    merged: bool,
    status: Option<Status>,
    problem: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRow {
    id: String,
    name: String,
    target: String,
    merged: bool,
    status: Status,
    backup: Option<String>,
    /// The earlier file `undo` would put back.
    previous: Option<String>,
    /// Every file that reads differently afterwards. For an applied link, since the earlier file.
    files: Vec<FileDiff>,
    problem: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Packages {
    manager: Option<Manager>,
    items: Vec<PackageState>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    configs: Vec<ConfigRow>,
    new_repo: String,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Looking {
    Found { repo: String },
    At { folders: usize, now: String },
}

#[derive(Serialize)]
pub struct ConfigRow {
    name: &'static str,
    target: &'static str,
    secret: bool,
}

struct Context {
    machine: Machine,
    repo: PathBuf,
    manifest: Manifest,
}

impl Context {
    fn open() -> CmdResult<Self> {
        let machine = Machine::current().map_err(text)?;
        let repo = find_repo(&machine).map_err(text)?;
        let manifest = Manifest::load(&repo).map_err(text)?;
        Ok(Self {
            machine,
            repo,
            manifest,
        })
    }

    fn items(&self) -> CmdResult<Vec<Item>> {
        self.manifest.items(&self.repo, &self.machine).map_err(text)
    }

    fn item(&self, wanted: &str) -> CmdResult<Item> {
        self.items()?
            .into_iter()
            .find(|item| id(item) == wanted)
            .ok_or_else(|| "that file is not in dotfiles.toml".into())
    }
}

/// `~/.zshrc` instead of the full path.
fn short(path: &Path, machine: &Machine) -> String {
    match path.strip_prefix(&machine.home) {
        Ok(rest) => format!("~/{}", rest.display()).replace('\\', "/"),
        Err(_) => path.display().to_string(),
    }
}

fn inside(path: &Path, repo: &Path) -> String {
    let path = path.strip_prefix(repo).unwrap_or(path);
    path.display().to_string().replace('\\', "/")
}

fn id(item: &Item) -> String {
    item.target.display().to_string()
}

/// Adds to the log file.
pub fn note(kind: &str, text: &str) {
    if let Ok(machine) = Machine::current() {
        report::log(&machine, kind, text);
    }
}

/// File work and package managers would freeze the window on the main thread.
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    let done = tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(text)
        .flatten();
    // Every command goes through here, so nothing that fails is missed.
    if let Err(problem) = &done {
        note("error", problem);
    }
    done
}

#[tauri::command]
pub async fn overview() -> CmdResult<Overview> {
    background(|| {
        let machine = Machine::current().map_err(text)?;
        let system = system::detect(&machine);
        if find_repo(&machine).is_err() {
            return Ok(Overview {
                system,
                repo: None,
                git: None,
                links: Vec::new(),
            });
        }
        let context = Context::open()?;
        let links = context
            .items()?
            .iter()
            .map(|item| {
                let status = links::status(item);
                LinkRow {
                    id: id(item),
                    name: item.name.clone(),
                    source: inside(&item.source, &context.repo),
                    target: short(&item.target, &machine),
                    merged: item.kind == Kind::Merge,
                    problem: status.as_ref().err().map(text),
                    status: status.ok(),
                }
            })
            .collect();
        Ok(Overview {
            system,
            repo: Some(short(&context.repo, &machine)),
            git: repo::state(&context.repo),
            links,
        })
    })
    .await
}

#[tauri::command]
pub async fn set_repo(path: String) -> CmdResult<()> {
    background(move || {
        Machine::current()
            .and_then(|m| m.save_repo(&m.expand(&path)))
            .map_err(text)
    })
    .await
}

/// What a new repo could start from, and where it would go.
#[tauri::command]
pub async fn start() -> CmdResult<Start> {
    background(|| {
        let machine = Machine::current().map_err(text)?;
        Ok(Start {
            configs: scan::configs(&machine)
                .into_iter()
                .map(|c| ConfigRow {
                    name: c.name,
                    target: c.target,
                    secret: c.secret,
                })
                .collect(),
            new_repo: short(&scan::new_repo(&machine), &machine),
        })
    })
    .await
}

/// The running search. A new one stops it first, so two never run at once.
static RUNNING: LazyLock<Mutex<Arc<AtomicBool>>> = LazyLock::new(Default::default);

/// Looks through every local drive. Returns when it is done or `stop_search` was called.
#[tauri::command]
pub async fn search(events: Channel<Looking>) -> CmdResult<()> {
    let stop = Arc::new(AtomicBool::new(false));
    let before = std::mem::replace(&mut *RUNNING.lock().map_err(text)?, stop.clone());
    before.store(true, Ordering::Relaxed);
    background(move || {
        let machine = Machine::current().map_err(text)?;
        scan::search(&machine, scan::roots(&machine), &stop, |event| {
            // A closed window no longer listens, and that is fine.
            let _ = events.send(match event {
                Event::Found(path) => Looking::Found {
                    repo: short(path, &machine),
                },
                Event::Looking { folders, now } => Looking::At {
                    folders,
                    now: short(now, &machine),
                },
            });
        });
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn stop_search() -> CmdResult<()> {
    RUNNING.lock().map_err(text)?.store(true, Ordering::Relaxed);
    Ok(())
}

/// Puts back the file that was there before the newest apply.
#[tauri::command]
pub async fn undo(file: String) -> CmdResult<()> {
    background(move || {
        let item = Context::open()?.item(&file)?;
        links::undo(&item).map(|_| ()).map_err(text)
    })
    .await
}

#[tauri::command]
pub async fn pull() -> CmdResult<()> {
    background(|| repo::pull(&Context::open()?.repo).map_err(text)).await
}

#[tauri::command]
pub async fn create_repo(path: String, targets: Vec<String>) -> CmdResult<()> {
    background(move || {
        let machine = Machine::current().map_err(text)?;
        let repo = machine.expand(&path);
        scan::create(&machine, &repo, &targets)
            .and_then(|()| machine.save_repo(&repo))
            .map_err(text)
    })
    .await
}

#[tauri::command]
pub async fn preview(ids: Vec<String>) -> CmdResult<Vec<ChangeRow>> {
    background(move || change(&ids, None)).await
}

/// What stays as it is on this computer, per item.
#[derive(Deserialize)]
pub struct Kept {
    id: String,
    files: Vec<Keep>,
}

#[tauri::command]
pub async fn apply(ids: Vec<String>, kept: Vec<Kept>) -> CmdResult<Vec<ChangeRow>> {
    background(move || change(&ids, Some(&kept))).await
}

/// `kept` is `None` for a look without changing anything.
fn change(ids: &[String], kept: Option<&[Kept]>) -> CmdResult<Vec<ChangeRow>> {
    // Before anything changes, or some files would be applied and the rest would fail one by one.
    if kept.is_some() {
        system::allow_links().map_err(text)?;
    }
    let context = Context::open()?;
    let rows = context
        .items()?
        .iter()
        .filter(|item| ids.contains(&id(item)))
        .map(|item| {
            let files = match kept {
                None if matches!(links::status(item), Ok(Status::Ok)) => diff::since(item),
                None => diff::diff(item),
                Some(_) => Ok(Vec::new()),
            };
            let previous = links::previous(item).map(|p| short(&p, &context.machine));
            let result = match kept {
                None => links::apply(item, true),
                Some(kept) => {
                    let mine = kept.iter().find(|k| k.id == id(item));
                    diff::apply_keeping(item, mine.map_or(&[], |k| &k.files))
                }
            };
            let result = result.and_then(|change| Ok((change, files?)));
            // Most messages name the file already. The others get it in front.
            let name = short(&item.target, &context.machine);
            let problem = result.as_ref().err().map(|e| {
                let problem = text(e).replace(&item.target.display().to_string(), &name);
                if problem.contains(&name) {
                    problem
                } else {
                    format!("{name}: {problem}")
                }
            });
            if let (Some(problem), Some(_)) = (&problem, kept) {
                note("error", problem);
            }
            let (done, files) = result.ok().unzip();
            ChangeRow {
                id: id(item),
                name: item.name.clone(),
                target: short(&item.target, &context.machine),
                merged: item.kind == Kind::Merge,
                status: done.as_ref().map_or(Status::Conflict, |c| c.status),
                backup: done
                    .and_then(|c| c.backup)
                    .map(|b| short(&b, &context.machine)),
                files: files.unwrap_or_default(),
                previous,
                problem,
            }
        })
        .collect();
    if kept.is_some() {
        context.machine.save_repo(&context.repo).map_err(text)?;
    }
    Ok(rows)
}

/// Shows a linked file, or the repo itself, in the system's file manager.
#[tauri::command]
pub async fn reveal(file: Option<String>) -> CmdResult<()> {
    background(move || {
        let context = Context::open()?;
        // Only paths the manifest names, never one the page made up.
        let path = match file {
            None => context.repo.clone(),
            Some(wanted) => context.item(&wanted)?.target,
        };
        show(&path, context.machine.os)
    })
    .await
}

/// Shows a file in the system's file manager.
fn show(path: &Path, os: Os) -> CmdResult<()> {
    let mut command = match os {
        Os::Macos => {
            let mut c = Command::new("open");
            c.arg("-R").arg(path);
            c
        }
        Os::Windows => {
            let mut c = Command::new("explorer");
            c.arg("/select,").arg(path);
            c
        }
        Os::Linux => {
            let mut c = Command::new("xdg-open");
            c.arg(path.parent().unwrap_or(path));
            c
        }
    };
    command.spawn().map(|_| ()).map_err(text)
}

/// Gets the permission to make links. Windows shows its own question.
#[tauri::command]
pub async fn allow_links() -> CmdResult<()> {
    background(|| system::allow_links().map_err(text)).await
}

#[tauri::command]
pub async fn packages() -> CmdResult<Packages> {
    background(|| {
        note("step", "Checking packages");
        let context = Context::open()?;
        let found = match pkg::detect(&context.machine) {
            None => Packages {
                manager: None,
                items: Vec::new(),
            },
            Some((manager, program)) => Packages {
                manager: Some(manager),
                items: pkg::states(
                    &context.manifest.packages,
                    manager,
                    &program,
                    &context.machine,
                ),
            },
        };
        note(
            "step",
            &format!("Packages checked: {} listed", found.items.len()),
        );
        Ok(found)
    })
    .await
}

#[tauri::command]
pub async fn install_packages(names: Vec<String>) -> CmdResult<String> {
    background(move || {
        let context = Context::open()?;
        let (manager, program) =
            pkg::detect(&context.machine).ok_or("no supported package manager found")?;
        let packages = &context.manifest.packages;
        let Some(mut command) = pkg::install(packages, &names, manager, &program, Elevate::Pkexec)
        else {
            return Ok(String::new());
        };
        let output = system::hidden(&mut command).output().map_err(text)?;
        let printed = [output.stdout, output.stderr]
            .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_string())
            .join("\n");
        if output.status.success() {
            Ok(printed)
        } else {
            Err(format!("The package manager failed.\n{printed}"))
        }
    })
    .await
}

/// Steps and problems the window knows about.
#[tauri::command]
pub async fn log(kind: String, text: String) -> CmdResult<()> {
    background(move || {
        note(&kind, &text);
        Ok(())
    })
    .await
}

/// What took the app down last time, once.
#[tauri::command]
pub async fn last_crash() -> CmdResult<Option<String>> {
    background(|| Ok(report::last_crash(&Machine::current().map_err(text)?))).await
}

#[tauri::command]
pub async fn show_log() -> CmdResult<()> {
    background(|| {
        let machine = Machine::current().map_err(text)?;
        let file = report::log_file(&machine);
        if !file.exists() {
            note("step", "Opened the log");
        }
        show(&file, machine.os)
    })
    .await
}

#[derive(Serialize)]
pub struct Report {
    #[serde(flatten)]
    draft: Draft,
    /// Who it is sent as. `null` when there is no signed-in `gh`, and a browser does the sending.
    account: Option<String>,
}

#[tauri::command]
pub async fn draft_report(app: tauri::AppHandle, problem: Option<String>) -> CmdResult<Report> {
    let version = app.package_info().version.to_string();
    background(move || {
        let machine = Machine::current().map_err(text)?;
        Ok(Report {
            draft: report::draft(&machine, &version, problem.as_deref()),
            account: GitHub::find(&machine).map(|g| g.account),
        })
    })
    .await
}

/// Sends with `gh`. What a person typed is cleaned too, before it becomes public.
#[tauri::command]
pub async fn send_report(
    title: String,
    body: String,
    print: String,
    again: bool,
) -> CmdResult<Sent> {
    background(move || {
        let machine = Machine::current().map_err(text)?;
        let github = GitHub::find(&machine).ok_or("the GitHub command is not signed in")?;
        let (title, body) = (
            report::clean(&machine, &title),
            report::clean(&machine, &body),
        );
        github.send(&title, &body, &print, again).map_err(text)
    })
    .await
}

/// Opens GitHub with the issue filled in. True when it was too long and had to be cut.
#[tauri::command]
pub async fn open_report(title: String, body: String) -> CmdResult<bool> {
    background(move || {
        let machine = Machine::current().map_err(text)?;
        // Windows refuses addresses past about 2,000 characters.
        let max = if machine.os == Os::Windows {
            2_000
        } else {
            7_000
        };
        let (title, body) = (
            report::clean(&machine, &title),
            report::clean(&machine, &body),
        );
        let (url, cut) = report::issue_page(&title, &body, max);
        browse(&url, machine.os)?;
        Ok(cut)
    })
    .await
}

/// Opens an issue that was sent or found.
#[tauri::command]
pub async fn open_issue(url: String) -> CmdResult<()> {
    background(move || {
        // The address comes back from the window, so it has to be what it claims to be.
        if !url.starts_with("https://github.com/") {
            return Err("that is not a GitHub address".into());
        }
        browse(&url, Os::current())
    })
    .await
}

fn browse(url: &str, os: Os) -> CmdResult<()> {
    let (program, args): (_, &[&str]) = match os {
        Os::Macos => ("open", &[]),
        Os::Windows => ("rundll32", &["url.dll,FileProtocolHandler"]),
        Os::Linux => ("xdg-open", &[]),
    };
    Command::new(program)
        .args(args)
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(text)
}
