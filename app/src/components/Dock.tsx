import { motion } from "motion/react";
import type { KeyboardEvent } from "react";
import { useSettings } from "../lib/settings";
import { Icon, type IconName } from "./Icon";

export type PageId = "home" | "links" | "packages" | "settings";

export const PAGES: { id: PageId; label: string; icon: IconName }[] = [
  { id: "home", label: "Home", icon: "home" },
  { id: "links", label: "Links", icon: "link" },
  { id: "packages", label: "Packages", icon: "box" },
  { id: "settings", label: "Settings", icon: "sliders" },
];

/** The way around the app. Arrow keys move along it, as in the ARIA tabs pattern. */
export function Dock(props: { page: PageId; waiting: Partial<Record<PageId, boolean>>; onPick: (page: PageId) => void }) {
  const { page, waiting, onPick } = props;
  const style = useSettings((s) => s.style);
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    const next = step && PAGES[(PAGES.findIndex((p) => p.id === page) + step + PAGES.length) % PAGES.length];
    if (!next) return;
    onPick(next.id);
    document.getElementById(`tab-${next.id}`)?.focus();
  };
  return (
    <div className="dock" role="tablist" aria-label="Pages" onKeyDown={onKeyDown}>
      {PAGES.map((p, index) => (
        <button
          key={p.id}
          id={`tab-${p.id}`}
          type="button"
          role="tab"
          aria-label={waiting[p.id] ? `${p.label}, something is waiting` : p.label}
          aria-selected={p.id === page}
          aria-controls="page"
          tabIndex={p.id === page ? 0 : -1}
          title={p.label}
          onClick={() => onPick(p.id)}
        >
          {p.id === page && (
            <motion.span layoutId="dock-thumb" className="dock-thumb" transition={{ duration: 0.34, ease: [0.2, 0.9, 0.3, 1] }} />
          )}
          <span className="dock-face">{style === "modern" ? <Icon name={p.icon} /> : style === "tui" ? `${index + 1}.${p.label}` : p.label}</span>
          {waiting[p.id] && <span className="dock-dot" />}
        </button>
      ))}
    </div>
  );
}
