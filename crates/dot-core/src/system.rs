//! What kind of computer this is, and what it still needs before the configs can be applied.

use crate::{Machine, Os, packages};
use serde::Serialize;
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct System {
    pub os: Os,
    /// `macOS 26.1`, `Windows 11` or the distribution's own name.
    pub name: String,
    /// The `ID` from `/etc/os-release`, such as `ubuntu`. Linux only.
    pub distro: Option<String>,
    /// Linux inside Windows.
    pub wsl: bool,
    pub arch: &'static str,
    pub shell: Option<String>,
    pub needs: Vec<Need>,
}

/// Something to do by hand once, before the rest works.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Need {
    /// No package manager yet. `command` is the installer from its own website.
    Manager {
        name: &'static str,
        command: &'static str,
    },
    /// Windows refuses to create links without it.
    DeveloperMode,
}

const HOMEBREW: Need = Need::Manager {
    name: "Homebrew",
    command: r#"/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)""#,
};
const SCOOP: Need = Need::Manager {
    name: "Scoop",
    command: "Set-ExecutionPolicy -ExecutionPolicy RemoteSigned -Scope CurrentUser; Invoke-RestMethod -Uri https://get.scoop.sh | Invoke-Expression",
};

pub fn detect(machine: &Machine) -> System {
    let mut distro = None;
    let mut wsl = false;
    let name = match machine.os {
        Os::Macos => match output("sw_vers", &["-productVersion"]) {
            Some(version) => format!("macOS {version}"),
            None => "macOS".into(),
        },
        Os::Windows => windows_name(&output("cmd", &["/c", "ver"]).unwrap_or_default()),
        Os::Linux => {
            let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
            distro = field(&release, "ID");
            wsl = std::fs::read_to_string("/proc/version")
                .is_ok_and(|v| v.to_lowercase().contains("microsoft"));
            linux_name(&release)
        }
    };
    let mut needs = Vec::new();
    if machine.os == Os::Windows && !developer_mode() {
        needs.push(Need::DeveloperMode);
    }
    if packages::detect(machine).is_none() {
        needs.push(if machine.os == Os::Windows {
            SCOOP
        } else {
            HOMEBREW
        });
    }
    System {
        os: machine.os,
        name,
        distro,
        wsl,
        arch: std::env::consts::ARCH,
        shell: shell(machine.os),
        needs,
    }
}

/// Keeps a console window from flashing up when a windowed app runs a command on Windows.
pub fn hidden(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

pub(crate) fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = hidden(Command::new(program).args(args)).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The shell these configs are for on Windows; elsewhere the one you log in with.
fn shell(os: Os) -> Option<String> {
    if os == Os::Windows {
        return Some("PowerShell".into());
    }
    let path = std::env::var("SHELL").ok()?;
    path.rsplit('/').next().map(str::to_string)
}

fn developer_mode() -> bool {
    output(
        "reg",
        &[
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock",
            "/v",
            "AllowDevelopmentWithoutDevLicense",
        ],
    )
    .is_some_and(|text| text.contains("0x1"))
}

/// `Microsoft Windows [Version 10.0.26100.1]`. Windows 11 still calls itself 10 and starts at build 22000.
fn windows_name(ver: &str) -> String {
    let build = ver
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .find_map(|v| v.split('.').nth(2)?.parse::<u32>().ok());
    match build {
        Some(b) if b >= 22000 => "Windows 11".into(),
        Some(_) => "Windows 10".into(),
        None => "Windows".into(),
    }
}

fn linux_name(release: &str) -> String {
    let Some(name) = field(release, "NAME") else {
        return "Linux".into();
    };
    match field(release, "VERSION_ID") {
        Some(version) => format!("{name} {version}"),
        None => name,
    }
}

fn field(release: &str, key: &str) -> Option<String> {
    release.lines().find_map(|line| {
        let value = line.strip_prefix(key)?.strip_prefix('=')?;
        Some(value.trim_matches(['"', '\'']).to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_each_system() {
        assert_eq!(
            windows_name("Microsoft Windows [Version 10.0.26100.1]"),
            "Windows 11"
        );
        assert_eq!(
            windows_name("Microsoft Windows [Version 10.0.19045.5247]"),
            "Windows 10"
        );
        assert_eq!(windows_name(""), "Windows");
        let ubuntu = "PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nID=ubuntu\nID_LIKE=debian\n";
        assert_eq!(linux_name(ubuntu), "Ubuntu 24.04");
        assert_eq!(field(ubuntu, "ID").as_deref(), Some("ubuntu"));
        assert_eq!(linux_name("NAME=\"Arch Linux\"\nID=arch\n"), "Arch Linux");
        assert_eq!(linux_name(""), "Linux");
    }

    #[test]
    fn reads_the_computer_running_the_tests() {
        let system = detect(&Machine::current().unwrap());
        let expected = match system.os {
            Os::Macos => "macOS ",
            Os::Windows => "Windows 1",
            Os::Linux => "",
        };
        assert!(system.name.starts_with(expected), "{}", system.name);
        assert_eq!(system.distro.is_some(), system.os == Os::Linux);
    }
}
