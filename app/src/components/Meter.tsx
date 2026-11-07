import { motion } from "motion/react";
import { useSettings } from "../lib/settings";

const R = 30;
const CELLS = 20;

/** A ring in Modern, a row of cells in Space and TUI. */
export function Meter({ done, total, label }: { done: number; total: number; label: string }) {
  const style = useSettings((s) => s.style);
  const part = total ? done / total : 0;
  const name = `${label}: ${done} of ${total}`;
  if (style !== "modern") {
    return (
      <div className="cells" role="img" aria-label={name}>
        {Array.from({ length: CELLS }, (_, i) => (
          <span key={i} data-on={i < Math.round(part * CELLS)} style={{ transitionDelay: `${i * 14}ms` }} />
        ))}
      </div>
    );
  }
  return (
    <svg className="ring" viewBox="0 0 72 72" role="img" aria-label={name}>
      <circle cx="36" cy="36" r={R} />
      <motion.circle
        className="ring-fill"
        cx="36"
        cy="36"
        r={R}
        transform="rotate(-90 36 36)"
        initial={{ pathLength: 0 }}
        animate={{ pathLength: part }}
        transition={{ duration: 0.9, ease: [0.2, 0.9, 0.3, 1], delay: 0.25 }}
      />
      <text x="36" y="40.5" textAnchor="middle">
        {Math.round(part * 100)}%
      </text>
    </svg>
  );
}
