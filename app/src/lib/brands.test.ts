import { describe, expect, it } from "vitest";
import { brand, systemIcon } from "./brands";
import type { System } from "./types";

describe("icons", () => {
  it("match what a config is about", () => {
    expect(brand("Unity C# rules", "file")).toBe("unity");
    expect(brand("Claude Code settings", "file")).toBe("claude");
    expect(brand("zsh-autosuggestions", "terminal")).toBe("zsh");
    expect(brand("github-cli", "terminal")).toBe("terminal");
  });

  it("follow the system, and Linux when the distribution has none", () => {
    const system = (os: System["os"], distro: string | null) => systemIcon({ os, distro } as System);
    expect(system("windows", null)).toBe("windows");
    expect(system("linux", "arch")).toBe("arch");
    expect(system("linux", "void")).toBe("linux");
  });
});
