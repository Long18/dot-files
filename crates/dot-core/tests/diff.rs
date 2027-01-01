use dot_core::diff::{Block, Keep, apply_keeping, diff, since};
use dot_core::links::{Status, apply, status};
use dot_core::manifest::{Item, Kind};
use std::fs;
use tempfile::TempDir;

fn item(kind: Kind, mine: Option<&str>, repo: &str) -> (TempDir, Item) {
    let dir = tempfile::tempdir().unwrap();
    let item = Item {
        name: "Zsh".into(),
        kind,
        source: dir.path().join("repo-file"),
        target: dir.path().join("my-file"),
    };
    fs::write(&item.source, repo).unwrap();
    if let Some(mine) = mine {
        fs::write(&item.target, mine).unwrap();
    }
    (dir, item)
}

#[test]
fn shows_changes_with_the_lines_around_them() {
    let (_dir, item) = item(
        Kind::Link,
        Some("top\nexport EDITOR=vim\nexport A_TOKEN=abcd1234efgh\nend\n"),
        "top\nexport EDITOR=nvim\nend\nnew\n",
    );
    let files = diff(&item).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!((files[0].added, files[0].removed), (2, 2));
    let kinds: Vec<_> = files[0]
        .blocks
        .iter()
        .map(|b| match b {
            Block::Same { lines } => format!("same {}", lines.len()),
            Block::Change {
                old, new, secret, ..
            } => format!("-{} +{} {secret}", old.len(), new.len()),
        })
        .collect();
    assert_eq!(kinds, ["same 1", "-2 +1 true", "same 1", "-0 +1 false"]);
}

#[test]
fn keeps_chosen_lines_in_the_repo_and_backs_up_the_file() {
    let (_dir, item) = item(Kind::Link, Some("mine\nsame\nmy end\n"), "repo\nsame\n");
    let seen = diff(&item).unwrap().remove(0);
    let keep = Keep {
        path: seen.path,
        print: seen.print,
        mine: vec![1],
        ..Keep::default()
    };
    apply_keeping(&item, std::slice::from_ref(&keep)).unwrap();
    assert_eq!(status(&item).unwrap(), Status::Ok);
    assert_eq!(
        fs::read_to_string(&item.source).unwrap(),
        "repo\nsame\nmy end\n"
    );
    let earlier = since(&item).unwrap();
    assert_eq!((earlier[0].removed, earlier[0].added), (1, 1));
}

#[test]
fn refuses_a_choice_made_on_an_older_file() {
    let (_dir, item) = item(Kind::Link, Some("mine\n"), "repo\n");
    let seen = diff(&item).unwrap().remove(0);
    fs::write(&item.target, "mine, edited\n").unwrap();
    let keep = |path: &str| Keep {
        path: path.into(),
        print: seen.print.clone(),
        mine: vec![0],
        ..Keep::default()
    };
    assert!(apply_keeping(&item, &[keep("")]).is_err());
    assert!(apply_keeping(&item, &[keep("../outside")]).is_err());
    // Nothing moved on either side.
    assert_eq!(fs::read_to_string(&item.source).unwrap(), "repo\n");
    assert_eq!(status(&item).unwrap(), Status::Conflict);
}

#[test]
fn compares_folders_file_by_file() {
    let dir = tempfile::tempdir().unwrap();
    let at = |p: &str| dir.path().join(p);
    for (path, text) in [
        ("mine/a.vim", "a\n"),
        ("mine/only/mine.vim", "m\n"),
        ("repo/a.vim", "a\n"),
        ("repo/new.vim", "n\n"),
    ] {
        fs::create_dir_all(at(path).parent().unwrap()).unwrap();
        fs::write(at(path), text).unwrap();
    }
    fs::write(at("repo/image.bin"), [0, 1, 2]).unwrap();
    let item = Item {
        name: "Neovim".into(),
        kind: Kind::Link,
        source: at("repo"),
        target: at("mine"),
    };
    let files = diff(&item).unwrap();
    let seen: Vec<_> = files
        .iter()
        .map(|f| (f.path.as_str(), f.added, f.removed, f.keepable))
        .collect();
    assert_eq!(
        seen,
        [
            ("image.bin", 0, 0, false),
            ("new.vim", 1, 0, false),
            ("only/mine.vim", 0, 1, true)
        ]
    );
    // A file only this computer has can move into the repo.
    let keep = Keep {
        path: "only/mine.vim".into(),
        print: files[2].print.clone(),
        mine: vec![0],
        ..Keep::default()
    };
    apply_keeping(&item, &[keep]).unwrap();
    assert_eq!(fs::read_to_string(at("repo/only/mine.vim")).unwrap(), "m\n");
}

#[test]
fn merged_settings_show_what_is_added_and_new_files_show_everything() {
    let (_dir, merged) = item(
        Kind::Merge,
        Some("{\n  \"model\": \"opus\"\n}\n"),
        r#"{"theme":"dark"}"#,
    );
    let file = diff(&merged).unwrap().remove(0);
    assert!(!file.keepable);
    assert_eq!((file.added, file.removed), (2, 1));
    apply(&merged, false).unwrap();
    assert!(diff(&merged).unwrap().is_empty());

    let (_dir, new) = item(Kind::Link, None, "a\nb\n");
    let file = diff(&new).unwrap().remove(0);
    assert_eq!((file.added, file.removed, file.keepable), (2, 0, false));
    apply(&new, false).unwrap();
    assert!(diff(&new).unwrap().is_empty());
}
