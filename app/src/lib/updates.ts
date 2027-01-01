import { create } from "zustand";
import { getApi } from "./api";

export type UpdateState =
  | { step: "idle" }
  | { step: "checking" }
  | { step: "current" }
  | { step: "available"; version: string; notes: string }
  | { step: "installing"; version: string; /** 0 to 1, or null while the size is unknown. */ progress: number | null }
  | { step: "failed"; problem: string }
  /** It was found but could not be installed. Worth another try. */
  | { step: "stuck"; version: string; notes: string; problem: string };

/** One short line about where the update is. */
export function updateText(state: UpdateState): string {
  switch (state.step) {
    case "idle":
      return "Not checked yet";
    case "checking":
      return "Checking";
    case "current":
      return "Up to date";
    case "available":
      return `${state.version} is ready`;
    case "installing":
      return state.progress === null ? `Installing ${state.version}` : `Installing, ${Math.round(state.progress * 100)}%`;
    case "failed":
      return "Could not check";
    case "stuck":
      return `Could not install ${state.version}`;
  }
}

interface Updates {
  version: string;
  state: UpdateState;
  /** "Later" was picked. The question stays away until someone looks for updates again. */
  later: boolean;
  /** Reads the running version, and looks for a newer one when asked to. */
  start(check: boolean): Promise<void>;
  /** `quiet`: a check nobody asked for, so being offline is not an error. */
  check(quiet?: boolean): Promise<void>;
  postpone(): void;
  /** Downloads, installs and restarts into the new version. */
  install(): Promise<void>;
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export const useUpdates = create<Updates>()((set, get) => ({
  version: "",
  state: { step: "idle" },
  later: false,
  postpone: () => set({ later: true }),

  async start(check) {
    set({ version: await (await getApi()).version() });
    if (check) await get().check(true);
  },

  async check(quiet = false) {
    const { step } = get().state;
    if (step === "checking" || step === "installing") return;
    // A check nobody asked for does not bring the question back.
    if (quiet && step === "available") return;
    if (!quiet) set({ later: false });
    set({ state: { step: "checking" } });
    try {
      const api = await getApi();
      const found = await api.checkUpdate();
      set({ state: found ? { step: "available", ...found } : { step: "current" } });
    } catch (e) {
      set({ state: quiet ? { step: "idle" } : { step: "failed", problem: message(e) } });
    }
  },

  async install() {
    const { state } = get();
    if (state.step !== "available" && state.step !== "stuck") return;
    const { version, notes } = state;
    set({ state: { step: "installing", version, progress: null } });
    try {
      await (await getApi()).installUpdate((progress) => set({ state: { step: "installing", version, progress } }));
    } catch (e) {
      set({ state: { step: "stuck", version, notes, problem: message(e) } });
    }
  },
}));

const HOURS = 60 * 60 * 1000;

/** Looks when the app opens and every four hours after that, for a window that stays open for days. */
export function followUpdates(wanted: () => boolean): () => void {
  void useUpdates.getState().start(wanted());
  const timer = setInterval(() => {
    if (wanted()) void useUpdates.getState().check(true);
  }, 4 * HOURS);
  return () => clearInterval(timer);
}
