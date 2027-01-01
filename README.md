<p align="center">
  <img src="docs/icon.png" alt="" width="112">
</p>

# Dotfiles

[![CI](https://github.com/Long18/dot-files/actions/workflows/ci.yml/badge.svg?branch=dev)](https://github.com/Long18/dot-files/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

My shell, editor and coding-agent configs, with a small Rust app that puts them in place on macOS, Windows and Linux.

![Home, with the system, links, packages and app version](docs/screenshots/home.png)

It links the configs from this repo into your home folder, so editing a file here changes it everywhere it is used. Before it touches anything it shows what will change line by line, and a file you already have is kept next to the new one as `.old`.

![A config now and after apply, side by side, with a choice for every change](docs/screenshots/review.png)

## Screenshots

| Links | Settings |
| --- | --- |
| ![Links, with what is waiting above what is applied](docs/screenshots/links.png) | ![Settings](docs/screenshots/settings.png) |

| Space | TUI |
| --- | --- |
| ![The Space style](docs/screenshots/space.png) | ![The TUI style](docs/screenshots/tui.png) |

![Home in light mode](docs/screenshots/home-light.png)

Screenshots use sample data.

## Download

**[Get the latest version](https://github.com/Long18/dot-files/releases/latest)**

| System | File |
| --- | --- |
| macOS, Apple silicon | `Dotfiles_<version>_aarch64.dmg` |
| macOS, Intel | `Dotfiles_<version>_x64.dmg` |
| Windows | `Dotfiles_<version>_x64-setup.exe` |
| Linux | `Dotfiles_<version>_amd64.deb` or `.AppImage` |

The app is not signed with an Apple or Microsoft certificate. On macOS, open it once, then allow it in System Settings > Privacy & Security. On Windows, choose More info > Run anyway.

The first time it opens, the app looks through every local drive for a folder with `dotfiles.toml` in it. That takes about 20 seconds for a million folders, and you can pick one as soon as it shows up.

- If one is yours, choose **Use it**. You see what would change before you apply it.
- If none is, it offers to make `~/dotfiles` from the configs you already have. Files that look like they hold a password or key start switched off.

It skips system folders, caches, network drives and plugged-in phones. To use the configs in this repo, clone it first. Links > Repo > Switch looks again later.

## Set up from the terminal

You need [Git](https://git-scm.com) and [Rust](https://rustup.rs). Building the app also needs [Node 24](https://nodejs.org).

```bash
git clone https://github.com/Long18/dot-files.git
cd dot-files
cargo install --path crates/dot-cli --root ~/.local

dot system            # what this computer is, and what it needs first
dot setup             # finds this repo, shows what would change, then asks
dot packages --install
```

`~/.local/bin` has to be on your `PATH`. The zsh config here adds it. On Windows, add it yourself.

To build the app yourself, run `npm ci` and `npx tauri build` in `app/`.

What is different on each system:

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Packages from | Homebrew | Scoop | apt, pacman or Homebrew |
| Shell config | zsh | PowerShell 7, and cmd through Clink | zsh |
| Do this first | Install Homebrew | Install Scoop | |

Windows lets only administrators make links until Developer Mode is on. The app asks Windows for that the first time you apply: say Yes once, and it stays on. In the terminal, `dot allow-links` does the same. If you say No, nothing changes. It does not copy instead, because copies drift apart without anyone noticing.

For Linux inside Windows, run `wsl --install` in PowerShell, then follow the Linux steps in there.

## What goes where

`dotfiles.toml` lists every link and package. Add an entry there and both the app and `dot` pick it up.

| Folder | Holds |
| --- | --- |
| `shell/` | zsh and PowerShell configs, the cmd prompt |
| `neovim/` | Neovim. [Notes](neovim/README.md) |
| `vim/` | IdeaVim, and an older Vim config |
| `agents/` | One set of rules for Claude Code, Codex and Cursor, plus Claude Code settings |
| `winfetch/` | Winfetch |
| `crates/dot-core/` | The code that links, merges, installs and checks |
| `crates/dot-cli/` | The `dot` command |
| `app/` | The window: Tauri and React |

Two things stay out of the repo, in `~/.config/dotfiles/`:

- `secrets.env` for keys. Copy [`secrets.env.example`](secrets.env.example) to start.
- `local.zsh` or `local.ps1` for lines only one computer needs.

## The `dot` command

| Command | What it does |
| --- | --- |
| `dot setup` | Finds your dotfiles or makes new ones, and asks before each step |
| `dot system` | Shows the system, shell and package manager, and what is missing |
| `dot allow-links` | Windows only: gets permission to make links, once |
| `dot status` | Compares this computer with the repo |
| `dot check` | The same, but exits with 1 when something differs |
| `dot diff [file]` | Shows what `dot apply` would change inside the files |
| `dot apply [--dry-run]` | Links and merges everything |
| `dot undo <file>` | Puts back the file that was there before `dot apply` |
| `dot packages [--install]` | Lists packages, or installs the missing ones |
| `dot unity new <branch>` | Makes a Git worktree of a Unity project with `Library` already in it |
| `dot unity list`, `recycle`, `remove` | Looks after those worktrees |
| `dot seed <path>` | Copies the files listed in `.worktreeinclude` into a worktree |

### Unity worktrees

A fresh worktree makes Unity import the whole project again. `dot unity new` copies `Library` from a checkout that already has it. On APFS the copy is a clone, so it takes almost no extra space until files change.

`Library` is never shared between two checkouts, because Unity allows one Editor per `Library`. `recycle` and `remove` refuse when the Editor is open, when there are uncommitted changes, or when commits are not pushed.

## Coding agents

Claude Code, Codex and Cursor all read [`agents/AGENTS.md`](agents/AGENTS.md). Change it once and all three follow.

> [!WARNING]
> The Claude Code settings here turn on `bypassPermissions`, so Claude runs commands without asking. The usual forms of `git reset --hard`, `git push --force`, `git clean -f` and `git branch -D` are denied. `rm -rf` is not. Read [`settings.json`](agents/claude/settings.json) before you apply it, or remove its `[[merge]]` entry from `dotfiles.toml`.

Those settings are merged, not linked. Claude Code writes to the same file, so your own keys stay.

[What I actually use](docs/agent-usage.md) has the counts behind some of these choices.

## When something goes wrong

The app writes problems, and the steps before them, to `~/.config/dotfiles/logs/dotfiles.log`. It stays on your computer.

An error message has a **Report** button, and so has Settings > Problems. It opens an issue that is already written: what went wrong, the system and version, and the end of the log. You read it, add what you were doing, and choose:

- **Send as you**, when the [GitHub CLI](https://cli.github.com) is installed and signed in. If the same problem was reported before, it shows you that issue first.
- **Open on GitHub**, which fills in the page in your browser.

Issues are public. Your home folder, user name, email addresses and anything that looks like a key are taken out before it reaches the log, but read it before you send it. The app has no GitHub password or token of its own.

## The app

Three styles (Modern, Space, TUI), five colours, light and dark. Blur and opacity are settings, and opacity goes down to 0. Blur needs macOS or Windows.

**The review** opens before anything is applied. It shows every file now and after, side by side or in one column, and marks the words that changed. For each change you pick a side:

| Choice | What you get |
| --- | --- |
| Repo | The repo's lines. Yours stay in the `.old` file |
| Mine | Your lines, and not the repo's |
| Both | The repo's lines, then yours |

Your file becomes a link to the repo, so **Mine** and **Both** write your lines into the repo. They show up as a change to commit. A line that looks like a password or key gets a warning first. Alt+Down and Alt+Up go from change to change.

**Links** shows what is waiting and what is applied. Open an applied link to put your earlier file back. The repo is there too: what you changed on this computer, and a button that gets the newest commits.

It looks for a new version when it opens and every four hours after that, and asks before it does anything. Say yes and it downloads, closes and opens again by itself. You can turn the check off.

## Release a version

```bash
git tag -a v0.2.0 -m "What is new"
git push origin v0.2.0
```

The tag is the version, and its message is what people see before they update. GitHub Actions builds and signs the app for all three systems and publishes it once every build has passed. Installed apps then offer the update.

If you fork this, make your own key with `npx tauri signer generate`, put the public half in `app/src-tauri/tauri.conf.json`, and save the private half as the `TAURI_SIGNING_PRIVATE_KEY` secret.

## Limits

- I use this on macOS. Windows and Linux are built and tested in CI, but I have not used the window there.
- Undo works for links. For Claude Code settings, which are merged, the earlier file is next to it as `.old`.
- **Get latest** never merges. If both sides changed, it says so and leaves the repo alone.
- An old `.old` file is never overwritten. The next backup gets a number.

## Work on it

```bash
cargo test
cargo clippy --workspace --all-targets -- -D warnings

cd app
npm run dev      # the window in a browser, with sample data
npm test
npm run tauri:dev
```

Add `?os=windows` or `?os=linux` to the browser address to see the other systems, and `?setup=found` or `?setup=new` for the first run. Set `DOTFILES_HOME` to a temporary folder to try `dot` without touching your own files.

## License

[MIT](LICENSE)
