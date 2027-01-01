use dot_core::repo::{pull, state};
use std::fs;
use std::path::Path;
use std::process::Command;

fn git(at: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(at)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "{args:?}: {done:?}");
}

fn commit(at: &Path, file: &str) {
    fs::write(at.join(file), file).unwrap();
    git(at, &["add", "."]);
    git(at, &["commit", "-qm", file]);
}

#[test]
fn gets_new_commits_but_never_merges() {
    let dir = tempfile::tempdir().unwrap();
    let at = |p: &str| dir.path().join(p);
    fs::create_dir(at("one")).unwrap();
    git(&at("one"), &["init", "-q", "-b", "main"]);
    commit(&at("one"), "a");
    git(dir.path(), &["clone", "-q", "one", "two"]);

    commit(&at("one"), "b");
    pull(&at("two")).unwrap();
    assert!(at("two/b").exists());

    // Both sides moved. Nothing here may change, and the reason is shown.
    commit(&at("one"), "c");
    commit(&at("two"), "d");
    assert!(pull(&at("two")).is_err());
    assert!(!at("two/c").exists() && at("two/d").exists());
    let now = state(&at("two")).unwrap();
    assert_eq!((now.ahead, now.behind, now.changed), (1, 1, 0));

    fs::create_dir(at("plain")).unwrap();
    assert!(state(&at("plain")).is_none());
}
