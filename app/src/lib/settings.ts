import { create } from "zustand";
import { persist } from "zustand/middleware";
import { getApi } from "./api";

export const STYLES = ["modern", "space", "tui"] as const;
export const COLOURS = ["ember", "moss", "slate", "honey", "phosphor"] as const;
export const MODES = ["system", "dark", "light"] as const;
export const BLURS = ["off", "soft", "strong"] as const;

export type Style = (typeof STYLES)[number];
export type Colour = (typeof COLOURS)[number];
export type Mode = (typeof MODES)[number];
export type Blur = (typeof BLURS)[number];

export interface Settings {
  style: Style;
  colour: Colour;
  mode: Mode;
  /** Blurs the desktop behind the window, and the page behind a dialog. */
  blur: Blur;
  /** How solid the window is, from 0 to 100. */
  opacity: number;
  motion: boolean;
  /** How a diff is laid out. A narrow window always uses one column. */
  diffView: "split" | "unified";
  /** Look for a new version when the app opens. */
  checkOnStart: boolean;
  /** Compare the links again when the window comes back to the front. */
  checkOnFocus: boolean;
}

export const DEFAULTS: Settings = {
  style: "modern",
  colour: "ember",
  mode: "system",
  blur: "strong",
  opacity: 78,
  motion: true,
  diffView: "split",
  checkOnStart: true,
  checkOnFocus: true,
};

/** Each style starts in the colour it was drawn for. Any colour can be picked afterwards. */
const HOME_COLOUR: Record<Style, Colour> = { modern: "ember", space: "moss", tui: "phosphor" };

interface Store extends Settings {
  set(change: Partial<Settings>): void;
  setStyle(style: Style): void;
}

export const useSettings = create<Store>()(
  persist(
    (set) => ({
      ...DEFAULTS,
      set: (change) => set(change),
      setStyle: (style) => set({ style, colour: HOME_COLOUR[style] }),
    }),
    { name: "settings", version: 1, migrate: () => ({}) as Store },
  ),
);

/** Keeps the page and the window in step with the settings and the system. */
export function followSettings() {
  const dark = matchMedia("(prefers-color-scheme: dark)");
  const show = () => {
    const { style, colour, mode, blur, opacity, motion } = useSettings.getState();
    const root = document.documentElement;
    Object.assign(root.dataset, {
      style,
      colour,
      mode: mode === "system" ? (dark.matches ? "dark" : "light") : mode,
      blur,
      motion: motion ? "on" : "off",
    });
    root.style.setProperty("--opacity", `${opacity}%`);
    // Without these the window is only less pretty, so a failure is not worth an error message.
    void getApi()
      .then((api) => api.setWindowLook(mode, blur !== "off"))
      .catch(() => {});
  };
  show();
  useSettings.subscribe(show);
  dark.addEventListener("change", show);
}
