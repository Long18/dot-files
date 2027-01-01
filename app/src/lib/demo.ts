// An in-memory backend with sample data. It never touches the computer.

import type { Api } from "./api";
import type { Change, GitState, LinkRow, PackageRow, Status, System } from "./types";

const link = (name: string, source: string, target: string, status: Status, merged = false): LinkRow => ({
  id: target,
  name,
  source,
  target,
  merged,
  status,
  problem: null,
});

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));

const SYSTEMS: Record<System["os"], System> = {
  macos: { os: "macos", name: "macOS 26.1", distro: null, wsl: false, arch: "aarch64", shell: "zsh", needs: [] },
  windows: { os: "windows", name: "Windows 11", distro: null, wsl: false, arch: "x86_64", shell: "PowerShell", needs: [{ kind: "developerMode" }] },
  linux: { os: "linux", name: "Ubuntu 24.04", distro: "ubuntu", wsl: true, arch: "x86_64", shell: "zsh", needs: [] },
};

const MANAGERS: Record<System["os"], string> = { macos: "brew", windows: "scoop", linux: "apt" };

/** `?setup=found` and `?setup=new` show the first run. */
const asks = (name: string) => ("location" in globalThis ? new URLSearchParams(location.search).get(name) : null);

/** Open the browser preview with `?os=windows` or `?os=linux` to see the other systems. */
function sampleSystem(): System {
  return SYSTEMS[asks("os") as System["os"]] ?? SYSTEMS.macos;
}

/** `wait` slows installs down so the browser preview shows their progress. */
export function demoApi(wait = 0): Api {
  const system = sampleSystem();
  let stopped = false;
  let repo = asks("setup") ? null : "~/dot-files";
  const links = [
    link("Zsh", "shell/zshrc", "~/.zshrc", "conflict"),
    link("IdeaVim", "vim/vimrc", "~/.ideavimrc", "drift"),
    link("Neovim", "neovim/init.vim", "~/.config/nvim/init.vim", "ok"),
    link("Neovim", "neovim/ginit.vim", "~/.config/nvim/ginit.vim", "ok"),
    link("Neovim", "neovim/coc-settings.json", "~/.config/nvim/coc-settings.json", "ok"),
    link("Neovim", "neovim/settings", "~/.config/nvim/settings", "ok"),
    link("Claude Code rules", "agents/AGENTS.md", "~/.claude/CLAUDE.md", "ok"),
    link("Codex rules", "agents/AGENTS.md", "~/.codex/AGENTS.md", "missing"),
    link("Cursor rules", "agents/AGENTS.md", "~/.cursor/rules/global.mdc", "ok"),
    link("Unity C# rules", "agents/claude/rules/unity-csharp.md", "~/.claude/rules/unity-csharp.md", "ok"),
    link("Claude Code settings", "agents/claude/settings.json", "~/.claude/settings.json", "drift", true),
  ];
  const packages: PackageRow[] = ([
    { name: "git", about: "Version control", installed: true },
    { name: "neovim", about: "Editor", installed: true },
    { name: "fzf", about: "Fuzzy finder for files and history", installed: false },
    { name: "zoxide", about: "Jump to folders you use often with z", installed: false },
    { name: "eza", about: "File listings with Git status", installed: false },
    { name: "ripgrep", about: "Fast text search", installed: true },
    { name: "bat", about: "File preview with syntax colours", installed: true },
    { name: "zsh-autosuggestions", about: "Suggests commands from your history", installed: false },
    { name: "zsh-syntax-highlighting", about: "Colours commands as you type", installed: false },
  ] as const).map((p) => ({ ...p, command: `${MANAGERS[system.os]} install ${p.name}` }));
  const undoable = new Set(["~/.claude/CLAUDE.md"]);
  let git: GitState = { branch: "main", changed: 2, ahead: 0, behind: 1, remote: true };
  const changes = (ids: string[]): Change[] =>
    links
      .filter((l) => ids.includes(l.id))
      .map(({ id, name, target, merged, status }) => ({
        id,
        name,
        target,
        merged,
        status: status ?? "ok",
        backup: status === "conflict" || (merged && status === "drift") ? `${target}.old` : null,
        details:
          status === "conflict"
            ? ["export EDITOR=vim", "alias gs='git status'"]
            : merged && status === "drift"
              ? ["permissions", "hooks"]
              : [],
        previous: status === "ok" && undoable.has(id) ? `${target}.old` : null,
        problem: null,
      }));
  return {
    overview: async () => ({ system, repo, git, links: repo ? links.map((l) => ({ ...l })) : [] }),
    async chooseRepo() {
      repo = "~/dot-files";
      return true;
    },
    async useRepo(path) {
      repo = path;
    },
    start: async () => ({
      configs: [
        { name: "Zsh", target: "~/.zshrc", secret: false },
        { name: "Bash", target: "~/.bashrc", secret: true },
        { name: "Git", target: "~/.gitconfig", secret: false },
        { name: "Neovim", target: "~/.config/nvim", secret: false },
        { name: "Claude Code rules", target: "~/.claude/CLAUDE.md", secret: false },
      ],
      newRepo: "~/dotfiles",
    }),
    async search(on) {
      stopped = false;
      const repos = asks("setup") === "new" ? [] : ["~/dot-files", "~/Projects/dotfiles"];
      for (let step = 1; step <= 20 && !stopped; step++) {
        await pause(wait / 8);
        on({ kind: "at", folders: step * 51_283, now: `~/Projects/app-${step}/src/components` });
        const repo = step % 4 === 0 && repos.shift();
        if (repo) on({ kind: "found", repo });
      }
    },
    async stopSearch() {
      stopped = true;
    },
    async createRepo(path) {
      await pause(wait / 2);
      repo = path;
    },
    preview: async (ids) => changes(ids),
    async apply(ids) {
      const done = changes(ids);
      for (const c of done) if (c.backup) undoable.add(c.id);
      for (const l of links) if (ids.includes(l.id)) l.status = "ok";
      return done;
    },
    async undo(id) {
      undoable.delete(id);
      for (const l of links) if (l.id === id) l.status = "conflict";
    },
    async pull() {
      await pause(wait / 2);
      git = { ...git, behind: 0 };
    },
    reveal: async () => {},
    openDeveloperSettings: async () => {},
    setWindowLook: async () => {},
    version: async () => "0.1.0",
    checkUpdate: async () => ({ version: "0.2.0", notes: "Themes, settings and updates from inside the app." }),
    async installUpdate(onProgress) {
      for (const progress of [0.5, 1]) {
        await pause(wait / 2);
        onProgress(progress);
      }
    },
    packages: async () => ({ manager: MANAGERS[system.os], items: packages.map((p) => ({ ...p })) }),
    async installPackages(names) {
      await pause(wait);
      for (const p of packages) if (names.includes(p.name)) p.installed = true;
      return `Installed ${names.join(", ")}`;
    },
  };
}
