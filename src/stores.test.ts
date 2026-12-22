import { describe, expect, it } from "vitest";
import { tsDomain, tsReady } from "./pages/AddGame";
import { firstSource } from "./pages/Browse";
import type { Game } from "./api";

const nexus = [
  { domain: "valheim", name: "Valheim", mods: 4000 },
  { domain: "lethalcompany", name: "Lethal Company", mods: 900 },
];
const cat = {
  games: nexus,
  installed: [
    { appId: 892970, name: "Valheim", path: "/s/Valheim" },
    { appId: 3241660, name: "R.E.P.O.", path: "/s/REPO" },
    { appId: 1966720, name: "Lethal Company", path: "/s/Lethal Company" },
  ],
};
const ts = [
  { label: "valheim", name: "Valheim", steam: 892970, supported: true },
  { label: "repo", name: "R.E.P.O.", steam: 3241660, supported: true },
  { label: "lethal-company", name: "Lethal Company", steam: 1966720, supported: true },
  { label: "notinstalled", name: "Not Installed", steam: 5, supported: true },
];

describe("Thunderstore games in Add game", () => {
  it("uses Nexus Mods' name for a game on both, and Thunderstore's otherwise", () => {
    expect(tsDomain(ts[0], nexus)).toBe("valheim");
    expect(tsDomain(ts[2], nexus)).toBe("lethalcompany");
    expect(tsDomain(ts[1], nexus)).toBe("repo");
  });

  it("offers installed games that aren't added or already offered from Nexus Mods", () => {
    const games = [{ domain: "valheim", name: "Valheim", source: "steam", steamAppId: 892970 }] as Game[];
    const ready = tsReady(ts, cat, games, ["Lethal Company"]);
    expect(ready.map((x) => x.t.label)).toEqual(["repo"]);
    expect(ready[0].steam?.path).toBe("/s/REPO");
  });
});

describe("which store Browse opens on", () => {
  it("keeps the store picked last time when it still works", () => {
    expect(firstSource("gamebanana", true, false)).toBe("gamebanana");
    expect(firstSource("ts", true, true)).toBe("ts");
  });
  it("falls back when the saved store can't show this game", () => {
    expect(firstSource("ts", true, false)).toBe("nexus");
    expect(firstSource("nexus", false, true)).toBe("ts");
    expect(firstSource(null, false, false)).toBe("gamebanana");
    expect(firstSource("somewhere", true, false)).toBe("nexus");
  });
  it("skips a store this build can't use", () => {
    expect(firstSource("curseforge", true, false, ["curseforge"])).toBe("nexus");
    expect(firstSource("curseforge", false, false, ["curseforge"])).toBe("gamebanana");
    expect(firstSource("curseforge", true, false)).toBe("curseforge");
  });
});
