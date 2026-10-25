import type { ReactNode } from "react";

interface Props {
  children: ReactNode;
  onClick: () => void;
  /** The one action the screen is about. */
  strong?: boolean;
  small?: boolean;
  /** Its own work is running. It keeps its place and its width, and cannot be pressed twice. */
  working?: boolean;
  /** Why it cannot be pressed right now. No reason means it can. */
  blocked?: string | false | null;
  label?: string;
}

/** Every text button: rest, hover, press, focus, working and blocked. */
export function Button({ children, onClick, strong, small, working = false, blocked, label }: Props) {
  const off = working || Boolean(blocked);
  return (
    <button
      type="button"
      className={["button", strong && "strong", small && "small"].filter(Boolean).join(" ")}
      data-working={working}
      aria-busy={working}
      aria-disabled={off}
      aria-label={label}
      title={blocked || undefined}
      onClick={() => {
        if (!off) onClick();
      }}
    >
      <span>{children}</span>
    </button>
  );
}
