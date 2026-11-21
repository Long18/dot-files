import { create } from "zustand";
import { getApi } from "./api";

export type UpdateState =
  | { step: "idle" }
  | { step: "checking" }
  | { step: "current" }
  | { step: "available"; version: string; notes: string }
  | { step: "installing"; version: string; /** 0 to 1, or null while the size is unknown. */ progress: number | null }
  | { step: "failed"; problem: string };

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
  }
}

interface Updates {
  version: string;
  state: UpdateState;
  /** Reads the running version, and looks for a newer one when asked to. */
  start(check: boolean): Promise<void>;
  /** `quiet`: a check nobody asked for, so being offline is not an error. */
  check(quiet?: boolean): Promise<void>;
  /** Downloads, installs and restarts into the new version. */
  install(): Promise<void>;
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export const useUpdates = create<Updates>()((set, get) => ({
  version: "",
  state: { step: "idle" },

  async start(check) {
    set({ version: await (await getApi()).version() });
    if (check) await get().check(true);
  },

  async check(quiet = false) {
    const { step } = get().state;
    if (step === "checking" || step === "installing") return;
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
    if (state.step !== "available") return;
    const { version } = state;
    set({ state: { step: "installing", version, progress: null } });
    try {
      await (await getApi()).installUpdate((progress) => set({ state: { step: "installing", version, progress } }));
    } catch (e) {
      set({ state: { step: "failed", problem: message(e) } });
    }
  },
}));
