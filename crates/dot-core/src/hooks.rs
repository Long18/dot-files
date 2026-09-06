//! Claude Code hooks. They must never get in the way: no output and no error when unsure.

use crate::{seed, unity};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// One line about the Unity project in `dir`, or nothing.
pub fn unity_note(dir: &Path) -> Option<String> {
    let project = unity::project_in(dir)?;
    let version = unity::version_of(&project)?;
    let packages = fs::read_to_string(project.join("Packages/manifest.json")).unwrap_or_default();
    let pipeline = if packages.contains("com.unity.render-pipelines.universal") {
        "URP"
    } else if packages.contains("com.unity.render-pipelines.high-definition") {
        "HDRP"
    } else {
        "Built-in"
    };
    Some(format!(
        "Unity project: {version}, {pipeline} render pipeline. Check APIs against this version."
    ))
}

/// Seeds the worktree named in a PostToolUse payload from `EnterWorktree`.
pub fn seed_from_payload(payload: &str) -> Option<Vec<PathBuf>> {
    let json: Value = serde_json::from_str(payload).ok()?;
    let path = ["/tool_response/worktreePath", "/tool_response/path", "/cwd"]
        .iter()
        .find_map(|p| json.pointer(p)?.as_str())?;
    let worktree = Path::new(path);
    let main = unity::main_checkout(worktree).ok()?;
    if fs::canonicalize(&main).ok()? == fs::canonicalize(worktree).ok()? {
        return None;
    }
    seed::seed(&main, worktree).ok()
}
