import { motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { useStore } from "../lib/store";
import type { Change } from "../lib/types";
import { changeText } from "../lib/words";
import { Button } from "./Button";
import { Icon } from "./Icon";

const settle = [0.2, 0.9, 0.3, 1] as const;

/** What is about to happen, in the middle of the window. It opens as a small bar that grows wide, then tall. */
export function ChangeDialog({ changes }: { changes: Change[] }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [leaving, setLeaving] = useState(false);
  const busy = useStore((s) => s.busy);
  const close = useStore((s) => s.closePreview);
  const apply = useStore((s) => s.applyPreview);
  const reveal = useStore((s) => s.reveal);
  const ready = changes.filter((c) => !c.problem && c.status !== "ok").length;
  const only = changes.length === 1 ? changes[0] : undefined;

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  return (
    <dialog
      ref={dialog}
      className="dialog"
      data-leaving={leaving}
      aria-labelledby="dialog-title"
      onCancel={(e) => {
        e.preventDefault();
        setLeaving(true);
      }}
      onPointerDown={(e) => {
        if (e.target === dialog.current) setLeaving(true);
      }}
    >
      <motion.div
        className="sheet"
        initial={{ width: 160, height: 46, opacity: 0 }}
        animate={leaving ? { width: 160, height: 46, opacity: 0 } : { width: "min(540px, 100%)", height: "auto", opacity: 1 }}
        transition={
          leaving
            ? { height: { duration: 0.2, ease: settle }, width: { duration: 0.2, delay: 0.08, ease: settle }, opacity: { duration: 0.12, delay: 0.18 } }
            : { opacity: { duration: 0.12 }, width: { duration: 0.28, delay: 0.05, ease: settle }, height: { duration: 0.36, delay: 0.17, ease: settle } }
        }
        onAnimationComplete={() => {
          if (leaving) close();
        }}
      >
        <motion.div className="sheet-body" initial={{ opacity: 0 }} animate={{ opacity: leaving ? 0 : 1 }} transition={leaving ? { duration: 0.08 } : { duration: 0.22, delay: 0.3 }}>
          <h2 id="dialog-title">{only ? only.name : `${changes.length} changes`}</h2>
          <ul className="changes">
            {changes.map((c) => (
              <li key={c.id}>
                {!only && <h3>{c.name}</h3>}
                <code>{c.target}</code>
                <p data-problem={c.problem !== null}>{changeText(c)}</p>
                {c.details.length > 0 && (
                  <details open={only !== undefined}>
                    <summary>{c.merged ? "What it adds" : `${c.details.length} only in your file`}</summary>
                    <pre>{c.details.join("\n")}</pre>
                  </details>
                )}
                {c.backup && (
                  <p>
                    Kept as <code className="kept">{c.backup}</code>
                  </p>
                )}
              </li>
            ))}
          </ul>
          <div className="sheet-buttons">
            {only && only.status !== "missing" && <Button onClick={() => void reveal(only.id)}>Show file</Button>}
            {ready > 0 ? (
              <Button strong working={busy === "Applying"} onClick={() => void apply()}>
                {only ? "Apply" : `Apply ${ready}`}
              </Button>
            ) : (
              <Button strong onClick={() => setLeaving(true)}>
                Done
              </Button>
            )}
          </div>
        </motion.div>
        <button type="button" className="sheet-close" aria-label="Close" onClick={() => setLeaving(true)}>
          <Icon name="close" size={18} />
        </button>
      </motion.div>
    </dialog>
  );
}
