import { useStore } from "../lib/store";
import type { Change } from "../lib/types";
import { changeText } from "../lib/words";
import { Button } from "./Button";
import { Dialog } from "./Dialog";

/** What is about to happen, before it happens. */
export function ChangeDialog({ changes }: { changes: Change[] }) {
  const busy = useStore((s) => s.busy);
  const { closePreview, applyPreview, reveal, undo } = useStore.getState();
  const ready = changes.filter((c) => !c.problem && c.status !== "ok").length;
  const only = changes.length === 1 ? changes[0] : undefined;

  return (
    <Dialog title={only ? only.name : `${changes.length} changes`} onClose={closePreview}>
      {(leave) => (
        <>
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
                {only && c.previous && (
                  <p>
                    Your earlier file is in <code className="kept">{c.previous}</code>
                  </p>
                )}
              </li>
            ))}
          </ul>
          <div className="sheet-buttons">
            {only?.previous && (
              <Button working={busy === "Putting the file back"} onClick={() => void undo(only.id)}>
                Put my file back
              </Button>
            )}
            {only && only.status !== "missing" && <Button onClick={() => void reveal(only.id)}>Show file</Button>}
            {ready > 0 ? (
              <Button strong working={busy === "Applying"} onClick={() => void applyPreview()}>
                {only ? "Apply" : `Apply ${ready}`}
              </Button>
            ) : (
              <Button strong onClick={leave}>
                Done
              </Button>
            )}
          </div>
        </>
      )}
    </Dialog>
  );
}
