import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { brand } from "../lib/brands";
import { changesIn, kept, type Picks, pickKey, totals } from "../lib/review";
import { useSettings } from "../lib/settings";
import { useStore } from "../lib/store";
import type { Change, FileDiff } from "../lib/types";
import { changeText } from "../lib/words";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { DiffView } from "./DiffView";
import { Icon } from "./Icon";

const wide = matchMedia("(min-width: 760px)");
const useWide = () =>
  useSyncExternalStore(
    (on) => {
      wide.addEventListener("change", on);
      return () => wide.removeEventListener("change", on);
    },
    () => wide.matches,
  );

function Counts({ added, removed }: { added: number; removed: number }) {
  return (
    <span className="counts">
      <span data-kind="new" aria-label={`${added} lines added`}>
        +{added}
      </span>
      <span data-kind="old" aria-label={`${removed} lines removed`}>
        -{removed}
      </span>
    </span>
  );
}

/** Starts open when it touches lines that are here now. Whole new files are long and hold no surprise. */
const startsOpen = (change: Change, all: Change[]) => all.length === 1 || change.files.some((f) => f.removed > 0);

/** What apply will change, file by file, with a choice for every change. */
export function ReviewDialog({ changes }: { changes: Change[] }) {
  const busy = useStore((s) => s.busy);
  const asksWindows = useStore((s) => s.overview?.system.needs.some((n) => n.kind === "links") ?? false);
  const { closePreview, applyPreview, reveal, undo } = useStore.getState();
  const { diffView, set } = useSettings();
  const canSplit = useWide();
  const split = canSplit && diffView === "split";
  const list = useRef<HTMLUListElement>(null);
  const [picks, setPicks] = useState<Picks>({});
  const [open, setOpen] = useState(() => new Set(changes.filter((c) => startsOpen(c, changes)).map((c) => c.id)));

  const ready = changes.filter((c) => !c.problem && c.status !== "ok").length;
  const only = changes.length === 1 ? changes[0] : undefined;
  const sums = changes.map((c) => totals(c, picks));
  const sum = { added: sums.reduce((n, s) => n + s.added, 0), removed: sums.reduce((n, s) => n + s.removed, 0) };
  const saved = Object.values(picks).filter((p) => p !== "repo").length;

  const pickAll = (change: Change, files: FileDiff[], pick: "repo" | "mine") =>
    setPicks((now) => ({ ...now, ...Object.fromEntries(files.flatMap((f) => changesIn(f).map((b) => [pickKey(change.id, f.path, b.index), pick]))) }));

  /** Brings the next or previous change to the top, like moving through search results. */
  const jump = (step: 1 | -1) => {
    const box = list.current;
    if (!box) return;
    const top = box.getBoundingClientRect().top;
    const spots = [...box.querySelectorAll<HTMLElement>(".change")].map((element) => ({ element, at: element.getBoundingClientRect().top - top - 44 }));
    const next = step === 1 ? spots.find((s) => s.at > 4) : spots.findLast((s) => s.at < -4);
    if (!next) return;
    box.scrollBy({ top: next.at, behavior: document.documentElement.dataset.motion === "off" ? "auto" : "smooth" });
    next.element.focus({ preventScroll: true });
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.altKey || (e.key !== "ArrowDown" && e.key !== "ArrowUp")) return;
      e.preventDefault();
      jump(e.key === "ArrowDown" ? 1 : -1);
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, []);

  return (
    <Dialog wide title={only ? only.name : `${changes.length} changes`} onClose={closePreview}>
      {(leave) => (
        <>
          <div className="review-bar">
            <Counts {...sum} />
            {canSplit && (
              <div className="pick" role="radiogroup" aria-label="Layout">
                {(["split", "unified"] as const).map((view) => (
                  <button key={view} type="button" role="radio" aria-checked={view === diffView} onClick={() => set({ diffView: view })}>
                    {view === "split" ? "Side by side" : "In one column"}
                  </button>
                ))}
              </div>
            )}
            <div className="ways">
              <button type="button" className="icon-button" aria-label="Previous change" title="Previous change (Alt+Up)" onClick={() => jump(-1)}>
                <Icon name="up" size={18} />
              </button>
              <button type="button" className="icon-button" aria-label="Next change" title="Next change (Alt+Down)" onClick={() => jump(1)}>
                <Icon name="down" size={18} />
              </button>
            </div>
          </div>

          <ul className="review" ref={list}>
            {changes.map((c) => {
              const shown = open.has(c.id);
              const mixable = c.status === "ok" ? [] : c.files.filter((f) => f.keepable);
              const count = mixable.reduce((n, f) => n + changesIn(f).length, 0);
              const mine = mixable.flatMap((f) => changesIn(f).map((b) => picks[pickKey(c.id, f.path, b.index)] ?? "repo")).filter((p) => p === "mine").length;
              return (
                <li key={c.id} className="review-file">
                  <button
                    type="button"
                    className="review-head"
                    aria-expanded={shown}
                    onClick={() => setOpen((now) => new Set(shown ? [...now].filter((id) => id !== c.id) : [...now, c.id]))}
                  >
                    <Icon name={shown ? "down" : "right"} size={18} />
                    <Icon name={brand(c.name, "file")} size={18} />
                    <strong>{c.name}</strong>
                    <code>{c.target}</code>
                    <Counts {...totals(c, picks)} />
                  </button>
                  {shown && (
                    <>
                      <div className="review-about">
                        <p data-problem={c.problem !== null}>
                          {changeText(c)}
                          {c.backup && (
                            <>
                              {" "}
                              Kept as <code>{c.backup}</code>.
                            </>
                          )}
                          {c.previous && (
                            <>
                              {" "}
                              Your earlier file is in <code>{c.previous}</code>.
                            </>
                          )}
                        </p>
                        {count > 1 && (
                          <Button small onClick={() => pickAll(c, mixable, mine === count ? "repo" : "mine")}>
                            {mine === count ? "Use the repo for all" : "Keep all mine"}
                          </Button>
                        )}
                      </div>
                      {c.files.length > 0 && split && (
                        <div className="lines sides" aria-hidden="true">
                          <span>{c.status === "ok" ? "Before" : "Now"}</span>
                          <span>{c.status === "ok" ? "Now" : "After"}</span>
                        </div>
                      )}
                      {c.files.map((file) => (
                        <div key={file.path}>
                          {file.path && (
                            <h4>
                              {file.path} <Counts added={file.added} removed={file.removed} />
                            </h4>
                          )}
                          <DiffView
                            id={c.id}
                            file={file}
                            split={split}
                            picks={picks}
                            onPick={c.status === "ok" ? undefined : (index, pick) => setPicks((now) => ({ ...now, [pickKey(c.id, file.path, index)]: pick }))}
                          />
                        </div>
                      ))}
                      {!c.files.length && !c.problem && <p className="diff-note">{c.status === "ok" ? "Nothing to compare" : "The text stays exactly the same"}</p>}
                    </>
                  )}
                </li>
              );
            })}
          </ul>

          {ready > 0 && asksWindows && <p className="saved">Windows asks for permission first. Say Yes, and it does not ask again.</p>}
          {saved > 0 && (
            <p className="saved" role="status">
              {saved === 1 ? "1 change" : `${saved} changes`} will be written into the repo, so other computers get {saved === 1 ? "it" : "them"} too.
            </p>
          )}
          <div className="sheet-buttons">
            {only?.previous && (
              <Button working={busy === "Putting the file back"} onClick={() => void undo(only.id)}>
                Put my file back
              </Button>
            )}
            {only && only.status !== "missing" && <Button onClick={() => void reveal(only.id)}>Show file</Button>}
            {ready > 0 ? (
              <Button strong working={busy === "Applying"} onClick={() => void applyPreview(kept(changes, picks))}>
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
