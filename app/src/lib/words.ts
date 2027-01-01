// What the app calls things, in one place.

import type { Change, GitState, LinkRow, Need, Status, System } from "./types";

export const COMPUTER: Record<System["os"], string> = { macos: "This Mac", windows: "This PC", linux: "This computer" };

const STATUS: Record<Status, string> = {
  ok: "Applied",
  missing: "Not set",
  drift: "Points elsewhere",
  conflict: "Your own file",
};

export function statusText(link: LinkRow): string {
  if (link.status === null) return "Can't read";
  return link.merged && link.status === "drift" ? "Missing settings" : STATUS[link.status];
}

export function changeText(change: Change): string {
  if (change.problem) return change.problem;
  if (change.merged && change.status !== "ok") return "Adds the repo's settings to your file. Yours stay.";
  if (change.status === "missing") return "Adds a link. Nothing is there yet.";
  if (change.status === "drift") return "Points this link at the repo.";
  if (change.status === "conflict") return "Moves your file aside and links the repo's.";
  return change.merged ? "Your file has every setting from the repo." : "This link goes to the repo.";
}

const CHIPS: Record<string, string> = { aarch64: "ARM", x86_64: "x64" };

export function systemText({ os, arch, wsl, shell }: System): string {
  const chip = os === "macos" ? (arch === "aarch64" ? "Apple silicon" : "Intel") : (CHIPS[arch] ?? arch);
  return [chip, wsl && "WSL", shell].filter(Boolean).join(" · ");
}

export function needText(need: Need): string {
  return need.kind === "manager" ? `Needs ${need.name}. Paste the command in a terminal.` : "Windows asks once before links can be made.";
}

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** What is different between the repo here and the one on the server. */
export function gitText(git: GitState | null): string {
  if (!git) return "Not a Git repo, so it stays on this computer";
  const parts = [
    git.changed && `${count(git.changed, "file")} changed here`,
    git.ahead && `${count(git.ahead, "commit")} to push`,
    git.behind && `${count(git.behind, "commit")} to get`,
  ].filter(Boolean);
  return [git.branch ?? "No branch", ...(parts.length ? parts : ["No changes"])].join(" · ");
}

/** Release notes without the parts that only make sense on GitHub. */
export function notesText(notes: string): string {
  return notes
    .split("\n")
    .filter((line) => !/full changelog|^<!--/i.test(line))
    .map((line) => line.replace(/^#+\s*/, "").replace(/^\*\s/, "- ").replace(/\s+by @\S+ in \S+$/, ""))
    .join("\n")
    .trim();
}
