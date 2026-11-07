import { describe, expect, it } from "vitest";
import { decode } from "./decode";

describe("decode", () => {
  it("settles from the left, keeps its width, and ends on the text", () => {
    const halfway = decode("Packages", 0.5, () => 0);
    expect(halfway).toHaveLength(8);
    expect(halfway.startsWith("Pa")).toBe(true);
    expect(halfway).not.toBe("Packages");
    expect(decode("Packages", 1)).toBe("Packages");
  });
});
