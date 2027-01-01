import { beforeEach, describe, expect, it, vi } from "vitest";
import { getApi } from "./api";
import { issueBody, issueNumber } from "./report";
import { useStore } from "./store";
import type { Report } from "./types";

const report: Report = { title: "could not link", problem: "could not link\n```", facts: ["Dotfiles 1.0.0", "Windows 11, x86_64"], log: "line", print: "dot-1", account: "me" };
const state = () => useStore.getState();

beforeEach(() => {
  vi.restoreAllMocks();
  useStore.setState(useStore.getInitialState(), true);
});

describe("an issue", () => {
  it("says what happened, and leaves out what was not given", () => {
    const body = issueBody(report, " applying ", true);
    expect(body).toContain("### What I was doing\n\napplying\n\n### What went wrong\n\n```\ncould not link\n'''\n```");
    expect(body).toContain("- Windows 11, x86_64");
    expect(body).toContain("<details>");
    expect(body).toContain("`dot-1`");

    const short = issueBody({ ...report, problem: null }, "", false);
    expect(short.startsWith("### Computer")).toBe(true);
    expect(short).not.toMatch(/Log|dot-1/);
  });

  it("knows its number", () => {
    expect(issueNumber("https://github.com/a/b/issues/12")).toBe("#12");
  });
});

describe("reporting", () => {
  it("writes the issue from the error on screen", async () => {
    vi.spyOn(await getApi(), "overview").mockRejectedValueOnce("not valid");
    await state().load();
    await state().startReport(state().error);
    expect(state().report).toMatchObject({ problem: "not valid", title: "not valid" });
    // The report took over from the message.
    expect(state().error).toBeNull();
  });

  it("offers a crash from last time once", async () => {
    vi.spyOn(await getApi(), "lastCrash").mockResolvedValueOnce("boom").mockResolvedValue(null);
    await state().lookForCrash();
    expect(state().crash).toBe("boom");
    await state().startReport(state().crash);
    expect(state().crash).toBeNull();
  });
});
