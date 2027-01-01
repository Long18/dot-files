// An in-memory backend with sample data. It never touches the computer.

import type { Api } from "./api";
import type { Change, DiffBlock, DiffLine, FileDiff, GitState, LinkRow, PackageRow, Status, System } from "./types";

const link = (name: string, source: string, target: string, status: Status, merged = false): LinkRow => ({
  id: target,
  name,
  source,
  target,
  merged,
  status,
  problem: null,
});

const line = (number: number, text: string, strong?: string): DiffLine => {
  const at = strong ? text.indexOf(strong) : -1;
  if (!strong || at < 0) return { number, parts: [{ text, strong: false }] };
  const parts = [
    { text: text.slice(0, at), strong: false },
    { text: strong, strong: true },
    { text: text.slice(at + strong.length), strong: false },
  ];
  return { number, parts: parts.filter((p) => p.text) };
};
const lines = (from: number, text: string) => text.split("\n").map((l, i) => line(from + i, l));
const file = (blocks: DiffBlock[], keepable: boolean, path = ""): FileDiff => {
  const count = (side: "old" | "new") => blocks.reduce((n, b) => n + (b.kind === "change" ? b[side].length : 0), 0);
  return { path, added: count("new"), removed: count("old"), blocks, note: null, keepable, print: "demo" };
};

const SHARED = "\ntypeset -U path PATH\npath=(~/.local/bin $path)\n\n# Oh My Zsh, when it is installed\nexport ZSH=~/.oh-my-zsh\nif [[ -r $ZSH/oh-my-zsh.sh ]]; then\n  ZSH_THEME=robbyrussell\n  plugins=(git)\n  source $ZSH/oh-my-zsh.sh\nfi";

/** Sample text for the changes, one of every kind. */
function diffs(id: string, status: Status | null, merged: boolean, earlier: boolean): FileDiff[] {
  if (status === "ok") {
    return earlier ? [file([{ kind: "change", index: 0, old: lines(1, "Always answer in English."), new: lines(1, "Reply in the language I write in."), secret: false }], false)] : [];
  }
  if (merged) {
    return [
      file(
        [
          { kind: "same", lines: lines(1, "{") },
          { kind: "change", index: 0, old: [line(2, '  "model": "opus"', "")], new: [line(2, '  "model": "opus",', ","), ...lines(3, '  "permissions": {\n    "deny": [\n      "Bash(git reset --hard*)",\n      "Bash(git push --force*)"\n    ]\n  }')], secret: false },
          { kind: "same", lines: lines(3, "}") },
        ],
        false,
      ),
    ];
  }
  if (status === "missing") return [file([{ kind: "change", index: 0, old: [], new: lines(1, "# How to answer\n\n- Reply in the language I write in.\n- Solution first, reasoning after."), secret: false }], false)];
  if (id === "~/.ideavimrc") {
    return [
      file(
        [
          { kind: "same", lines: lines(1, "set number\nset relativenumber") },
          { kind: "change", index: 0, old: [line(3, "set scrolloff=3", "3")], new: [line(3, "set scrolloff=5", "5")], secret: false },
          { kind: "change", index: 1, old: [], new: lines(4, "set ideajoin\nset commentary"), secret: false },
        ],
        true,
      ),
    ];
  }
  return [
    file(
      [
        { kind: "change", index: 0, old: [line(1, "export EDITOR=vim", "vim")], new: [line(1, "export EDITOR=nvim", "nvim")], secret: false },
        { kind: "same", lines: lines(2, SHARED) },
        { kind: "change", index: 1, old: lines(13, "alias gs='git status'\nalias gp='git pull'"), new: lines(13, "(( $+commands[zoxide] )) && eval \"$(zoxide init zsh)\""), secret: false },
        { kind: "same", lines: lines(15, "") },
        { kind: "change", index: 2, old: lines(16, "export NOTES_API_TOKEN=abcd1234efgh"), new: [], secret: true },
      ],
      true,
    ),
  ];
}

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));

const SYSTEMS: Record<System["os"], System> = {
  macos: { os: "macos", name: "macOS 26.1", distro: null, wsl: false, arch: "aarch64", shell: "zsh", needs: [] },
  windows: { os: "windows", name: "Windows 11", distro: null, wsl: false, arch: "x86_64", shell: "PowerShell", needs: [{ kind: "links" }] },
  linux: { os: "linux", name: "Ubuntu 24.04", distro: "ubuntu", wsl: true, arch: "x86_64", shell: "zsh", needs: [] },
};

const MANAGERS: Record<System["os"], string> = { macos: "brew", windows: "scoop", linux: "apt" };

/** `?setup=found` and `?setup=new` show the first run, `?fail=1` and `?crash=1` show problems. */
const asks = (name: string) => ("location" in globalThis ? new URLSearchParams(location.search).get(name) : null);

/** Open the browser preview with `?os=windows` or `?os=linux` to see the other systems. */
function sampleSystem(): System {
  return SYSTEMS[asks("os") as System["os"]] ?? SYSTEMS.macos;
}

/** `wait` slows installs down so the browser preview shows their progress. */
export function demoApi(wait = 0): Api {
  const system = { ...sampleSystem() };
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
        files: diffs(id, status, merged, undoable.has(id)),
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
    async apply(ids, kept) {
      if (asks("fail")) throw new Error("could not link ~/.zshrc: permission denied (os error 13)");
      const done = changes(ids);
      if (kept.length) git = { ...git, changed: git.changed + kept.length };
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
    async allowLinks() {
      await pause(wait / 2);
      system.needs = [];
    },
    setWindowLook: async () => {},
    log: async () => {},
    showLog: async () => {},
    lastCrash: async () => (asks("crash") ? "panicked at src/main.rs:12: the window was gone" : null),
    draftReport: async (problem) => ({
      title: problem?.split("\n")[0] ?? "",
      problem,
      facts: ["Dotfiles 0.3.0", `${system.name}, ${system.arch}`, `Shell: ${system.shell}`],
      log: "2027-01-01 06:29:20Z start  Dotfiles 0.3.0\n2027-01-01 06:29:24Z step   Applying\n2027-01-01 06:29:26Z error  could not read ~/.zshrc: permission denied",
      print: "dot-5f3a91c2",
      account: asks("account"),
    }),
    async sendReport(_title, _body, _print, again) {
      await pause(wait / 2);
      return { url: "https://github.com/Long18/dot-files/issues/12", known: asks("known") !== null && !again };
    },
    openReport: async () => false,
    openIssue: async () => {},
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
