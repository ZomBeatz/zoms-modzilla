import { describe, expect, it } from "vitest";
import { score } from "./Palette";
import { findSettings, SECTIONS, SETTING_IDS, SETTINGS } from "./settingsindex";

const sources = Object.values(import.meta.glob("./{UpdateBanner,pages/*,pages/settings/*}.tsx", { query: "?raw", import: "default", eager: true }) as Record<string, string>).join("\n");

describe("settings", () => {
  it("has every listed setting on the page, so a search result always leads somewhere", () => {
    // The stores' keys take their id from the store.
    const byStore = ["modio", "curseforge"];
    const missing = SETTING_IDS.filter((id) => !byStore.includes(id) && !sources.includes(`id="${id}"`) && !sources.includes(`id="set-${id}"`) && !sources.includes(`"${id}"}`));
    expect(missing).toEqual([]);
  });
  it("puts something in every section", () => {
    for (const s of SECTIONS) expect(SETTING_IDS.some((id) => SETTINGS[id].section === s.id), s.id).toBe(true);
  });
  it("finds settings by name and by the words people use", () => {
    const first = (q: string) => findSettings(q, true)[0];
    expect(first("speed")).toBe("speed");
    expect(first("check for updates")).toBe("updates");
    expect(first("dark mode")).toBe("theme");
    expect(first("api key")).toBe("nexus");
    expect(first("nxm")).toBe("links");
    expect(first("hard link")).toBe("games");
    expect(first("uninstall")).toBe("leave");
    expect(first("nsfw")).toBe("adult");
    expect(first("autostart")).toBe("startup");
    expect(first("  LOGS ")).toBe("logs");
  });
  it("matches the start of words only, and every word typed", () => {
    expect(findSettings("ai", true)[0]).toBe("ai");
    expect(findSettings("ai", true)).not.toContain("retry");
    expect(findSettings("speed zebra", true)).toEqual([]);
    expect(findSettings("  ", true)).toEqual([]);
  });
  it("is found by other words in Ctrl+K too", () => {
    expect(score("dark mode", "Theme", "dark mode light mode")).toBeGreaterThan(0);
    expect(score("dark mode", "Theme", "colors")).toBe(-1);
    expect(score("theme", "Theme", "")).toBeGreaterThan(score("dark", "Theme", "dark"));
  });
  it("leaves the app's own settings out of the browser demo", () => {
    expect(findSettings("backup", false)).not.toContain("backup");
    expect(findSettings("backup", true)[0]).toBe("backup");
  });
});
