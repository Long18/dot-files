// Turning a diff into rows, and remembering what was picked for every change. No DOM in here.

import type { Change, DiffBlock, DiffLine, FileDiff, Kept } from "./types";

export type Pick = "repo" | "mine" | "both";
/** Only what differs from the default, which is the repo's version. */
export type Picks = Record<string, Pick>;

export const pickKey = (id: string, path: string, index: number) => `${id}\n${path}\n${index}`;

/** What `apply` needs to know. Files where everything comes from the repo are left out. */
export function kept(changes: Change[], picks: Picks): Kept[] {
  return changes
    .map(({ id, files }) => ({
      id,
      files: files
        .map((file) => {
          const chosen = (pick: Pick) =>
            file.blocks.flatMap((b) => (b.kind === "change" && picks[pickKey(id, file.path, b.index)] === pick ? [b.index] : []));
          return { path: file.path, print: file.print, mine: chosen("mine"), both: chosen("both") };
        })
        .filter((f) => f.mine.length || f.both.length),
    }))
    .filter((k) => k.files.length);
}

type ChangeBlock = Extract<DiffBlock, { kind: "change" }>;

/** `gone` and `added` are the edit itself, `kept` is a line of yours that stays. */
export type Mark = "same" | "gone" | "added" | "kept";
export interface Shown extends DiffLine {
  mark: Mark;
}

const plain = (line: DiffLine) => [{ text: line.parts.map((p) => p.text).join(""), strong: false }];

/** Both sides of a change after a choice. `from` is the line number the result starts at. */
export function outcome({ old, new: next }: ChangeBlock, pick: Pick, from: number): { now: Shown[]; after: Shown[] } {
  const stays = pick !== "repo";
  const now = old.map((l): Shown => (stays ? { ...l, parts: plain(l), mark: "kept" } : { ...l, mark: "gone" }));
  const added = pick === "mine" ? [] : next.map((l): Shown => ({ ...l, parts: stays ? plain(l) : l.parts, mark: "added" }));
  return { now, after: [...added, ...(stays ? now : [])].map((l, i) => ({ ...l, number: from + i })) };
}

export interface Row {
  left: Shown | null;
  right: Shown | null;
}

/** Two sides next to each other, with gaps where one is shorter. */
export function pairs(left: Shown[], right: Shown[]): Row[] {
  return Array.from({ length: Math.max(left.length, right.length) }, (_, i) => ({ left: left[i] ?? null, right: right[i] ?? null }));
}

const AROUND = 3;

/** The part of an unchanged block worth showing, and how many lines are folded away in the middle. */
export function fold(lines: DiffLine[], first: boolean, last: boolean): { head: DiffLine[]; hidden: number; tail: DiffLine[] } {
  const head = first ? 0 : AROUND;
  const tail = last ? 0 : AROUND;
  // Folding one or two lines costs as much room as showing them.
  if (lines.length <= head + tail + 2) return { head: lines, hidden: 0, tail: [] };
  return { head: lines.slice(0, head), hidden: lines.length - head - tail, tail: tail ? lines.slice(-tail) : [] };
}

export const changesIn = (file: FileDiff) => file.blocks.filter((b): b is ChangeBlock => b.kind === "change");

/** Lines that come and go with the choices made so far. */
export function totals(change: Change, picks: Picks): { added: number; removed: number } {
  let [added, removed] = [0, 0];
  for (const file of change.files) {
    for (const block of changesIn(file)) {
      const pick = picks[pickKey(change.id, file.path, block.index)] ?? "repo";
      if (pick !== "mine") added += block.new.length;
      if (pick === "repo") removed += block.old.length;
    }
  }
  return { added, removed };
}
