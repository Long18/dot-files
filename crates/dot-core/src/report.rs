//! Problems go into a log file here, and from there into a GitHub issue when someone wants that.
//! Everything is cleaned before it is written, so the log is safe to send as it is.

use crate::packages::find_program;
use crate::scan::looks_secret;
use crate::system::{self, hidden};
use crate::{Machine, Os};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// Then it starts over, and the one before is kept.
const MAX_LOG: u64 = 512 * 1024;
/// Enough to see what led up to a problem.
const TAIL: usize = 40;

pub fn log_file(machine: &Machine) -> PathBuf {
    machine.expand("~/.config/dotfiles/logs/dotfiles.log")
}

fn crash_file(machine: &Machine) -> PathBuf {
    machine.expand("~/.config/dotfiles/logs/crash.txt")
}

/// Adds to the log. `kind` is a word such as `error` or `step`. A log that can't be written must
/// never be the reason something else fails, so nothing is returned.
pub fn log(machine: &Machine, kind: &str, text: &str) {
    let file = log_file(machine);
    let write = || -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        if fs::metadata(&file).is_ok_and(|m| m.len() > MAX_LOG) {
            fs::rename(&file, file.with_extension("old.log"))?;
        }
        let text = clean(machine, text).replace('\n', "\n    ");
        let line = format!("{} {kind:<6} {text}\n", stamp(now()));
        let mut out = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file)?;
        // One write, so lines from two threads never mix.
        out.write_all(line.as_bytes())
    };
    let _ = write();
}

/// Remembers that the app went down, for the next start.
pub fn crashed(machine: &Machine, text: &str) {
    log(machine, "crash", text);
    let _ = fs::write(crash_file(machine), clean(machine, text));
}

/// What took the app down last time. Tells it once.
pub fn last_crash(machine: &Machine) -> Option<String> {
    let file = crash_file(machine);
    let text = fs::read_to_string(&file).ok()?;
    let _ = fs::remove_file(&file);
    Some(text)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `2027-01-01 06:29:26Z`. Howard Hinnant's `civil_from_days`, which saves a date library.
fn stamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400 + 719_468, seconds % 86_400);
    let era = days / 146_097;
    let day = days % 146_097;
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let m = (5 * day + 2) / 153;
    let date = day - (153 * m + 2) / 5 + 1;
    let month = if m < 10 { m + 3 } else { m - 9 };
    let year = year + era * 400 + u64::from(month <= 2);
    let (hour, minute) = (rest / 3_600, rest / 60 % 60);
    format!(
        "{year}-{month:02}-{date:02} {hour:02}:{minute:02}:{:02}Z",
        rest % 60
    )
}

/// Takes out what nobody else should read: where home is, who you are, keys and addresses.
pub fn clean(machine: &Machine, text: &str) -> String {
    let home = machine.home.display().to_string();
    let user = machine
        .home
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut text = text.replace(&home, "~");
    if machine.os == Os::Windows {
        // JSON and debug text write `C:\\Users\\me`, and Git writes `C:/Users/me`.
        text = text
            .replace(&home.replace('\\', "\\\\"), "~")
            .replace(&home.replace('\\', "/"), "~");
    }
    text.split_inclusive('\n')
        .map(|line| {
            if looks_secret(line) || looks_secret(line.trim_start_matches(|c| c != ' ').trim()) {
                let end = line.find(['=', ':']).map_or(0, |i| i + 1);
                let new_line = if line.ends_with('\n') { "\n" } else { "" };
                return format!("{}<hidden>{new_line}", &line[..end]);
            }
            line.split_inclusive(|c: char| c.is_whitespace() || "\"'`,;()<>".contains(c))
                .map(|word| clean_word(word, &user))
                .collect()
        })
        .collect()
}

fn clean_word(word: &str, user: &str) -> String {
    const TOKENS: &[&str] = &[
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "glpat-",
        "sk-",
        "xox",
        "AKIA",
        "AIza",
        "eyJ",
    ];
    let bare = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    let tail = &word[bare.len()..];
    let token = bare.len() >= 16 && TOKENS.iter().any(|t| bare.contains(t));
    let address = bare
        .split_once('@')
        .is_some_and(|(name, host)| !name.is_empty() && host.contains('.') && !host.contains('/'));
    if token || address {
        return format!("<hidden>{tail}");
    }
    // A short name such as `me` would eat parts of other words.
    if user.len() > 2 && bare.split(['/', '\\']).any(|part| part == user) {
        let parts: Vec<&str> = bare
            .split_inclusive(['/', '\\'])
            .map(|p| {
                if p.trim_end_matches(['/', '\\']) == user {
                    if p.ends_with('\\') {
                        "<user>\\"
                    } else if p.ends_with('/') {
                        "<user>/"
                    } else {
                        "<user>"
                    }
                } else {
                    p
                }
            })
            .collect();
        return parts.concat() + tail;
    }
    word.to_string()
}

/// The pieces of an issue. The window puts them together, so a person can read and change them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Draft {
    pub title: String,
    pub problem: Option<String>,
    /// What kind of computer and version this is.
    pub facts: Vec<String>,
    pub log: String,
    /// The same problem has the same one on every computer.
    pub print: String,
}

pub fn draft(machine: &Machine, version: &str, problem: Option<&str>) -> Draft {
    let problem = problem.map(|p| clean(machine, p.trim()));
    let found = system::detect(machine);
    let wsl = if found.wsl { " on WSL" } else { "" };
    let mut facts = vec![
        format!("Dotfiles {version}"),
        format!("{}{wsl}, {}", found.name, found.arch),
    ];
    facts.extend(found.shell.map(|s| format!("Shell: {s}")));
    facts.extend(found.needs.iter().map(|need| match need {
        system::Need::Manager { name, .. } => format!("Missing: {name}"),
        system::Need::Links => "Missing: permission to make links".into(),
    }));
    let text = fs::read_to_string(log_file(machine)).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    Draft {
        title: problem.as_deref().map(title).unwrap_or_default(),
        print: print(problem.as_deref().unwrap_or_default()),
        problem,
        facts,
        log: lines[lines.len().saturating_sub(TAIL)..].join("\n"),
    }
}

/// The first line, short enough for a list of issues.
fn title(problem: &str) -> String {
    const MAX: usize = 90;
    let line = problem.lines().next().unwrap_or_default().trim();
    if line.chars().count() <= MAX {
        return line.to_string();
    }
    let short: String = line.chars().take(MAX).collect();
    let end = short.rfind(' ').unwrap_or(short.len());
    format!("{}...", &short[..end])
}

/// Paths and numbers differ from computer to computer, so they do not count.
fn print(problem: &str) -> String {
    let same: Vec<String> = problem
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .filter(|w| !w.contains(['/', '\\']))
        .map(|w| w.chars().filter(|c| !c.is_ascii_digit()).collect())
        .collect();
    // FNV-1a. The one in std may change with the compiler.
    let hash = same
        .join(" ")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("dot-{:08x}", hash >> 32)
}

/// `https://github.com/owner/name`, from Cargo.toml. A fork that changes it there gets its own issues.
const REPO: &str = env!("CARGO_PKG_REPOSITORY");

/// A page on GitHub with the issue filled in. `max` is the longest address the system opens.
/// True when the text had to be cut.
pub fn issue_page(title: &str, body: &str, max: usize) -> (String, bool) {
    const CUT: &str = "\n\n(Cut off. The whole report is on your clipboard: paste it here.)";
    let page = |body: &str| {
        format!(
            "{REPO}/issues/new?title={}&body={}",
            encoded(title),
            encoded(body)
        )
    };
    let whole = page(body);
    if whole.len() <= max {
        return (whole, false);
    }
    let mut room = max.saturating_sub(page(CUT).len());
    let mut end = 0;
    for (i, c) in body.char_indices() {
        let size = encoded(c.encode_utf8(&mut [0; 4])).len();
        if size > room {
            break;
        }
        room -= size;
        end = i + c.len_utf8();
    }
    (page(&format!("{}{CUT}", &body[..end])), true)
}

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The GitHub command, when it is here and signed in. It sends without a browser, and the app
/// never sees a password or token.
pub struct GitHub {
    program: PathBuf,
    pub account: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sent {
    pub url: String,
    /// Someone reported it before, so nothing new was sent.
    pub known: bool,
}

impl GitHub {
    pub fn find(machine: &Machine) -> Option<Self> {
        let program = find_program(machine, "gh")?;
        let account = gh(&program, &["api", "user", "--jq", ".login"], None).ok()?;
        (!account.is_empty()).then_some(Self { program, account })
    }

    /// `again` sends it even when the same problem is there already.
    pub fn send(&self, title: &str, body: &str, print: &str, again: bool) -> Result<Sent> {
        if !again {
            let search = format!("{print} in:body");
            let list = [
                "issue", "list", "--repo", REPO, "--state", "all", "--limit", "1", "--search",
                &search, "--json", "url", "--jq", ".[].url",
            ];
            let url = gh(&self.program, &list, None)?;
            if !url.is_empty() {
                return Ok(Sent { url, known: true });
            }
        }
        let create = [
            "issue",
            "create",
            "--repo",
            REPO,
            "--title",
            title,
            "--body-file",
            "-",
        ];
        let text = gh(&self.program, &create, Some(body))?;
        let url = text.lines().last().unwrap_or_default().trim().to_string();
        Ok(Sent { url, known: false })
    }
}

fn gh(program: &PathBuf, args: &[&str], input: Option<&str>) -> Result<String> {
    let mut child = hidden(Command::new(program).args(args))
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("could not start gh")?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(text.as_bytes())?;
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        bail!(
            "GitHub did not take it.\n{}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(home: &str, os: Os) -> Machine {
        Machine {
            home: home.into(),
            os,
        }
    }

    #[test]
    fn hides_who_and_where_you_are() {
        let mac = machine("/Users/minh", Os::Macos);
        for (from, to) in [
            (
                "could not read /Users/minh/.zshrc: denied",
                "could not read ~/.zshrc: denied",
            ),
            ("/Volumes/minh/work", "/Volumes/<user>/work"),
            ("mail minh@example.com now", "mail <hidden> now"),
            (
                "token ghp_abcdefghij0123456789, next",
                "token <hidden>, next",
            ),
            (
                "export NOTES_TOKEN=abcd1234efgh",
                "export NOTES_TOKEN=<hidden>",
            ),
            (
                "12 | password = \"hunter2hunter2\"\nok",
                "12 | password =<hidden>\nok",
            ),
            // Not a secret, not a person
            (
                "git@github.com:Long18/dot-files.git",
                "git@github.com:Long18/dot-files.git",
            ),
            (
                "aluminhum and ~/.config/nvim",
                "aluminhum and ~/.config/nvim",
            ),
        ] {
            assert_eq!(clean(&mac, from), to);
        }
        let windows = machine(r"C:\Users\minh", Os::Windows);
        assert_eq!(
            clean(
                &windows,
                r#"C:\Users\minh\a "C:\\Users\\minh\\b" C:/Users/minh/c"#
            ),
            r#"~\a "~\\b" ~/c"#
        );
    }

    #[test]
    fn writes_dates_without_a_library() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00Z");
        assert_eq!(stamp(951_782_399), "2000-02-28 23:59:59Z");
        assert_eq!(stamp(951_782_400), "2000-02-29 00:00:00Z");
        assert_eq!(stamp(1_798_784_966), "2027-01-01 06:29:26Z");
    }

    #[test]
    fn the_same_problem_has_the_same_print() {
        let a = print(r"could not link ~\.zshrc: denied (os error 5)");
        assert_eq!(a, print("could not link ~/.vimrc: denied (os error 13)"));
        assert_ne!(a, print("could not read ~/.vimrc: denied (os error 13)"));
    }

    #[test]
    fn a_page_address_never_gets_too_long() {
        let (url, cut) = issue_page("Lỗi & bug", "short", 2_000);
        assert!(!cut);
        assert!(url.ends_with("/issues/new?title=L%E1%BB%97i%20%26%20bug&body=short"));
        let (url, cut) = issue_page("t", &"không mở được\n".repeat(500), 2_000);
        assert!(cut && url.len() <= 2_000 && url.len() > 1_900);
        assert!(url.contains("clipboard"));
    }

    #[test]
    fn logs_start_over_and_crashes_are_told_once() {
        let dir = tempfile::tempdir().unwrap();
        let machine = machine(&dir.path().display().to_string(), Os::current());
        log(&machine, "error", "first\nsecond line");
        let text = fs::read_to_string(log_file(&machine)).unwrap();
        assert!(text.contains(" error  first\n    second line\n"), "{text}");

        fs::write(log_file(&machine), "x".repeat(MAX_LOG as usize + 1)).unwrap();
        log(&machine, "step", "after");
        assert!(fs::metadata(log_file(&machine)).unwrap().len() < 100);
        assert!(log_file(&machine).with_extension("old.log").exists());

        crashed(&machine, "boom");
        assert_eq!(last_crash(&machine).as_deref(), Some("boom"));
        assert_eq!(last_crash(&machine), None);

        let draft = draft(&machine, "1.2.3", Some("could not open\nmore"));
        assert_eq!(draft.title, "could not open");
        assert!(draft.facts[0].contains("1.2.3") && draft.log.contains("boom"));
    }
}
