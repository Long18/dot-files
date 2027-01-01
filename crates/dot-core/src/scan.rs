//! First run: finding a dotfiles repo on this computer, or making one from the configs already here.

use crate::manifest::{self, target_for};
use crate::{Machine, Os, is_repo, seed, system};
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub name: &'static str,
    /// As written in the manifest, such as `~/.zshrc`. Also the id for `create`.
    pub target: &'static str,
    /// A line looks like a password or key, so it should not go into a repo without a look.
    pub secret: bool,
}

struct Known {
    name: &'static str,
    source: &'static str,
    files: &'static [&'static str],
    targets: &'static [(&'static str, &'static str)],
}

const fn file(
    name: &'static str,
    source: &'static str,
    targets: &'static [(&'static str, &'static str)],
) -> Known {
    Known {
        name,
        source,
        files: &[],
        targets,
    }
}

const KNOWN: &[Known] = &[
    file("Zsh", "shell/zshrc", &[("unix", "~/.zshrc")]),
    file("Bash", "shell/bashrc", &[("unix", "~/.bashrc")]),
    file(
        "PowerShell",
        "shell/profile.ps1",
        &[(
            "windows",
            "~/Documents/PowerShell/Microsoft.PowerShell_profile.ps1",
        )],
    ),
    file("Git", "git/gitconfig", &[("all", "~/.gitconfig")]),
    file("Vim", "vim/vimrc", &[("all", "~/.vimrc")]),
    file("IdeaVim", "vim/ideavimrc", &[("all", "~/.ideavimrc")]),
    Known {
        name: "Neovim",
        source: "neovim",
        // Not the whole folder, because plugins are often installed inside it
        files: &[
            "init.lua",
            "init.vim",
            "ginit.vim",
            "coc-settings.json",
            "lazy-lock.json",
            "lua",
            "after",
            "settings",
        ],
        targets: &[
            ("unix", "~/.config/nvim"),
            ("windows", "~/AppData/Local/nvim"),
        ],
    },
    file("tmux", "tmux/tmux.conf", &[("unix", "~/.tmux.conf")]),
    file(
        "Starship",
        "shell/starship.toml",
        &[("all", "~/.config/starship.toml")],
    ),
    file(
        "WezTerm",
        "terminal/wezterm.lua",
        &[("all", "~/.wezterm.lua")],
    ),
    file(
        "Ghostty",
        "terminal/ghostty",
        &[("unix", "~/.config/ghostty/config")],
    ),
    file(
        "Claude Code rules",
        "agents/CLAUDE.md",
        &[("all", "~/.claude/CLAUDE.md")],
    ),
    file(
        "Codex rules",
        "agents/AGENTS.md",
        &[("all", "~/.codex/AGENTS.md")],
    ),
];

/// Generated, or never yours to edit. Skipped wherever they are.
const SKIP: &[&str] = &[
    "$RECYCLE.BIN",
    ".Trash",
    ".cache",
    ".git",
    ".npm",
    "Caches",
    "DerivedData",
    "System Volume Information",
    "node_modules",
];
/// Folders macOS shows as one file. Opening some of them asks for permission.
const BUNDLES: &[&str] = &[
    "app",
    "bundle",
    "framework",
    "musiclibrary",
    "photoslibrary",
    "tvlibrary",
];
/// Parts of the system itself.
const SYSTEM: &[&str] = &[
    "/System",
    "/Library",
    "/bin",
    "/boot",
    "/cores",
    "/dev",
    "/lib",
    "/lib64",
    "/private/var",
    "/proc",
    "/run",
    "/sbin",
    "/snap",
    "/sys",
    "/usr",
    "/var",
];

pub fn configs(machine: &Machine) -> Vec<Config> {
    present(machine).map(|(_, c)| c).collect()
}

/// Where a new repo would go. Nothing is there yet.
pub fn new_repo(machine: &Machine) -> PathBuf {
    std::iter::once("dotfiles".to_string())
        .chain((2..).map(|n| format!("dotfiles-{n}")))
        .map(|name| machine.home.join(name))
        .find(|p| fs::symlink_metadata(p).is_err())
        .expect("there is always a free name")
}

/// Home first, then every other local drive. Network drives are left out: they are not this
/// computer, and a slow one would hold everything up.
pub fn roots(machine: &Machine) -> Vec<PathBuf> {
    let mut roots = vec![machine.home.clone()];
    if machine.os == Os::Windows {
        roots.extend(
            ('A'..='Z')
                .map(|letter| PathBuf::from(format!("{letter}:\\")))
                // A mapped network drive resolves to \\?\UNC\server\share.
                .filter(|d| {
                    fs::canonicalize(d).is_ok_and(|p| !p.to_string_lossy().contains("UNC"))
                }),
        );
    } else {
        roots.push(PathBuf::from("/"));
    }
    roots
}

pub enum Event<'a> {
    Found(&'a Path),
    /// Sent a few times a second.
    Looking {
        folders: usize,
        now: &'a Path,
    },
}

struct Queue {
    folders: VecDeque<PathBuf>,
    /// Workers reading a folder right now. They may still add more.
    busy: usize,
    done: usize,
    now: PathBuf,
}

/// Looks through `roots` for folders with a `dotfiles.toml`, closest to home first.
pub fn search(
    machine: &Machine,
    roots: Vec<PathBuf>,
    stop: &AtomicBool,
    mut on: impl FnMut(Event),
) -> Vec<PathBuf> {
    let skip = not_local();
    let home = &machine.home;
    let queue = Mutex::new(Queue {
        now: home.clone(),
        folders: roots.into(),
        busy: 0,
        done: 0,
    });
    let more = Condvar::new();
    let (found, finds) = mpsc::channel();
    let mut repos = Vec::new();
    std::thread::scope(|scope| {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        for _ in 0..threads {
            let (found, queue, more, skip) = (found.clone(), &queue, &more, &skip);
            scope.spawn(move || {
                let mut q = queue.lock().unwrap();
                while !stop.load(Ordering::Relaxed) {
                    let Some(folder) = q.folders.pop_front() else {
                        if q.busy == 0 {
                            break;
                        }
                        q = more.wait(q).unwrap();
                        continue;
                    };
                    q.busy += 1;
                    q.done += 1;
                    q.now.clone_from(&folder);
                    drop(q);
                    let inside = look(&folder, home, skip);
                    if inside.is_none() {
                        let _ = found.send(folder);
                    }
                    q = queue.lock().unwrap();
                    q.folders.extend(inside.unwrap_or_default());
                    q.busy -= 1;
                    more.notify_all();
                }
                more.notify_all();
            });
        }
        drop(found);
        loop {
            match finds.recv_timeout(Duration::from_millis(120)) {
                Ok(repo) => {
                    on(Event::Found(&repo));
                    repos.push(repo);
                }
                Err(RecvTimeoutError::Timeout) => {
                    let (folders, now) = {
                        let q = queue.lock().unwrap();
                        (q.done, q.now.clone())
                    };
                    on(Event::Looking { folders, now: &now });
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    repos.sort_by_key(|p| (!p.starts_with(home), p.components().count(), p.clone()));
    repos
}

/// The folders to look in next. `None` when this one is a dotfiles repo.
fn look(folder: &Path, home: &Path, skip: &[PathBuf]) -> Option<Vec<PathBuf>> {
    if is_repo(folder) {
        return None;
    }
    // Folders this user may not read are skipped.
    let Ok(entries) = fs::read_dir(folder) else {
        return Some(Vec::new());
    };
    let unity = folder.join("ProjectSettings").is_dir();
    let inside = entries
        .flatten()
        // Links are not followed, so nothing is read twice and no loop is possible.
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name();
            let name = name.to_str()?;
            let path = e.path();
            if SKIP.contains(&name)
                || path == home
                || skip.contains(&path)
                || (unity && matches!(name, "Library" | "Temp"))
                || (name == "target" && path.join("CACHEDIR.TAG").exists())
                || (name == "Windows" && folder.parent().is_none())
                || path
                    .extension()
                    .is_some_and(|x| BUNDLES.iter().any(|b| x.eq_ignore_ascii_case(b)))
            {
                return None;
            }
            // App data. Only iCloud Drive in it holds files people put there.
            if name == "Library" && (folder == home || folder.parent() == Some(Path::new("/Users")))
            {
                let cloud = path.join("Mobile Documents");
                return cloud.is_dir().then_some(cloud);
            }
            Some(path)
        })
        .collect();
    Some(inside)
}

/// System folders, and places where a network drive is mounted.
fn not_local() -> Vec<PathBuf> {
    let mut skip: Vec<PathBuf> = SYSTEM.iter().map(PathBuf::from).collect();
    if cfg!(target_os = "macos") {
        // `//me@server/share on /Volumes/share (smbfs, nodev)`. Disks are /dev/...
        // A plugged-in iPhone is mounted too, and macOS calls that one local.
        let text = system::output("/sbin/mount", &[]).unwrap_or_default();
        skip.extend(text.lines().filter_map(|line| {
            let (device, path) = line.rsplit_once(" (")?.0.split_once(" on ")?;
            (!device.starts_with("/dev/")).then(|| PathBuf::from(path))
        }));
    } else if cfg!(target_os = "linux") {
        // `server:/share /mnt/share nfs4 rw 0 0`. Real disks are /dev/...
        let text = fs::read_to_string("/proc/mounts").unwrap_or_default();
        skip.extend(text.lines().filter_map(|line| {
            let mut parts = line.split(' ');
            let (device, path) = (parts.next()?, parts.next()?);
            (path != "/" && !device.starts_with("/dev/"))
                .then(|| PathBuf::from(path.replace("\\040", " ")))
        }));
    }
    skip
}

fn present(machine: &Machine) -> impl Iterator<Item = (&'static Known, Config)> {
    KNOWN.iter().filter_map(|known| {
        let targets: BTreeMap<String, String> = known
            .targets
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let chosen = target_for(&targets, machine.os)?;
        let target = known.targets.iter().find(|(_, t)| *t == chosen)?.1;
        let paths = existing(known, &machine.expand(target));
        (!paths.is_empty()).then(|| {
            let secret = paths.iter().any(|(_, p)| has_secret(p));
            (
                known,
                Config {
                    name: known.name,
                    target,
                    secret,
                },
            )
        })
    })
}

/// Where each part goes inside the repo, and where it is now.
fn existing(known: &Known, target: &Path) -> Vec<(PathBuf, PathBuf)> {
    let source = Path::new(known.source);
    let all = if known.files.is_empty() {
        vec![(source.to_path_buf(), target.to_path_buf())]
    } else {
        known
            .files
            .iter()
            .map(|f| (source.join(f), target.join(f)))
            .collect()
    };
    all.into_iter().filter(|(_, p)| p.exists()).collect()
}

fn has_secret(path: &Path) -> bool {
    if path.is_dir() {
        return fs::read_dir(path)
            .is_ok_and(|entries| entries.flatten().any(|e| has_secret(&e.path())));
    }
    fs::read_to_string(path).is_ok_and(|text| text.lines().any(looks_secret))
}

/// `export API_KEY="abc12345"`, but not `API_KEY=$OTHER` or a comment.
pub(crate) fn looks_secret(line: &str) -> bool {
    let line = line.trim();
    if line.starts_with(['#', '"']) || line.starts_with("--") {
        return false;
    }
    let Some((name, value)) = line.split_once(['=', ':']) else {
        return false;
    };
    let name = name.trim().to_uppercase();
    let value = value.trim().trim_matches(['"', '\'']);
    ["KEY", "TOKEN", "SECRET", "PASSWORD"]
        .iter()
        .any(|word| name.ends_with(word))
        && value.len() >= 8
        && !value.starts_with(['$', '~', '/'])
        && !value.contains(char::is_whitespace)
}

/// Makes a repo with copies of the chosen configs. The originals stay as they are until `apply`.
pub fn create(machine: &Machine, repo: &Path, targets: &[String]) -> Result<()> {
    if fs::symlink_metadata(repo).is_ok() {
        bail!("{} already exists", repo.display());
    }
    // Built next to its place, so a failure never leaves half a repo that looks finished.
    let mut staged = repo.as_os_str().to_owned();
    staged.push(".new");
    let staged = PathBuf::from(staged);
    fs::create_dir(&staged).with_context(|| format!("could not create {}", staged.display()))?;
    let built = fill(machine, &staged, targets).and_then(|()| {
        fs::rename(&staged, repo).with_context(|| format!("could not create {}", repo.display()))
    });
    if built.is_err() {
        let _ = fs::remove_dir_all(&staged);
    }
    built
}

fn fill(machine: &Machine, repo: &Path, targets: &[String]) -> Result<()> {
    let mut text = String::from(
        "# What goes where. Target keys: macos, linux, windows, unix (macOS and Linux), all.\n",
    );
    for (known, config) in present(machine) {
        if !targets.iter().any(|t| t == config.target) {
            continue;
        }
        let paths = existing(known, &machine.expand(config.target));
        for (inside, from) in &paths {
            let to = repo.join(inside);
            fs::create_dir_all(to.parent().expect("a source has a folder"))?;
            // The real file, also when the config is a link into an older repo
            let from = fs::canonicalize(from)?;
            seed::copy_tree(&from, &to)
                .with_context(|| format!("could not copy {}", from.display()))?;
        }
        write!(
            text,
            "\n[[link]]\nname = {:?}\nsource = {:?}\n",
            known.name, known.source
        )?;
        if !known.files.is_empty() {
            let files: Vec<_> = paths.iter().filter_map(|(p, _)| p.file_name()).collect();
            writeln!(text, "files = {files:?}")?;
        }
        let keys: Vec<String> = known
            .targets
            .iter()
            .map(|(key, target)| format!("{key} = {target:?}"))
            .collect();
        writeln!(text, "target = {{ {} }}", keys.join(", "))?;
    }
    fs::write(repo.join(manifest::FILE), text)?;
    fs::write(repo.join(".gitignore"), "secrets.env\n.DS_Store\n")?;
    // Handy, not required: the app works on a plain folder too.
    let _ = system::hidden(Command::new("git").args(["init", "-q"]).current_dir(repo)).status();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::looks_secret;

    #[test]
    fn spots_keys_but_not_references_to_them() {
        assert!(looks_secret(r#"export OPENAI_API_KEY="abcd1234efgh""#));
        assert!(looks_secret("  password = hunter2hunter2"));
        assert!(!looks_secret("# API_KEY=abcd1234efgh"));
        assert!(!looks_secret(r#"export API_KEY="$OTHER_KEY_NAME""#));
        assert!(!looks_secret("signingkey = ~/.ssh/id_ed25519.pub"));
        assert!(!looks_secret("export EDITOR=nvim"));
    }
}
