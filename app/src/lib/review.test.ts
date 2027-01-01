import { describe, expect, it } from "vitest";
import { fold, kept, outcome, pairs, type Pick, pickKey } from "./review";
import type { Change, DiffLine } from "./types";

const lines = (n: number): DiffLine[] => Array.from({ length: n }, (_, i) => ({ number: i + 1, parts: [{ text: `${i}`, strong: false }] }));

describe("review", () => {
  it("sends only what was kept", () => {
    const change = (id: string) =>
      ({
        id,
        files: [
          {
            path: "a",
            print: "p",
            blocks: [
              { kind: "change", index: 0, old: lines(1), new: lines(1), secret: false },
              { kind: "same", lines: lines(2) },
              { kind: "change", index: 1, old: lines(1), new: [], secret: false },
            ],
          },
        ],
      }) as unknown as Change;
    const picks = { [pickKey("x", "a", 1)]: "mine", [pickKey("x", "a", 0)]: "both", [pickKey("y", "a", 0)]: "repo" } as const;
    expect(kept([change("x"), change("y")], picks)).toEqual([{ id: "x", files: [{ path: "a", print: "p", mine: [1], both: [0] }] }]);
  });

  it("folds long stretches that did not change, and never just a line or two", () => {
    expect(fold(lines(20), false, false)).toMatchObject({ hidden: 14 });
    expect(fold(lines(20), true, false)).toMatchObject({ head: [], hidden: 17 });
    expect(fold(lines(8), false, false).hidden).toBe(0);
    expect(fold(lines(9), true, true)).toMatchObject({ head: [], hidden: 9, tail: [] });
  });

  it("shows the result of every choice", () => {
    const block = { kind: "change" as const, index: 0, old: lines(2), new: lines(1), secret: false };
    const after = (pick: Pick) => outcome(block, pick, 7).after.map((l) => `${l.number} ${l.mark}`);
    expect(after("repo")).toEqual(["7 added"]);
    expect(after("mine")).toEqual(["7 kept", "8 kept"]);
    expect(after("both")).toEqual(["7 added", "8 kept", "9 kept"]);
    expect(outcome(block, "repo", 7).now.map((l) => l.mark)).toEqual(["gone", "gone"]);

    const { now, after: next } = outcome(block, "repo", 7);
    expect(pairs(now, next).map((r) => [r.left?.number, r.right?.number])).toEqual([
      [1, 7],
      [2, undefined],
    ]);
  });
});
