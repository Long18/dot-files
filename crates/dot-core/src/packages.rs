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
                prefix.join("opt").join(short).exists()
                    || prefix.join("Caskroom").join(short).exists()
            }),
        Manager::Scoop => machine.expand("~/scoop/apps").join(short).exists(),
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

/// Apps opened from the Dock or Start menu get a short PATH, so the usual folders are added.
pub(crate) fn find_program(machine: &Machine, name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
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
        .find(|p| p.is_file())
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
}
