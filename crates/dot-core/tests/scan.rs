use dot_core::links::{Status, apply, status};
use dot_core::manifest::Manifest;
use dot_core::scan::{create, scan};
use dot_core::{Machine, Os};
use std::fs;
use tempfile::TempDir;

fn home() -> (TempDir, Machine) {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine {
        home: dir.path().to_path_buf(),
        os: Os::Macos,
    };
    (dir, machine)
}

#[test]
fn finds_repos_but_does_not_look_inside_other_projects() {
    let (_dir, machine) = home();
    for folder in [
        "Desktop/Projects/dots",
        "game/.git",
        "game/tools/dots",
        "Library/dots",
        ".dotfiles",
        "a/b/c/d/too-deep",
    ] {
        fs::create_dir_all(machine.home.join(folder)).unwrap();
        fs::write(machine.home.join(folder).join("dotfiles.toml"), "").unwrap();
    }
    let found = scan(&machine).repos;
    assert_eq!(
        found,
        [".dotfiles", "Desktop/Projects/dots"].map(|p| machine.expand(&format!("~/{p}")))
    );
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

    let found = scan(&machine);
    assert!(found.repos.is_empty());
    let names: Vec<_> = found.configs.iter().map(|c| (c.name, c.secret)).collect();
    assert_eq!(names, [("Zsh", false), ("Bash", true), ("Neovim", false)]);

    let chosen: Vec<String> = found
        .configs
        .iter()
        .filter(|c| !c.secret)
        .map(|c| c.target.to_string())
        .collect();
    create(&machine, &found.new_repo, &chosen).unwrap();

    // Only copies so far, and the file with a key stayed out.
    assert!(!machine.home.join(".zshrc").is_symlink());
    assert!(!found.new_repo.join("shell/bashrc").exists());
    assert!(!found.new_repo.join("neovim/plugged").exists());

    let items = Manifest::load(&found.new_repo)
        .unwrap()
        .items(&found.new_repo, &machine)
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

    // The next scan finds it, and a second one never lands on top.
    let again = scan(&machine);
    assert_eq!(again.repos, std::slice::from_ref(&found.new_repo));
    assert_ne!(again.new_repo, found.new_repo);
    assert!(create(&machine, &found.new_repo, &chosen).is_err());
}
