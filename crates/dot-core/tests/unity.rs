use dot_core::{hooks, unity};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

/// A Unity repo with an imported Library, a remote, and one local-only file.
fn project() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    // Windows: Git prints plain paths, canonicalize adds a \\?\ prefix.
    let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
    let repo = root.join("game");
    let remote = root.join("remote.git");
    for folder in ["ProjectSettings", "Packages", "Library"] {
        fs::create_dir_all(repo.join(folder)).unwrap();
    }
    fs::create_dir_all(&remote).unwrap();
    let write = |path: &str, text: &str| fs::write(repo.join(path), text).unwrap();
    write(
        "ProjectSettings/ProjectVersion.txt",
        "m_EditorVersion: 6000.3.1f1\n",
    );
    write(
        "Packages/manifest.json",
        r#"{"com.unity.render-pipelines.universal":"1"}"#,
    );
    write("Library/ArtifactDB", "imported");
    write(".gitignore", "Library*/\nTemp/\n");
    write(
        ".worktreeinclude",
        "# local\nlocal.json\n../escape\n/etc/hosts\n",
    );
    git(&remote, &["init", "-q", "--bare"]);
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "start"]);
    git(
        &repo,
        &["remote", "add", "origin", &remote.to_string_lossy()],
    );
    git(&repo, &["push", "-q", "origin", "main"]);
    write("local.json", "secret");
    (dir, repo)
}

#[test]
fn new_worktree_gets_a_copied_library_and_local_files() {
    let (_dir, repo) = project();
    let made = unity::create(&repo, "feature/jump", None).unwrap();
    assert!(made.path.ends_with("game-feature-jump"));
    assert!(made.library_from.is_some());
    assert_eq!(made.seeded, [PathBuf::from("local.json")]);
    assert!(
        !fs::symlink_metadata(made.path.join("Library"))
            .unwrap()
            .is_symlink()
    );
    fs::write(made.path.join("Library/ArtifactDB"), "changed").unwrap();
    assert_eq!(
        fs::read_to_string(repo.join("Library/ArtifactDB")).unwrap(),
        "imported"
    );

    // Works from inside the worktree too, and the seeded file is not "a change".
    let trees = unity::list(&made.path).unwrap();
    assert_eq!(trees.len(), 2);
    assert!(!trees[1].dirty && trees[1].has_library);

    unity::recycle(&repo, &made.path, "feature/run", None).unwrap();
    assert_eq!(
        unity::list(&repo).unwrap()[1].branch.as_deref(),
        Some("feature/run")
    );
    unity::remove(&repo, &made.path).unwrap();
    assert!(!made.path.exists());
}

#[test]
fn never_copies_from_an_open_editor() {
    let (_dir, repo) = project();
    fs::create_dir_all(repo.join("Temp")).unwrap();
    fs::write(repo.join("Temp/UnityLockfile"), "").unwrap();
    let made = unity::create(&repo, "cold", None).unwrap();
    assert!(made.library_from.is_none());
    assert!(!made.path.join("Library").exists());
}

#[test]
fn refuses_to_lose_work() {
    let (_dir, repo) = project();
    assert!(unity::remove(&repo, &repo).is_err(), "main checkout");
    let path = unity::create(&repo, "work", None).unwrap().path;
    let refused = |why: &str| {
        let error = unity::remove(&repo, &path).unwrap_err().to_string();
        assert!(error.contains(why), "{error}");
    };

    fs::write(path.join("local.json"), "edited here").unwrap();
    refused("uncommitted");
    fs::write(path.join("local.json"), "secret").unwrap();

    fs::write(path.join("code.cs"), "x").unwrap();
    refused("uncommitted");
    git(&path, &["add", "code.cs"]);
    git(&path, &["commit", "-qm", "work"]);
    refused("not pushed");

    fs::create_dir_all(path.join("Temp")).unwrap();
    fs::write(path.join("Temp/UnityLockfile"), "").unwrap();
    refused("Unity is open");
}

#[test]
fn hooks_speak_only_when_they_have_something_to_say() {
    let (dir, repo) = project();
    let note = hooks::unity_note(&repo).unwrap();
    assert!(note.contains("6000.3.1f1") && note.contains("URP"));
    let empty = dir.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    assert_eq!(hooks::unity_note(&empty), None);

    assert_eq!(hooks::seed_from_payload("not json"), None);
    let path = repo.with_file_name("by-claude");
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "c", &path.to_string_lossy()],
    );
    let payload = serde_json::json!({ "tool_response": { "worktreePath": path } }).to_string();
    assert_eq!(hooks::seed_from_payload(&payload).unwrap().len(), 1);
    assert!(path.join("local.json").exists());
}
