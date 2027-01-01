//! What `apply` would change inside the files, and keeping some of it the way it is.

use crate::links;
use crate::manifest::{Item, Kind};
use crate::scan::looks_secret;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use similar::{Algorithm, DiffOp, capture_diff_slices};
use std::collections::BTreeSet;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::ops::Range;
use std::path::Path;

/// Bigger files are named but not compared line by line.
const MAX_BYTES: usize = 1_000_000;
/// A folder with more files than this is not a config.
const MAX_FILES: usize = 300;
/// Past this many lines, marking single words helps nobody.
const MAX_WORD_LINES: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileDiff {
    /// Inside the linked folder. Empty when the item is one file.
    pub path: String,
    pub added: usize,
    pub removed: usize,
    pub blocks: Vec<Block>,
    /// Why there is no line by line view.
    pub note: Option<&'static str>,
    /// There is a file here now, so its lines can be kept.
    pub keepable: bool,
    /// Names exactly these two texts. `apply_keeping` refuses when they changed since.
    pub print: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Block {
    Same {
        lines: Vec<Line>,
    },
    Change {
        /// Its place among the changes of this file.
        index: usize,
        old: Vec<Line>,
        new: Vec<Line>,
        /// A line of yours looks like a password or key. Keeping it puts it in the repo.
        secret: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    /// Line number in the file as it is now, or after apply for new lines.
    pub number: usize,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub text: String,
    /// The words that differ inside a line that is mostly the same.
    pub strong: bool,
}

/// What should stay of one file on this computer. The numbers are `Block::Change::index`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Keep {
    pub path: String,
    pub print: String,
    /// Your lines instead of the repo's.
    #[serde(default)]
    pub mine: Vec<usize>,
    /// The repo's lines and then yours, so yours win where the last one counts.
    #[serde(default)]
    pub both: Vec<usize>,
}

/// Every file that would read differently after `apply`.
pub fn diff(item: &Item) -> Result<Vec<FileDiff>> {
    match item.kind {
        Kind::Link => compare(&item.target, &item.source, true),
        Kind::Merge => {
            let (now, next) = links::merged_text(item)?;
            Ok(file(
                String::new(),
                now.map(String::into_bytes),
                Some(next.into_bytes()),
                false,
            )
            .into_iter()
            .collect())
        }
    }
}

/// How the file put aside by the newest `apply` differs from the one in use.
pub fn since(item: &Item) -> Result<Vec<FileDiff>> {
    match links::previous(item) {
        Some(before) => compare(&before, &item.source, false),
        None => Ok(Vec::new()),
    }
}

fn compare(now: &Path, next: &Path, keepable: bool) -> Result<Vec<FileDiff>> {
    let mut paths = BTreeSet::new();
    for root in [now, next] {
        files(root, root, &mut paths)?;
    }
    let mut found = Vec::new();
    for path in paths {
        let (old, new) = (read(now, &path)?, read(next, &path)?);
        let keepable = keepable && old.is_some();
        found.extend(file(path, old, new, keepable));
    }
    Ok(found)
}

/// Paths below `root` with `/` between the parts. One empty path when `root` is a file.
fn files(root: &Path, at: &Path, found: &mut BTreeSet<String>) -> Result<()> {
    if at.is_dir() {
        let entries =
            fs::read_dir(at).with_context(|| format!("could not read {}", at.display()))?;
        for entry in entries {
            let entry = entry?;
            if entry.file_name() != ".git" {
                files(root, &entry.path(), found)?;
            }
        }
    } else if at.exists() {
        if found.len() == MAX_FILES {
            bail!("{} has too many files to compare", root.display());
        }
        let inside = at.strip_prefix(root).unwrap_or(at);
        found.insert(inside.to_string_lossy().replace('\\', "/"));
    }
    Ok(())
}

fn read(root: &Path, path: &str) -> Result<Option<Vec<u8>>> {
    let at = join(root, path);
    match fs::read(&at) {
        Ok(bytes) => Ok(Some(bytes)),
        // A folder on one side and a file on the other: that side has no such file.
        Err(_) if at.is_dir() || !at.exists() => Ok(None),
        Err(e) => Err(e).with_context(|| format!("could not read {}", at.display())),
    }
}

/// `join("")` would add a slash, and then a file is not found.
pub fn join(root: &Path, path: &str) -> std::path::PathBuf {
    if path.is_empty() {
        root.to_path_buf()
    } else {
        root.join(path)
    }
}

/// `None` when both sides read the same.
fn file(
    path: String,
    old: Option<Vec<u8>>,
    new: Option<Vec<u8>>,
    keepable: bool,
) -> Option<FileDiff> {
    if old == new {
        return None;
    }
    let print = print(&old, &new);
    let plain = |note| FileDiff {
        path: path.clone(),
        added: 0,
        removed: 0,
        blocks: Vec::new(),
        note: Some(note),
        keepable: false,
        print: print.clone(),
    };
    let size = |bytes: &Option<Vec<u8>>| bytes.as_ref().map_or(0, Vec::len);
    if size(&old).max(size(&new)) > MAX_BYTES {
        return Some(plain("Too big to show"));
    }
    let (Some(old), Some(new)) = (text(old), text(new)) else {
        return Some(plain("Not a text file"));
    };
    let blocks = blocks(&old, &new);
    let count = |pick: fn(&Block) -> usize| blocks.iter().map(pick).sum();
    let added = count(|b| match b {
        Block::Change { new, .. } => new.len(),
        Block::Same { .. } => 0,
    });
    let removed = count(|b| match b {
        Block::Change { old, .. } => old.len(),
        Block::Same { .. } => 0,
    });
    if added + removed == 0 {
        return Some(plain("Only line endings or the last empty line differ"));
    }
    Some(FileDiff {
        path,
        added,
        removed,
        blocks,
        note: None,
        keepable,
        print,
    })
}

fn text(bytes: Option<Vec<u8>>) -> Option<String> {
    let text = String::from_utf8(bytes.unwrap_or_default()).ok()?;
    (!text.contains('\0')).then_some(text)
}

fn print(old: &Option<Vec<u8>>, new: &Option<Vec<u8>>) -> String {
    let mut hash = DefaultHasher::new();
    (old, new).hash(&mut hash);
    format!("{:016x}", hash.finish())
}

/// Neighbouring edits as one change: the lines before, and the lines after.
fn changes(old: &[&str], new: &[&str]) -> Vec<(Range<usize>, Range<usize>)> {
    let mut found: Vec<(Range<usize>, Range<usize>)> = Vec::new();
    for op in capture_diff_slices(Algorithm::Patience, old, new) {
        if matches!(op, DiffOp::Equal { .. }) {
            continue;
        }
        let (o, n) = (op.old_range(), op.new_range());
        match found.last_mut() {
            Some((lo, ln)) if lo.end == o.start && ln.end == n.start => {
                lo.end = o.end;
                ln.end = n.end;
            }
            _ => found.push((o, n)),
        }
    }
    found
}

fn blocks(old: &str, new: &str) -> Vec<Block> {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let plain = |lines: &[&str], from: usize| -> Vec<Line> {
        let line = |(i, text): (usize, &&str)| Line {
            number: from + i + 1,
            parts: vec![Part {
                text: text.to_string(),
                strong: false,
            }],
        };
        lines.iter().enumerate().map(line).collect()
    };
    let mut blocks = Vec::new();
    let mut at = 0;
    for (index, (o, n)) in changes(&old, &new).into_iter().enumerate() {
        if at < o.start {
            blocks.push(Block::Same {
                lines: plain(&old[at..o.start], at),
            });
        }
        at = o.end;
        let mut before = plain(&old[o.clone()], o.start);
        let mut after = plain(&new[n.clone()], n.start);
        if before.len() == after.len() && before.len() <= MAX_WORD_LINES {
            for (b, a) in before.iter_mut().zip(&mut after) {
                if let Some((x, y)) = words(&b.parts[0].text, &a.parts[0].text) {
                    (b.parts, a.parts) = (x, y);
                }
            }
        }
        blocks.push(Block::Change {
            index,
            secret: old[o].iter().any(|l| looks_secret(l)),
            old: before,
            new: after,
        });
    }
    if at < old.len() {
        blocks.push(Block::Same {
            lines: plain(&old[at..], at),
        });
    }
    blocks
}

/// Marks the words that differ. `None` when the lines have too little in common to call it an edit.
fn words(old: &str, new: &str) -> Option<(Vec<Part>, Vec<Part>)> {
    let (a, b) = (tokens(old), tokens(new));
    let ops = capture_diff_slices(Algorithm::Myers, &a, &b);
    let same: usize = ops
        .iter()
        .filter(|op| matches!(op, DiffOp::Equal { .. }))
        .flat_map(|op| &a[op.old_range()])
        .map(|t| t.trim().len())
        .sum();
    let longest = old.trim().len().max(new.trim().len());
    if same * 3 < longest {
        return None;
    }
    let mut parts = (Vec::new(), Vec::new());
    for op in &ops {
        let strong = !matches!(op, DiffOp::Equal { .. });
        for (out, text) in [
            (&mut parts.0, a[op.old_range()].concat()),
            (&mut parts.1, b[op.new_range()].concat()),
        ] {
            if !text.is_empty() {
                out.push(Part { text, strong });
            }
        }
    }
    Some(parts)
}

/// Names and numbers stay whole. Everything else is one character at a time.
fn tokens(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut before = None;
    for (i, c) in line.char_indices() {
        if before.is_some_and(|b| !(word(b) && word(c))) {
            found.push(&line[start..i]);
            start = i;
        }
        before = Some(c);
    }
    if start < line.len() {
        found.push(&line[start..]);
    }
    found
}

/// `apply`, and the kept lines go into the repo. The file here becomes a link to it, so that is
/// the only way to still have them.
pub fn apply_keeping(item: &Item, keep: &[Keep]) -> Result<links::Change> {
    let mut writes = Vec::new();
    for keep in keep {
        if keep.mine.is_empty() && keep.both.is_empty() {
            continue;
        }
        if item.kind != Kind::Link {
            bail!("only linked files can keep their own lines");
        }
        // The path comes from the window. It has to be one this item really has.
        let mut known = BTreeSet::new();
        files(&item.target, &item.target, &mut known)?;
        if !known.contains(&keep.path) {
            bail!("{} is not one of the files here", keep.path);
        }
        let (old, new) = (
            read(&item.target, &keep.path)?,
            read(&item.source, &keep.path)?,
        );
        if print(&old, &new) != keep.print {
            bail!("the file changed since you looked at it. Open it again");
        }
        let (Some(old), Some(new)) = (text(old), text(new)) else {
            bail!("only text files can keep their own lines");
        };
        writes.push((join(&item.source, &keep.path), mixed(&old, &new, keep)));
    }
    // The link comes first. If Windows refuses it, the repo has not been touched.
    let change = links::apply(item, false)?;
    for (path, text) in writes {
        let write = || -> io::Result<()> {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            fs::write(&path, text)
        };
        write().with_context(|| format!("could not write {}", path.display()))?;
    }
    Ok(change)
}

/// The new text, with every choice carried out.
fn mixed(old: &str, new: &str, keep: &Keep) -> String {
    let end = if new.contains("\r\n") || (new.is_empty() && old.contains("\r\n")) {
        "\r\n"
    } else {
        "\n"
    };
    let (o, n): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let mut lines: Vec<&str> = Vec::new();
    let mut at = 0;
    for (index, (before, after)) in changes(&o, &n).into_iter().enumerate() {
        lines.extend(&n[at..after.start]);
        at = after.end;
        if !keep.mine.contains(&index) {
            lines.extend(&n[after]);
        }
        if keep.mine.contains(&index) || keep.both.contains(&index) {
            lines.extend(&o[before]);
        }
    }
    lines.extend(&n[at..]);
    if lines.is_empty() {
        return String::new();
    }
    lines.join(end) + end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strong(parts: &[Part]) -> Vec<&str> {
        parts
            .iter()
            .filter(|p| p.strong)
            .map(|p| p.text.as_str())
            .collect()
    }

    #[test]
    fn marks_only_the_words_that_changed() {
        let (old, new) = words("export EDITOR=vim", "export EDITOR=nvim").unwrap();
        assert_eq!((strong(&old), strong(&new)), (vec!["vim"], vec!["nvim"]));
        assert_eq!(
            new.iter().map(|p| p.text.as_str()).collect::<String>(),
            "export EDITOR=nvim"
        );
        assert!(words("alias gs='git status'", "set -o vi").is_none());
        // Vietnamese has letters of more than one byte.
        assert!(words("# mở cửa sổ", "# mở cửa hàng").is_some());
    }

    #[test]
    fn mixing_follows_every_choice() {
        let (old, new) = ("a\nmine\nb\nc\nlast\n", "a\nrepo\nb\nc\nextra\nlast\n");
        let keep = |mine: &[usize], both: &[usize]| Keep {
            mine: mine.to_vec(),
            both: both.to_vec(),
            ..Keep::default()
        };
        assert_eq!(mixed(old, new, &keep(&[], &[])), new);
        assert_eq!(mixed(old, new, &keep(&[0, 1], &[])), old);
        assert_eq!(
            mixed(old, new, &keep(&[0], &[])),
            "a\nmine\nb\nc\nextra\nlast\n"
        );
        assert_eq!(
            mixed(old, new, &keep(&[1], &[0])),
            "a\nrepo\nmine\nb\nc\nlast\n"
        );
        assert_eq!(mixed("x\n", "a\r\nb\r\n", &keep(&[], &[])), "a\r\nb\r\n");
        assert_eq!(mixed("only here\n", "", &keep(&[0], &[])), "only here\n");
    }
}
