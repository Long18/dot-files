import { motion } from "motion/react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Icon } from "./Icon";

const settle = [0.2, 0.9, 0.3, 1] as const;

interface Props {
  title: string;
  onClose: () => void;
  /** Room for something to read, not just a question. */
  wide?: boolean;
  /** Work is running that closing would hide. */
  locked?: boolean;
  /** `leave` plays the way out, then calls `onClose`. */
  children: (leave: () => void) => ReactNode;
}

/** A question in the middle of the window. It opens as a small bar that grows wide, then tall. */
export function Dialog({ title, onClose, wide = false, locked = false, children }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const sheet = useRef<HTMLDivElement>(null);
  const [leaving, setLeaving] = useState(false);
  const leave = () => {
    if (!locked) setLeaving(true);
  };

  useEffect(() => {
    dialog.current?.showModal();
    // Otherwise the first button looks picked before anyone touched anything. Tab still starts there.
    sheet.current?.focus();
  }, []);

  return (
    <dialog
      ref={dialog}
      className="dialog"
      data-leaving={leaving}
      aria-labelledby="dialog-title"
      onCancel={(e) => {
        e.preventDefault();
        leave();
      }}
      onPointerDown={(e) => {
        if (e.target === dialog.current) leave();
      }}
    >
      <motion.div
        ref={sheet}
        tabIndex={-1}
        className="sheet"
        data-wide={wide}
        initial={{ width: 160, height: 46, opacity: 0 }}
        animate={leaving ? { width: 160, height: 46, opacity: 0 } : { width: wide ? "min(1120px, 100%)" : "min(540px, 100%)", height: "auto", opacity: 1 }}
        transition={
          leaving
            ? { height: { duration: 0.2, ease: settle }, width: { duration: 0.2, delay: 0.08, ease: settle }, opacity: { duration: 0.12, delay: 0.18 } }
            : { opacity: { duration: 0.12 }, width: { duration: 0.28, delay: 0.05, ease: settle }, height: { duration: 0.36, delay: 0.17, ease: settle } }
        }
        onAnimationComplete={() => {
          if (leaving) onClose();
        }}
      >
        <motion.div className="sheet-body" initial={{ opacity: 0 }} animate={{ opacity: leaving ? 0 : 1 }} transition={leaving ? { duration: 0.08 } : { duration: 0.22, delay: 0.3 }}>
          <h2 id="dialog-title">{title}</h2>
          {children(leave)}
        </motion.div>
        {!locked && (
          <button type="button" className="sheet-close" aria-label="Close" onClick={leave}>
            <Icon name="close" size={18} />
          </button>
        )}
      </motion.div>
    </dialog>
  );
}
