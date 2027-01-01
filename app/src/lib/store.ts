import { create } from "zustand";
import { getApi } from "./api";
import type { Change, LinkRow, Overview, Packages, Scan } from "./types";

interface State {
  overview: Overview | null;
  packages: Packages | null;
  /** Set while the app asks which repo to use. */
  found: Scan | null;
  /** The changes waiting for a yes or no. */
  preview: Change[] | null;
  /** Packages being installed right now. */
  installing: string[];
  /** The last thing that worked, shown for a moment. */
  note: string | null;
  /** What is running, in words. */
  busy: string | null;
  error: string | null;
  /** The last thing the package manager printed. */
  output: string | null;

  load(): Promise<void>;
  chooseRepo(): Promise<void>;
  scan(): Promise<void>;
  closeScan(): void;
  useRepo(path: string): Promise<void>;
  createRepo(targets: string[]): Promise<void>;
  openPreview(ids: string[]): Promise<void>;
  closePreview(): void;
  applyPreview(): Promise<void>;
  loadPackages(): Promise<void>;
  install(names: string[]): Promise<void>;
  /** Shows a linked file in the file manager, or the repo. */
  reveal(id?: string): Promise<void>;
  openDeveloperSettings(): Promise<void>;
  copy(text: string): Promise<void>;
  say(note: string): void;
  dismissError(): void;
}

export const needsWork = (link: LinkRow) => link.status !== null && link.status !== "ok";

let fading: ReturnType<typeof setTimeout> | undefined;

export const useStore = create<State>()((set, get) => {
  /** One action at a time. A failure is shown, never swallowed. */
  async function run(label: string, action: () => Promise<Partial<State>>) {
    if (get().busy) return;
    set({ busy: label, error: null });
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
    const next = await overview();
    const ids = next.links.filter(needsWork).map((l) => l.id);
    return { overview: next, packages: null, found: null, preview: ids.length ? await (await getApi()).preview(ids) : null };
  }

  return {
    overview: null,
    packages: null,
    found: null,
    preview: null,
    installing: [],
    note: null,
    busy: null,
    error: null,
    output: null,

    load: () => run("Checking links", async () => ({ overview: await overview() })),
    chooseRepo: () =>
      run("Opening the repo", async () => {
        const chosen = await (await getApi()).chooseRepo();
        return chosen ? opened() : {};
      }),
    scan: () => run("Looking for your dotfiles", async () => ({ found: await (await getApi()).scan() })),
    closeScan: () => set({ found: null }),
    useRepo: (path) =>
      run("Opening the repo", async () => {
        await (await getApi()).useRepo(path);
        return opened();
      }),
    createRepo: (targets) =>
      run("Creating the repo", async () => {
        const path = get().found?.newRepo;
        if (!path) return {};
        await (await getApi()).createRepo(path, targets);
        get().say(`Created ${path}`);
        return opened();
      }),
    openPreview: (ids) =>
      run("Preparing the preview", async () => ({ preview: await (await getApi()).preview(ids) })),
    closePreview: () => set({ preview: null }),
    applyPreview: () =>
      run("Applying", async () => {
        const ids = (get().preview ?? []).filter((c) => !c.problem).map((c) => c.id);
        const failed = (await (await getApi()).apply(ids)).filter((c) => c.problem);
        const done = ids.length - failed.length;
        if (done) get().say(`Applied ${done}`);
        return {
          preview: null,
          overview: await overview(),
          error: failed.length ? failed.map((c) => `${c.target}: ${c.problem}`).join("\n") : null,
        };
      }),
    loadPackages: () =>
      run("Checking packages", async () => ({ packages: await (await getApi()).packages() })),
    install: (names) =>
      run(`Installing ${names.length === 1 ? names[0] : `${names.length} packages`}`, async () => {
        set({ installing: names });
        const api = await getApi();
        const output = await api.installPackages(names);
        get().say(`Installed ${names.length === 1 ? names[0] : names.length}`);
        return { output, packages: await api.packages() };
      }),
    reveal: (id) => ask(async () => (await getApi()).reveal(id)),
    openDeveloperSettings: () => ask(async () => (await getApi()).openDeveloperSettings()),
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
  };
});
