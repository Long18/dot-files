//! Installing the tools the configs expect, with whatever package manager the system has.

use crate::manifest::Package;
use crate::{Machine, Os};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Manager {
    Brew,
    Scoop,
    Apt,
    Pacman,
}

/// How to ask for the administrator password on Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevate {
    /// In a terminal.
    Sudo,
    /// From a window.
    Pkexec,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackageState {
    pub name: String,
    pub about: String,
    pub installed: bool,
    /// What to type to install it by hand.
    pub command: String,
}

/// The first manager found on this machine, with the path to run it.
pub fn detect(machine: &Machine) -> Option<(Manager, PathBuf)> {
    let candidates: &[(Manager, &str)] = match machine.os {
        Os::Macos => &[(Manager::Brew, "brew")],
        Os::Windows => &[(Manager::Scoop, "scoop.cmd")],
        Os::Linux => &[
            (Manager::Apt, "apt-get"),
            (Manager::Pacman, "pacman"),
            (Manager::Brew, "brew"),
        ],
    };
    candidates
        .iter()
        .find_map(|(m, program)| Some((*m, find_program(machine, program)?)))
}

/// Packages this manager can install, in manifest order.
pub fn states(
    packages: &[Package],
    manager: Manager,
    program: &Path,
    machine: &Machine,
) -> Vec<PackageState> {
    packages
        .iter()
        .filter_map(|p| {
            let id = id(p, manager)?;
            Some(PackageState {
                name: p.name.clone(),
                about: p.about.clone(),
                command: typed(manager, id),
                installed: known(manager, program, id, machine)
                    || find_program(machine, p.bin.as_deref().unwrap_or(&p.name)).is_some(),
            })
        })
        .collect()
}

/// The command that installs the named packages. `None` when this manager has none of them.
/// The caller runs it, because a terminal shows progress and a window collects the output.
pub fn install(
    packages: &[Package],
    names: &[String],
    manager: Manager,
    program: &Path,
    elevate: Elevate,
) -> Option<Command> {
    let ids: Vec<&str> = packages
        .iter()
        .filter(|p| names.contains(&p.name))
        .filter_map(|p| id(p, manager))
        .collect();
    (!ids.is_empty()).then(|| install_command(manager, program, &ids, elevate))
}

fn install_command(manager: Manager, program: &Path, ids: &[&str], elevate: Elevate) -> Command {
    let mut command = match manager {
        Manager::Brew | Manager::Scoop => Command::new(program),
        Manager::Apt | Manager::Pacman => {
            let mut c = Command::new(match elevate {
                Elevate::Sudo => "sudo",
                Elevate::Pkexec => "pkexec",
            });
            c.arg(program);
            c
        }
    };
    match manager {
        Manager::Brew | Manager::Scoop => command.arg("install"),
        Manager::Apt => command.args(["install", "-y"]),
        Manager::Pacman => command.args(["-S", "--needed", "--noconfirm"]),
    };
    command.args(ids);
    command
}

fn typed(manager: Manager, id: &str) -> String {
    match manager {
        Manager::Brew => format!("brew install {id}"),
        Manager::Scoop => format!("scoop install {id}"),
        Manager::Apt => format!("sudo apt-get install {id}"),
        Manager::Pacman => format!("sudo pacman -S {id}"),
    }
}

fn id(package: &Package, manager: Manager) -> Option<&str> {
    match manager {
        Manager::Brew => package.brew.as_deref(),
        Manager::Scoop => package.scoop.as_deref(),
        Manager::Apt => package.apt.as_deref(),
        Manager::Pacman => package.pacman.as_deref(),
    }
}

/// Asks the manager. Brew and Scoop keep one folder per package, which is faster than running them.
fn known(manager: Manager, program: &Path, id: &str, machine: &Machine) -> bool {
    let short = id.rsplit('/').next().unwrap_or(id);
    match manager {
        Manager::Brew => program
            .parent()
            .and_then(Path::parent)
            .is_some_and(|prefix| {
                present(&prefix.join("opt").join(short))
                    || present(&prefix.join("Caskroom").join(short))
            }),
        Manager::Scoop => scoop_roots(machine)
            .iter()
            .any(|root| present(&root.join("apps").join(short))),
        Manager::Apt => Command::new("dpkg-query")
            .args(["-W", "-f=${db:Status-Abbrev}", id])
            .output()
            .is_ok_and(|o| o.stdout.starts_with(b"ii")),
        Manager::Pacman => Command::new(program)
            .args(["-Qq", id])
            .output()
            .is_ok_and(|o| o.status.success()),
    }
}

/// Folders Scoop uses. A custom install sets `SCOOP`; a global one lives under ProgramData.
fn scoop_roots(machine: &Machine) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut push = |path: PathBuf| {
        if !roots.contains(&path) {
            roots.push(path);
        }
    };
    if machine.os == Os::Windows
        && let Some(path) = std::env::var_os("SCOOP")
    {
        push(path.into());
    }
    push(machine.expand("~/scoop"));
    if machine.os == Os::Windows {
        if let Some(path) = std::env::var_os("SCOOP_GLOBAL") {
            push(path.into());
        } else if let Some(path) = std::env::var_os("ProgramData") {
            push(PathBuf::from(path).join("scoop"));
        }
    }
    roots
}

/// Apps opened from the Dock or Start menu get a short PATH, so the usual folders are added.
pub(crate) fn find_program(machine: &Machine, name: &str) -> Option<PathBuf> {
    let mut folders = Vec::new();
    // Local Scoop folders first. A Start menu app often misses them on PATH, and a dead
    // network entry later on PATH must not hide them.
    if machine.os == Os::Windows {
        folders.extend(
            scoop_roots(machine)
                .into_iter()
                .map(|root| root.join("shims")),
        );
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    folders.extend(std::env::split_paths(&path));
    folders.extend(
        [
            "~/.local/bin",
            "~/scoop/shims",
            "/opt/homebrew/bin",
            "/usr/local/bin",
            "/home/linuxbrew/.linuxbrew/bin",
        ]
        .map(|p| machine.expand(p)),
    );
    let names = if machine.os == Os::Windows && !name.contains('.') {
        vec![format!("{name}.exe"), format!("{name}.cmd")]
    } else {
        vec![name.to_string()]
    };
    folders
        .iter()
        .flat_map(|f| names.iter().map(move |n| f.join(n)))
        .find(|p| program_file(p))
}

/// A folder Scoop created, or a Homebrew prefix entry.
fn present(path: &Path) -> bool {
    reachable(path)
        && on_disk(path, |p| {
            #[cfg(windows)]
            {
                p.symlink_metadata().is_ok()
            }
            #[cfg(not(windows))]
            {
                p.exists()
            }
        })
}

/// Something that can be run. Windows looks at the file itself: `is_file` opens it, and
/// that open never returns for a disconnected network path or some Store aliases.
fn program_file(path: &Path) -> bool {
    reachable(path)
        && on_disk(path, |p| {
            #[cfg(windows)]
            {
                std::fs::symlink_metadata(p).is_ok_and(|m| !m.is_dir())
            }
            #[cfg(not(windows))]
            {
                p.is_file()
            }
        })
}

/// Windows can block for a long time on a path that is not a ready local disk.
fn reachable(path: &Path) -> bool {
    #[cfg(windows)]
    {
        windows_ready(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        true
    }
}

fn on_disk(path: &Path, check: fn(&Path) -> bool) -> bool {
    #[cfg(windows)]
    {
        let path = path.to_path_buf();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(check(&path));
        });
        // A probe that does not answer is treated as missing, so the list still appears.
        rx.recv_timeout(std::time::Duration::from_millis(400))
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        check(path)
    }
}

/// Skip paths that make `CreateFile` wait on the network. `GetDriveType` answers without that.
#[cfg(windows)]
fn windows_ready(path: &Path) -> bool {
    let text = path.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(text.as_ref());
    if text.starts_with(r"\\") || text.starts_with("//") {
        return false;
    }
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return local_disk(bytes[0].to_ascii_uppercase());
    }
    true
}

#[cfg(windows)]
fn local_disk(letter: u8) -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        safe fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_RAMDISK: u32 = 6;
    let bit = 1 << (letter - b'A');
    if GetLogicalDrives() & bit == 0 {
        return false;
    }
    let root: Vec<u16> = [letter as u16, b':' as u16, b'\\' as u16, 0].into();
    let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
    kind == DRIVE_FIXED || kind == DRIVE_RAMDISK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(c: &Command) -> Vec<String> {
        std::iter::once(c.get_program())
            .chain(c.get_args())
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn asks_for_rights_only_where_the_manager_needs_them() {
        let brew = install_command(Manager::Brew, Path::new("brew"), &["fzf"], Elevate::Sudo);
        assert_eq!(args(&brew), ["brew", "install", "fzf"]);
        let apt = install_command(
            Manager::Apt,
            Path::new("apt-get"),
            &["fzf"],
            Elevate::Pkexec,
        );
        assert_eq!(args(&apt), ["pkexec", "apt-get", "install", "-y", "fzf"]);
    }

    #[cfg(windows)]
    #[test]
    fn reads_scoop_from_the_home_folder_without_stalling() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        std::fs::create_dir_all(home.join("scoop/shims")).unwrap();
        std::fs::write(home.join("scoop/shims/scoop.cmd"), "").unwrap();
        std::fs::create_dir_all(home.join("scoop/apps/git")).unwrap();
        let machine = Machine {
            home: home.to_path_buf(),
            os: Os::Windows,
        };
        let started = std::time::Instant::now();
        let (manager, program) = detect(&machine).expect("scoop.cmd in the home folder");
        assert_eq!(manager, Manager::Scoop);
        let packages = [Package {
            name: "git".into(),
            about: "Version control".into(),
            bin: None,
            brew: None,
            scoop: Some("main/git".into()),
            apt: None,
            pacman: None,
        }];
        let found = states(&packages, manager, &program, &machine);
        assert!(started.elapsed() < std::time::Duration::from_secs(3));
        assert_eq!(found.len(), 1);
        assert!(found[0].installed);
        assert!(!program_file(Path::new(r"\\server\share\git.exe")));
    }
}
