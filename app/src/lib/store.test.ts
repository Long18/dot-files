import { beforeEach, describe, expect, it, vi } from "vitest";
import { getApi } from "./api";
import { needsWork, useStore } from "./store";

const state = () => useStore.getState();

beforeEach(() => {
  vi.restoreAllMocks();
  useStore.setState(useStore.getInitialState(), true);
});

describe("the first run", () => {
  it("opens the repo that was found and shows its changes, without applying them", async () => {
    await state().scan();
    await state().useRepo(state().found!.repos[0]!);
    expect(state().found).toBeNull();
    expect(state().preview).toHaveLength(4);
    expect(state().overview!.links.filter(needsWork)).toHaveLength(4);
  });

  it("stays on the question when creating fails", async () => {
    await state().scan();
    const create = vi.spyOn(await getApi(), "createRepo").mockRejectedValue("disk full");
    await state().createRepo(["~/.zshrc"]);
    expect(create).toHaveBeenCalledWith("~/dotfiles", ["~/.zshrc"]);
    expect(state().error).toBe("disk full");
    expect(state().found).not.toBeNull();
  });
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
