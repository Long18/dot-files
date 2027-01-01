import { describe, expect, it } from "vitest";
import { gitText, notesText } from "./words";

describe("words", () => {
  it("say what the repo needs", () => {
    const git = { branch: "dev", changed: 1, ahead: 0, behind: 3, remote: true };
    expect(gitText(git)).toBe("dev · 1 file changed here · 3 commits to get");
    expect(gitText({ ...git, changed: 0, behind: 0 })).toBe("dev · No changes");
  });

  it("leave GitHub parts out of release notes", () => {
    const notes = "## What's Changed\n* feat: scan everything by @me in https://github.com/a/b/pull/1\n\n**Full Changelog**: https://github.com/a";
    expect(notesText(notes)).toBe("What's Changed\n- feat: scan everything");
    expect(notesText("**Full Changelog**: https://x")).toBe("");
  });
});
