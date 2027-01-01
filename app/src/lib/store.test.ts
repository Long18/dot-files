import { beforeEach, describe, expect, it, vi } from "vitest";
import { getApi } from "./api";
import { needsWork, useStore } from "./store";

const state = () => useStore.getState();

beforeEach(() => {
  vi.restoreAllMocks();
  useStore.setState(useStore.getInitialState(), true);
});

describe("the first run", () => {
  it("lists repos while it is still looking, and applies nothing by itself", async () => {
    const early: string[][] = [];
    const stop = useStore.subscribe((s) => s.setup && !s.setup.done && early.push(s.setup.repos));
    await state().scan();
    stop();
    expect(early.some((repos) => repos.length === 1)).toBe(true);
    expect(state().setup).toMatchObject({ done: true, repos: ["~/dot-files", "~/Projects/dotfiles"] });

    await state().useRepo("~/dot-files");
    expect(state().setup).toBeNull();
    expect(state().preview).toHaveLength(4);
    expect(state().overview!.links.filter(needsWork)).toHaveLength(4);
  });

  it("drops what an older search still sends", async () => {
    const api = await getApi();
    let late: Parameters<typeof api.search>[0] = () => {};
    vi.spyOn(api, "search").mockImplementationOnce(async (on) => void (late = on));
    await state().scan();
    vi.spyOn(api, "search").mockResolvedValueOnce();
    await state().scan();
    late({ kind: "found", repo: "~/old" });
    expect(state().setup!.repos).toEqual([]);
  });

  it("stays on the question when creating fails", async () => {
    await state().scan();
    const create = vi.spyOn(await getApi(), "createRepo").mockRejectedValue("disk full");
    await state().createRepo(["~/.zshrc"]);
    expect(create).toHaveBeenCalledWith("~/dotfiles", ["~/.zshrc"]);
    expect(state().error).toBe("disk full");
    expect(state().setup).not.toBeNull();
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
    vi.spyOn(await getApi(), "apply").mockResolvedValue([{ ...change, problem: "~/.zshrc: no permission" }]);
    await state().applyPreview();
    expect(state().error).toBe("~/.zshrc: no permission");
  });
});

describe("a repo that can't be read", () => {
  it("still offers a way out after the message is dismissed", async () => {
    vi.spyOn(await getApi(), "overview").mockRejectedValueOnce("not valid");
    await state().load();
    expect(state().error).toBe("not valid");
    state().dismissError();
    expect(state()).toMatchObject({ overview: null, loadFailed: true, busy: null });
    await state().load();
    expect(state().loadFailed).toBe(false);
  });
});

describe("undo", () => {
  it("brings the earlier file back", async () => {
    await state().load();
    await state().openPreview(["~/.zshrc"]);
    expect(state().preview![0]!.previous).toBe("~/.zshrc.old");
    await state().undo("~/.zshrc");
    expect(state().preview).toBeNull();
    expect(state().overview!.links.find((l) => l.id === "~/.zshrc")!.status).toBe("conflict");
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
