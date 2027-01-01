// The shapes `app/src-tauri/src/commands.rs` sends.

export type Status = "ok" | "missing" | "drift" | "conflict";

export interface LinkRow {
  /** The full target path. Also the id for `preview` and `apply`. */
  id: string;
  name: string;
  /** Path inside the repo. */
  source: string;
  /** The target with the home folder shortened to `~`. */
  target: string;
  merged: boolean;
  status: Status | null;
  /** Why the status could not be read. */
  problem: string | null;
}

/** Something to do by hand once, before the rest works. */
export type Need = { kind: "manager"; name: string; command: string } | { kind: "developerMode" };

export interface System {
  os: "macos" | "linux" | "windows";
  name: string;
  /** The Linux distribution's short name, such as `ubuntu`. */
  distro: string | null;
  wsl: boolean;
  arch: string;
  shell: string | null;
  needs: Need[];
}

export interface Overview {
  system: System;
  /** `null` until a repo is chosen. */
  repo: string | null;
  /** `null` when the folder is not a Git repo. */
  git: GitState | null;
  links: LinkRow[];
}

export interface GitState {
  branch: string | null;
  /** Files changed and not committed. */
  changed: number;
  ahead: number;
  behind: number;
  /** There is a server to get changes from. */
  remote: boolean;
}

/** What a new repo could start from. */
export interface Start {
  configs: { name: string; target: string; /** A line looks like a password or key. */ secret: boolean }[];
  /** Where it would go. */
  newRepo: string;
}

export type Looking = { kind: "found"; repo: string } | { kind: "at"; folders: number; now: string };

export interface Change {
  id: string;
  name: string;
  target: string;
  merged: boolean;
  status: Status;
  backup: string | null;
  /** The earlier file that `undo` would put back. */
  previous: string | null;
  /** Lines only your file has, or the settings a merge adds. */
  details: string[];
  problem: string | null;
}

export interface PackageRow {
  name: string;
  about: string;
  installed: boolean;
  /** What to type to install it by hand. */
  command: string;
}

export interface Packages {
  /** `null` when the system has no supported package manager. */
  manager: string | null;
  items: PackageRow[];
}
