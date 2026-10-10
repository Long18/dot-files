import { beforeEach, describe, expect, it, vi } from "vitest";
import { getApi } from "./api";
import { needsWork, useStore } from "./store";

const state = () => useStore.getState();

beforeEach(() => {
  vi.restoreAllMocks();
  useStore.setState(useStore.getInitialState(), true);
});

describe("links", () => {
  it("previews first and changes nothing until applied", async () => {
    await state().load();
    const ids = state().overview!.links.filter(needsWork).map((l) => l.id);
    expect(ids).toHaveLength(4);

    await state().openPreview(ids);
    expect(state().preview!.find((c) => c.target === "~/.zshrc")!.backup).toBe("~/.zshrc.old");
    expect(state().overview!.links.filter(needsWork)).toHaveLength(4);

    await state().applyPreview();
    expect(state().preview).toBeNull();
    expect(state().overview!.links.filter(needsWork)).toHaveLength(0);
  });

  it("names the files that failed", async () => {
    await state().load();
    await state().openPreview(["~/.zshrc"]);
    const change = state().preview![0]!;
    vi.spyOn(await getApi(), "apply").mockResolvedValue([{ ...change, problem: "no permission" }]);
    await state().applyPreview();
    expect(state().error).toBe("~/.zshrc: no permission");
  });
});

describe("packages", () => {
  it("installs and refreshes the list", async () => {
    await state().loadPackages();
    await state().install(["fzf"]);
    expect(state().packages!.items.find((p) => p.name === "fzf")!.installed).toBe(true);
    expect(state().output).toContain("fzf");
  });

  it("shows an error and is ready for the next try", async () => {
    vi.spyOn(await getApi(), "installPackages").mockRejectedValue("brew failed");
    await state().install(["zoxide"]);
    expect(state().error).toBe("brew failed");
    expect(state().busy).toBeNull();
  });
});
