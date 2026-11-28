import { describe, expect, it } from "vitest";
import { glow, letter } from "./field";

describe("the field", () => {
  const lines = ["abcdef", "uvwxyz"];
  const row = (index: number, travelled: number) => Array.from({ length: 6 }, (_, c) => letter(lines, index, c, travelled)).join("");

  it("runs neighbouring rows in opposite directions and never runs out of text", () => {
    const [even, odd] = [row(0, 0), row(1, 0)];
    expect(row(0, 1)).toBe(even.slice(1) + even[0]);
    expect(row(1, 1)).toBe(odd.at(-1) + odd.slice(0, -1));
    expect(row(1, 500)).toMatch(/^[u-z]{6}$/);
    expect(letter([], 0, 0, 0)).toBe(" ");
  });

  it("is brightest under the pointer and dark out of reach", () => {
    expect(glow(0)).toBe(1);
    expect(glow(60)).toBeGreaterThan(glow(120));
    expect(glow(400)).toBe(0);
  });
});
