import { beforeEach, describe, expect, it, vi } from "vitest";
import { getApi } from "./api";
import { useUpdates } from "./updates";

const updates = () => useUpdates.getState();

beforeEach(() => {
  vi.restoreAllMocks();
  useUpdates.setState(useUpdates.getInitialState(), true);
});

describe("updates", () => {
  it("offers a new version and reports progress while it installs", async () => {
    const seen: unknown[] = [];
    await updates().check();
    expect(updates().state).toMatchObject({ step: "available", version: "0.2.0" });
    const stop = useUpdates.subscribe((s) => s.state.step === "installing" && seen.push(s.state.progress));
    await updates().install();
    stop();
    expect(seen).toEqual([null, 0.5, 1]);
  });

  it("stays silent about a failed check nobody asked for", async () => {
    vi.spyOn(await getApi(), "checkUpdate").mockRejectedValue(new Error("offline"));
    await updates().check(true);
    expect(updates().state.step).toBe("idle");
    await updates().check();
    expect(updates().state).toEqual({ step: "failed", problem: "offline" });
  });

  it("keeps the offer when installing fails", async () => {
    await updates().check();
    vi.spyOn(await getApi(), "installUpdate").mockRejectedValueOnce(new Error("no space"));
    await updates().install();
    expect(updates().state).toMatchObject({ step: "stuck", version: "0.2.0", problem: "no space" });
    await updates().install();
    expect(updates().state.step).toBe("installing");
  });

  it("does not ask again after Later until someone checks", async () => {
    await updates().check(true);
    updates().postpone();
    await updates().check(true);
    expect(updates().later).toBe(true);
    await updates().check();
    expect(updates().later).toBe(false);
  });
});
