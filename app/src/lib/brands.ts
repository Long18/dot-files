// Which icon goes with a name from dotfiles.toml, so the file itself needs no icon settings.

import type { IconName } from "../components/Icon";
import type { System } from "./types";

// The first match wins: "Unity C# rules" lives in Claude's folder but is about Unity.
const WORDS: [RegExp, IconName][] = [
  [/unity/, "unity"],
  [/claude/, "claude"],
  [/codex/, "codex"],
  [/cursor/, "cursor"],
  [/ideavim/, "ideavim"],
  [/neovim/, "neovim"],
  [/zsh/, "zsh"],
  [/powershell/, "powershell"],
  [/^git$/, "git"],
  [/brave/, "brave"],
  [/chrome/, "chrome"],
  [/sharex/, "sharex"],
  [/windowsdesktop/, "dotnet"],
  [/powertoys|winfetch|vcredist/, "windows"],
];

export function brand(name: string, fallback: IconName): IconName {
  const lower = name.toLowerCase();
  return WORDS.find(([word]) => word.test(lower))?.[1] ?? fallback;
}

export function systemIcon({ os, distro }: System): IconName {
  if (os !== "linux") return os;
  return distro === "ubuntu" || distro === "debian" || distro === "arch" || distro === "fedora" ? distro : "linux";
}
