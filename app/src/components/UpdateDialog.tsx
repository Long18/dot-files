import { updateText, useUpdates } from "../lib/updates";
import { notesText } from "../lib/words";
import { Button } from "./Button";
import { Dialog } from "./Dialog";

/** Asks once about a new version. After a yes it downloads, restarts and opens again by itself. */
export function UpdateDialog() {
  const { version, state, later } = useUpdates();
  const { install, postpone } = useUpdates.getState();
  if (later || (state.step !== "available" && state.step !== "installing" && state.step !== "stuck")) return null;
  const notes = state.step === "installing" ? "" : notesText(state.notes);
  const installing = state.step === "installing";
  const part = installing ? state.progress : null;

  return (
    <Dialog title={`Update to ${state.version}?`} onClose={postpone} locked={installing}>
      {(leave) => (
        <>
          <ul className="changes">
            <li>
              {installing ? (
                <>
                  <p role="status">{part === 1 ? "Restarting" : updateText(state)}</p>
                  <div className="bar" role="progressbar" aria-label="Update" aria-valuemin={0} aria-valuemax={100} aria-valuenow={part === null ? undefined : Math.round(part * 100)}>
                    <span data-unknown={part === null} style={{ width: part === null ? undefined : `${part * 100}%` }} />
                  </div>
                </>
              ) : (
                <>
                  {state.step === "stuck" && <p data-problem="true">{state.problem}</p>}
                  <p>You have {version}. The app closes, updates and opens again by itself.</p>
                  {notes && <pre>{notes}</pre>}
                </>
              )}
            </li>
          </ul>
          {!installing && (
            <div className="sheet-buttons">
              <Button onClick={leave}>Later</Button>
              <Button strong onClick={() => void install()}>
                {state.step === "stuck" ? "Try again" : "Update and restart"}
              </Button>
            </div>
          )}
        </>
      )}
    </Dialog>
  );
}
