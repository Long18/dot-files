use dot_core::links::{Status, apply, status};
use dot_core::manifest::Manifest;
use dot_core::scan::{Event, configs, create, new_repo, search};
use dot_core::{Machine, Os};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tempfile::TempDir;

fn home() -> (TempDir, Machine) {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine {
        home: dir.path().to_path_buf(),
        os: Os::Macos,
    };
    (dir, machine)
}

fn find(machine: &Machine, roots: Vec<PathBuf>) -> Vec<PathBuf> {
    search(machine, roots, &AtomicBool::new(false), |_| {})
}

#[test]
fn finds_repos_at_any_depth_and_outside_home() {
    let dir = tempfile::tempdir().unwrap();
    let at = |p: &str| dir.path().join(p);
    for folder in [
        "me/.dotfiles",
        "me/a/b/c/d/e/f/deep",
        "me/game/tools/inside-a-project",
        "me/Library/Mobile Documents/in-icloud",
        "drive/work/dots",
        // Not looked at
        "me/Library/Application Support/app-data",
        "me/web/node_modules/package",
        "me/Photos.photoslibrary/inside",
        "me/unity/Library/cache",
    ] {
        fs::create_dir_all(at(folder)).unwrap();
        fs::write(at(folder).join("dotfiles.toml"), "").unwrap();
    }
    fs::create_dir_all(at("me/game/.git")).unwrap();
    fs::create_dir_all(at("me/unity/ProjectSettings")).unwrap();
    let machine = Machine {
        home: at("me"),
        os: Os::Macos,
    };
    // Home is inside the second root too, and still counts once.
    let found = find(&machine, vec![at("me"), dir.path().to_path_buf()]);
    assert_eq!(
        found,
        [
            "me/.dotfiles",
            "me/Library/Mobile Documents/in-icloud",
            "me/game/tools/inside-a-project",
            "me/a/b/c/d/e/f/deep",
            "drive/work/dots",
        ]
        .map(at)
    );
}

#[test]
fn stops_when_asked() {
    let (_dir, machine) = home();
    for n in 0..50 {
        fs::create_dir_all(machine.home.join(format!("{n}/dots"))).unwrap();
        fs::write(machine.home.join(format!("{n}/dots/dotfiles.toml")), "").unwrap();
    }
    let stop = AtomicBool::new(true);
    assert!(search(&machine, vec![machine.home.clone()], &stop, |_| {}).is_empty());
    stop.store(false, Ordering::Relaxed);
    let mut told = 0;
    let found = search(&machine, vec![machine.home.clone()], &stop, |e| {
        told += usize::from(matches!(e, Event::Found(_)));
    });
    assert_eq!((found.len(), told), (50, 50));
}

#[test]
fn makes_a_repo_from_the_configs_that_are_here() {
    let (_dir, machine) = home();
    let nvim = machine.home.join(".config/nvim");
    fs::create_dir_all(nvim.join("lua")).unwrap();
    fs::create_dir_all(nvim.join("plugged")).unwrap();
    fs::write(nvim.join("init.lua"), "init").unwrap();
    fs::write(nvim.join("lua/keys.lua"), "keys").unwrap();
    fs::write(machine.home.join(".zshrc"), "export EDITOR=nvim").unwrap();
    fs::write(
        machine.home.join(".bashrc"),
        "export API_TOKEN=abcd1234efgh",
    )
    .unwrap();

    let found = configs(&machine);
    let repo = new_repo(&machine);
    let names: Vec<_> = found.iter().map(|c| (c.name, c.secret)).collect();
    assert_eq!(names, [("Zsh", false), ("Bash", true), ("Neovim", false)]);

    let chosen: Vec<String> = found
        .iter()
        .filter(|c| !c.secret)
        .map(|c| c.target.to_string())
        .collect();
    create(&machine, &repo, &chosen).unwrap();

    // Only copies so far, and the file with a key stayed out.
    assert!(!machine.home.join(".zshrc").is_symlink());
    assert!(!repo.join("shell/bashrc").exists());
    assert!(!repo.join("neovim/plugged").exists());

    let items = Manifest::load(&repo)
        .unwrap()
        .items(&repo, &machine)
        .unwrap();
    assert_eq!(items.len(), 3);
    for item in &items {
        apply(item, false).unwrap();
        assert_eq!(status(item).unwrap(), Status::Ok);
    }
    assert_eq!(
        fs::read_to_string(nvim.join("lua/keys.lua")).unwrap(),
        "keys"
    );
    assert!(machine.home.join(".zshrc.old").is_file());

    // The next search finds it, and a second one never lands on top.
    assert_eq!(
        find(&machine, vec![machine.home.clone()]),
        std::slice::from_ref(&repo)
    );
    assert_ne!(new_repo(&machine), repo);
    assert!(create(&machine, &repo, &chosen).is_err());
}
