// The only bridge to Rust. In a plain browser (development, tests) an in-memory demo answers instead.

import type { Mode } from "./settings";
import type { Change, Kept, Looking, Overview, Packages, Report, Sent, Start } from "./types";

export interface Api {
  overview(): Promise<Overview>;
  /** Opens the folder picker. `false` when it was closed without a choice. */
  chooseRepo(): Promise<boolean>;
  useRepo(path: string): Promise<void>;
  start(): Promise<Start>;
  /** Looks through every local drive. Ends when it is done or stopped. */
  search(on: (event: Looking) => void): Promise<void>;
  stopSearch(): Promise<void>;
  /** Makes a repo with copies of these configs, and uses it. */
  createRepo(path: string, targets: string[]): Promise<void>;
  preview(ids: string[]): Promise<Change[]>;
  apply(ids: string[], kept: Kept[]): Promise<Change[]>;
  /** Puts back the file that was there before the newest apply. */
  undo(id: string): Promise<void>;
  /** Gets the newest commits of the repo. */
  pull(): Promise<void>;
  /** Shows a linked file in the file manager, or the repo when there is no id. */
  reveal(id?: string): Promise<void>;
  /** Gets the permission to make links. Windows shows its own question. */
  allowLinks(): Promise<void>;
  packages(): Promise<Packages>;
  /** Returns what the package manager printed. */
  installPackages(names: string[]): Promise<string>;
  /** Colours the window's own buttons, and blurs what is behind the window. */
  setWindowLook(mode: Mode, blur: boolean): Promise<void>;
  /** Adds a step or a problem to the log file. */
  log(kind: string, text: string): Promise<void>;
  showLog(): Promise<void>;
  /** What took the app down last time. Answers once. */
  lastCrash(): Promise<string | null>;
  draftReport(problem: string | null): Promise<Report>;
  sendReport(title: string, body: string, print: string, again: boolean): Promise<Sent>;
  /** Opens GitHub with the issue filled in. `true` when it was cut to fit. */
  openReport(title: string, body: string): Promise<boolean>;
  openIssue(url: string): Promise<void>;
  /** The running version. */
  version(): Promise<string>;
  /** The newer release, or `null` when this is the newest. */
  checkUpdate(): Promise<{ version: string; notes: string } | null>;
  /** Restarts the app at the end. `progress` goes from 0 to 1, or is `null` when the size is unknown. */
  installUpdate(onProgress: (progress: number | null) => void): Promise<void>;
}

async function connect(): Promise<Api> {
  if (!("__TAURI_INTERNALS__" in globalThis)) return (await import("./demo")).demoApi(import.meta.env.MODE === "test" ? 0 : 1600);
  const { Channel, invoke } = await import("@tauri-apps/api/core");
  return {
    overview: () => invoke("overview"),
    async chooseRepo() {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const path = await open({ directory: true, title: "Choose your dotfiles repo" });
      if (!path) return false;
      await invoke("set_repo", { path });
      return true;
    },
    useRepo: (path) => invoke("set_repo", { path }),
    start: () => invoke("start"),
    search(on) {
      const events = new Channel<Looking>();
      events.onmessage = on;
      return invoke("search", { events });
    },
    stopSearch: () => invoke("stop_search"),
    createRepo: (path, targets) => invoke("create_repo", { path, targets }),
    preview: (ids) => invoke("preview", { ids }),
    apply: (ids, kept) => invoke("apply", { ids, kept }),
    undo: (id) => invoke("undo", { file: id }),
    pull: () => invoke("pull"),
    reveal: (id) => invoke("reveal", { file: id ?? null }),
    allowLinks: () => invoke("allow_links"),
    packages: () => invoke("packages"),
    installPackages: (names) => invoke("install_packages", { names }),
    async setWindowLook(mode, blur) {
      const { Effect, EffectState, getCurrentWindow } = await import("@tauri-apps/api/window");
      const window = getCurrentWindow();
      await window.setTheme(mode === "system" ? null : mode);
      // Each system takes the effect it knows. Linux has none and stays a plain window.
      if (blur) await window.setEffects({ effects: [Effect.UnderWindowBackground, Effect.Acrylic], state: EffectState.Active });
      else await window.clearEffects();
    },
    log: (kind, text) => invoke("log", { kind, text }),
    showLog: () => invoke("show_log"),
    lastCrash: () => invoke("last_crash"),
    draftReport: (problem) => invoke("draft_report", { problem }),
    sendReport: (title, body, print, again) => invoke("send_report", { title, body, print, again }),
    openReport: (title, body) => invoke("open_report", { title, body }),
    openIssue: (url) => invoke("open_issue", { url }),
    version: async () => (await import("@tauri-apps/api/app")).getVersion(),
    async checkUpdate() {
      const { check } = await import("@tauri-apps/plugin-updater");
      const update = await check();
      return update && { version: update.version, notes: update.body ?? "" };
    },
    async installUpdate(onProgress) {
      const { check } = await import("@tauri-apps/plugin-updater");
      const { relaunch } = await import("@tauri-apps/plugin-process");
      const update = await check();
      if (!update) return;
      let size: number | undefined;
      let done = 0;
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") size = event.data.contentLength;
        if (event.event === "Progress") done += event.data.chunkLength;
        onProgress(size ? Math.min(done / size, 1) : null);
      });
      await relaunch();
    },
  };
}

let connection: Promise<Api> | null = null;

export function getApi(): Promise<Api> {
  connection ??= connect();
  return connection;
}
