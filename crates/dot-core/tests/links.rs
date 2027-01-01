use dot_core::links::{Status, apply, details, previous, status, undo};
use dot_core::manifest::{Item, Manifest};
use dot_core::{Machine, Os};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

struct Setup {
    _dir: TempDir,
    items: Vec<Item>,
    machine: Machine,
}

fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    let home = dir.path().join("home");
    fs::create_dir_all(repo.join("nvim/settings")).unwrap();
    fs::create_dir_all(&home).unwrap();
    fs::write(repo.join("zshrc"), "new").unwrap();
    fs::write(repo.join("nvim/init.vim"), "init").unwrap();
    fs::write(
        repo.join("claude.json"),
        r#"{"permissions":{"deny":["x"]}}"#,
    )
    .unwrap();
    fs::write(
        repo.join("dotfiles.toml"),
        r#"
        [[link]]
        name = "Zsh"
        source = "zshrc"
        target = { all = "~/.zshrc" }

        [[link]]
        name = "Neovim"
        source = "nvim"
        files = ["init.vim", "settings"]
        target = { all = "~/.config/nvim" }

        [[link]]
        name = "Windows only"
        source = "zshrc"
        target = { windows = "~/profile.ps1" }

        [[merge]]
        name = "Claude"
        source = "claude.json"
        target = { all = "~/.claude/settings.json" }
        "#,
    )
    .unwrap();
    let machine = Machine {
        home,
        os: Os::Macos,
    };
    let items = Manifest::load(&repo)
        .unwrap()
        .items(&repo, &machine)
        .unwrap();
    Setup {
        _dir: dir,
        items,
        machine,
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn applies_everything_once_and_then_leaves_it_alone() {
    let s = setup();
    assert_eq!(s.items.len(), 4, "the Windows entry is skipped on macOS");
    for item in &s.items {
        assert_eq!(status(item).unwrap(), Status::Missing);
        apply(item, false).unwrap();
        assert_eq!(status(item).unwrap(), Status::Ok);
        assert_eq!(apply(item, false).unwrap().backup, None);
    }
    assert_eq!(read(&s.machine.expand("~/.config/nvim/init.vim")), "init");
    assert!(s.machine.expand("~/.config/nvim/settings").is_dir());
}

#[test]
fn keeps_real_files_and_older_backups() {
    let s = setup();
    let zshrc = s.machine.expand("~/.zshrc");
    fs::write(&zshrc, "mine").unwrap();
    assert_eq!(details(&s.items[0]), ["mine"]);
    fs::write(s.machine.expand("~/.zshrc.old"), "older").unwrap();
    assert_eq!(status(&s.items[0]).unwrap(), Status::Conflict);
    let change = apply(&s.items[0], false).unwrap();
    assert_eq!(change.backup, Some(s.machine.expand("~/.zshrc.old.1")));
    assert_eq!(read(&zshrc), "new");
    assert_eq!(read(&s.machine.expand("~/.zshrc.old")), "older");
    assert_eq!(read(&s.machine.expand("~/.zshrc.old.1")), "mine");
}

#[test]
fn dry_run_writes_nothing() {
    let s = setup();
    fs::write(s.machine.expand("~/.zshrc"), "mine").unwrap();
    for item in &s.items {
        apply(item, true).unwrap();
    }
    assert_eq!(read(&s.machine.expand("~/.zshrc")), "mine");
    assert_eq!(fs::read_dir(&s.machine.home).unwrap().count(), 1);
}

#[test]
fn repairs_links_that_point_elsewhere_or_nowhere() {
    let s = setup();
    apply(&s.items[0], false).unwrap();
    let zshrc = s.machine.expand("~/.zshrc");
    let elsewhere = s.machine.expand("~/elsewhere");
    fs::write(&elsewhere, "other").unwrap();
    for broken in [false, true] {
        fs::remove_file(&zshrc).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&elsewhere, &zshrc).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&elsewhere, &zshrc).unwrap();
        if broken {
            fs::remove_file(&elsewhere).unwrap();
        }
        assert_eq!(status(&s.items[0]).unwrap(), Status::Drift);
        assert_eq!(apply(&s.items[0], false).unwrap().backup, None);
        assert_eq!(read(&zshrc), "new");
    }
}

#[test]
fn merge_keeps_machine_settings_and_refuses_broken_json() {
    let s = setup();
    let item = &s.items[3];
    let target = s.machine.expand("~/.claude/settings.json");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, r#"{"model":"opus"}"#).unwrap();
    assert_eq!(details(item), ["permissions"]);
    let backup = apply(item, false).unwrap().backup.unwrap();
    assert_eq!(read(&backup), r#"{"model":"opus"}"#);
    let merged = read(&target);
    assert!(merged.contains("opus") && merged.contains("deny"));

    fs::write(&target, "{ not json").unwrap();
    assert!(apply(item, false).is_err());
    assert_eq!(read(&target), "{ not json");
}

#[test]
fn undo_puts_the_newest_file_back() {
    let s = setup();
    let item = &s.items[0];
    assert!(previous(item).is_none());
    fs::write(&item.target, "first").unwrap();
    apply(item, false).unwrap();
    fs::remove_file(&item.target).unwrap();
    fs::write(&item.target, "second").unwrap();
    apply(item, false).unwrap();

    undo(item).unwrap();
    assert_eq!(read(&item.target), "second");
    assert!(!item.target.is_symlink());
    // A real file is there now, so there is nothing to undo until the next apply.
    assert!(undo(item).is_err());
    assert_eq!(read(&item.target), "second");
}
