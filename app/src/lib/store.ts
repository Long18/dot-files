import { create } from "zustand";
import { getApi } from "./api";
import type { Change, Kept, LinkRow, Overview, Packages, Report, Start } from "./types";

/** The first run, or a new look later on. */
export interface Setup extends Start {
  repos: string[];
  folders: number;
  /** The folder it is in right now. */
  now: string;
  done: boolean;
}

interface State {
  overview: Overview | null;
  packages: Packages | null;
  /** The links could not be read, so there is nothing to show but a way out. */
  loadFailed: boolean;
  /** The list could not be read. Kept apart from `error`, which goes away when it is dismissed. */
  packagesFailed: boolean;
  /** Set while the app asks which repo to use. */
  setup: Setup | null;
  /** The changes waiting for a yes or no. */
  preview: Change[] | null;
  /** Packages being installed right now. */
  installing: string[];
  /** The last thing that worked, shown for a moment. */
  note: string | null;
  /** What is running, in words. */
  busy: string | null;
  error: string | null;
  /** The app went down last time, and nobody was told yet. */
  crash: string | null;
  /** The issue being written. */
  report: Report | null;
  /** The last thing the package manager printed. */
  output: string | null;

  load(): Promise<void>;
  /** Looks again without getting in the way: no busy state, no message when it fails. */
  refresh(): Promise<void>;
  chooseRepo(): Promise<void>;
  scan(): Promise<void>;
  stopScan(): void;
  closeSetup(): void;
  useRepo(path: string): Promise<void>;
  createRepo(targets: string[]): Promise<void>;
  openPreview(ids: string[]): Promise<void>;
  closePreview(): void;
  applyPreview(kept?: Kept[]): Promise<void>;
  /** Puts the earlier file back where a link is now. */
  undo(id: string): Promise<void>;
  /** Gets the newest commits of the repo. */
  pull(): Promise<void>;
  loadPackages(): Promise<void>;
  install(names: string[]): Promise<void>;
  /** Shows a linked file in the file manager, or the repo. */
  reveal(id?: string): Promise<void>;
  allowLinks(): Promise<void>;
  copy(text: string): Promise<void>;
  say(note: string): void;
  dismissError(): void;
  /** Writes an issue, about a problem or an empty one. */
  startReport(problem: string | null): Promise<void>;
  closeReport(): void;
  lookForCrash(): Promise<void>;
  dismissCrash(): void;
  showLog(): Promise<void>;
}

export const needsWork = (link: LinkRow) => link.status !== null && link.status !== "ok";

/** Which search the events on screen belong to. */
let search = 0;
let fading: ReturnType<typeof setTimeout> | undefined;

export const useStore = create<State>()((set, get) => {
  /** One action at a time. A failure is shown, never swallowed. */
  async function run(label: string, action: () => Promise<Partial<State>>) {
    if (get().busy) return;
    set({ busy: label, error: null });
    // What led up to a problem is worth as much as the problem.
    void getApi().then((api) => api.log("step", label));
    try {
      set(await action());
    } catch (e) {
      set({ error: e instanceof Error ? e.message : String(e) });
    } finally {
      set({ busy: null, installing: [] });
    }
  }
  /** Small things that need no waiting. */
  async function ask(action: () => Promise<void>) {
    try {
      await action();
    } catch (e) {
      set({ error: e instanceof Error ? e.message : String(e) });
    }
  }
  const overview = async () => (await getApi()).overview();
  /** Opens a repo that was just picked, and shows right away what it would change. */
  async function opened(): Promise<Partial<State>> {
    get().stopScan();
    const next = await overview();
    const ids = next.links.filter(needsWork).map((l) => l.id);
    return { overview: next, packages: null, packagesFailed: false, setup: null, preview: ids.length ? await (await getApi()).preview(ids) : null };
  }

  return {
    overview: null,
    packages: null,
    loadFailed: false,
    packagesFailed: false,
    setup: null,
    preview: null,
    installing: [],
    note: null,
    busy: null,
    error: null,
    crash: null,
    report: null,
    output: null,

    load: () =>
      run("Checking links", async () => {
        set({ loadFailed: true });
        return { overview: await overview(), loadFailed: false };
      }),
    async refresh() {
      if (get().busy) return;
      try {
        const next = await overview();
        if (!get().busy) set({ overview: next });
      } catch {
        // The next check someone asks for shows the problem.
      }
    },
    chooseRepo: () =>
      run("Opening the repo", async () => {
        const chosen = await (await getApi()).chooseRepo();
        return chosen ? opened() : {};
      }),
    async scan() {
      const mine = ++search;
      const change = (next: (setup: Setup) => Partial<Setup>) => {
        const { setup } = get();
        if (setup && mine === search) set({ setup: { ...setup, ...next(setup) } });
      };
      try {
        const api = await getApi();
        set({ setup: { ...(await api.start()), repos: [], folders: 0, now: "", done: false } });
        await api.search((event) =>
          change((s) => (event.kind === "found" ? { repos: [...s.repos, event.repo] } : { folders: event.folders, now: event.now })),
        );
      } catch (e) {
        set({ error: e instanceof Error ? e.message : String(e) });
      }
      change(() => ({ done: true }));
    },
    stopScan: () => void getApi().then((api) => api.stopSearch()),
    closeSetup() {
      get().stopScan();
      set({ setup: null });
    },
    useRepo: (path) =>
      run("Opening the repo", async () => {
        await (await getApi()).useRepo(path);
        return opened();
      }),
    createRepo: (targets) =>
      run("Creating the repo", async () => {
        const path = get().setup?.newRepo;
        if (!path) return {};
        await (await getApi()).createRepo(path, targets);
        get().say(`Created ${path}`);
        return opened();
      }),
    openPreview: (ids) =>
      run("Preparing the preview", async () => ({ preview: await (await getApi()).preview(ids) })),
    closePreview: () => set({ preview: null }),
    applyPreview: (kept = []) =>
      run("Applying", async () => {
        const ids = (get().preview ?? []).filter((c) => !c.problem).map((c) => c.id);
        const failed = (await (await getApi()).apply(ids, kept)).filter((c) => c.problem);
        const done = ids.length - failed.length;
        if (done) get().say(`Applied ${done}`);
        return {
          preview: null,
          overview: await overview(),
          error: failed.length ? failed.map((c) => c.problem).join("\n") : null,
        };
      }),
    undo: (id) =>
      run("Putting the file back", async () => {
        await (await getApi()).undo(id);
        get().say("Your file is back");
        return { preview: null, overview: await overview() };
      }),
    pull: () =>
      run("Getting the latest", async () => {
        await (await getApi()).pull();
        get().say("The repo is up to date");
        return { overview: await overview(), packages: null };
      }),
    loadPackages: () =>
      run("Checking packages", async () => {
        set({ packagesFailed: true });
        return { packages: await (await getApi()).packages(), packagesFailed: false };
      }),
    install: (names) =>
      run(`Installing ${names.length === 1 ? names[0] : `${names.length} packages`}`, async () => {
        set({ installing: names });
        const api = await getApi();
        const output = await api.installPackages(names);
        get().say(`Installed ${names.length === 1 ? names[0] : names.length}`);
        return { output, packages: await api.packages() };
      }),
    reveal: (id) => ask(async () => (await getApi()).reveal(id)),
    allowLinks: () =>
      run("Waiting for Windows", async () => {
        await (await getApi()).allowLinks();
        get().say("Links are allowed");
        return { overview: await overview() };
      }),
    copy: (text) =>
      ask(async () => {
        await navigator.clipboard.writeText(text);
        get().say("Copied");
      }),
    say(note) {
      clearTimeout(fading);
      set({ note });
      fading = setTimeout(() => set({ note: null }), 2200);
    },
    dismissError: () => set({ error: null }),
    startReport: (problem) => ask(async () => set({ report: await (await getApi()).draftReport(problem), error: null, crash: null })),
    closeReport: () => set({ report: null }),
    lookForCrash: () => ask(async () => set({ crash: await (await getApi()).lastCrash() })),
    dismissCrash: () => set({ crash: null }),
    showLog: () => ask(async () => (await getApi()).showLog()),
  };
});
