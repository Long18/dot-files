import { useState } from "react";
import { type Mark, type Pick, type Picks, type Shown, fold, outcome, pairs, pickKey } from "../lib/review";
import type { DiffBlock, DiffLine, FileDiff } from "../lib/types";

interface Props {
  id: string;
  file: FileDiff;
  split: boolean;
  picks: Picks;
  /** Missing when there is nothing to choose, as for a change that already happened. */
  onPick?: (index: number, pick: Pick) => void;
}

const SIGN: Record<Mark, string> = { gone: "-", added: "+", kept: "=", same: "" };

function Cell({ line }: { line: Shown | null }) {
  return (
    <div className="line" data-mark={line?.mark ?? "gap"}>
      <span className="line-number">{line?.number}</span>
      <span className="line-sign">{line && SIGN[line.mark]}</span>
      <code>
        {line?.parts.map((part, i) => (part.strong ? <mark key={i}>{part.text}</mark> : <span key={i}>{part.text}</span>))}
      </code>
    </div>
  );
}

function Same({ lines, first, last, split, shift }: { lines: DiffLine[]; first: boolean; last: boolean; split: boolean; shift: number }) {
  const [open, setOpen] = useState(false);
  const { head, hidden, tail } = open ? { head: lines, hidden: 0, tail: [] } : fold(lines, first, last);
  const rows = (some: DiffLine[]) =>
    some.map((line) => (
      <div key={line.number} className="lines">
        <Cell line={{ ...line, mark: "same" }} />
        {split && <Cell line={{ ...line, number: line.number + shift, mark: "same" }} />}
      </div>
    ));
  return (
    <>
      {rows(head)}
      {hidden > 0 && (
        <button type="button" className="fold" onClick={() => setOpen(true)}>
          Show {hidden} lines that stay the same
        </button>
      )}
      {rows(tail)}
    </>
  );
}

const LABEL: Record<Pick, string> = { repo: "Repo", mine: "Mine", both: "Both" };

interface ChangedProps {
  block: Extract<DiffBlock, { kind: "change" }>;
  split: boolean;
  pick: Pick;
  /** The line number its result starts at. */
  from: number;
  onPick?: (pick: Pick) => void;
}

function Changed({ block, split, pick, from, onPick }: ChangedProps) {
  const { old, new: next } = block;
  const { now, after } = outcome(block, pick, from);
  // With one side empty there is nothing to combine.
  const options: Pick[] = old.length && next.length ? ["repo", "mine", "both"] : ["repo", "mine"];
  // In one column a line that stays is shown once, where it ends up.
  const rows = split
    ? pairs(now, after).map((row, i) => (
        <div key={i} className="lines">
          <Cell line={row.left} />
          <Cell line={row.right} />
        </div>
      ))
    : [...now.filter((l) => l.mark === "gone"), ...after].map((line, i) => <Cell key={i} line={line} />);
  return (
    <div className="change" data-pick={onPick ? pick : undefined} tabIndex={-1}>
      {onPick && (
        <div className="change-bar">
          <span>
            {pick === "repo" && (old.length ? (next.length ? "Takes the repo's lines" : "Your lines go away") : "Adds lines from the repo")}
            {pick !== "repo" && (block.secret ? "May hold a key, and would go into the repo" : old.length ? "Your lines go into the repo" : "Takes these lines out of the repo")}
          </span>
          <div className="pick" role="radiogroup" aria-label="Which lines to use">
            {options.map((option) => (
              <button key={option} type="button" role="radio" aria-checked={option === pick} data-warn={block.secret && option !== "repo"} onClick={() => onPick(option)}>
                {LABEL[option]}
              </button>
            ))}
          </div>
        </div>
      )}
      {rows}
    </div>
  );
}

/** One file, line by line: how it is now, and how it will be. */
export function DiffView({ id, file, split, picks, onPick }: Props) {
  if (file.note) return <p className="diff-note">{file.note}</p>;
  // The next line of the file as it is now, and how far the result is ahead of it.
  let place = 1;
  let shift = 0;
  return (
    <div className="diff" data-split={split}>
      {file.blocks.map((block, i) => {
        if (block.kind === "same") {
          place += block.lines.length;
          return <Same key={i} lines={block.lines} first={i === 0} last={i === file.blocks.length - 1} split={split} shift={shift} />;
        }
        const pick = picks[pickKey(id, file.path, block.index)] ?? "repo";
        const from = place + shift;
        place += block.old.length;
        shift += (pick === "mine" ? block.old.length : block.new.length + (pick === "both" ? block.old.length : 0)) - block.old.length;
        return (
          <Changed key={i} block={block} split={split} pick={pick} from={from} onPick={file.keepable && onPick ? (next) => onPick(block.index, next) : undefined} />
        );
      })}
    </div>
  );
}
