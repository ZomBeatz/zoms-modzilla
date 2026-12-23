import { describe, expect, it } from "vitest";
import type { CheckReport } from "./api";
import { problemCount, problemLines, problemMark } from "./problems";

const base: CheckReport = { conflicts: [], plugins: [], loadOrder: [], missing: [], installers: [], files: 0, at: 0, needs: [], compat: [], requirementsChecked: true };

describe("problems", () => {
  it("counts only what stops mods working, with a line for each", () => {
    const r: CheckReport = {
      ...base,
      needs: [
        { name: "Core", modId: 1, kind: "switchedOff", neededBy: ["A", "B"] },
        { name: "Extra", modId: 2, kind: "optional", neededBy: ["A"] },
      ],
      plugins: [{ plugin: "a.esp", modName: "A", master: "b.esm", kind: "order" }],
      launchFix: { missing: ["winmm"], current: "", suggested: "" },
      loadersMissing: [{ loader: "SKSE", mods: ["A"] }],
      misplaced: [{ modId: 3, modName: "Deep", extra: "x", lands: "", should: "" }],
      gameLog: { at: 1, issues: [{ modId: 4, modName: "D", kind: "scripts", detail: "Bad." }] },
      findings: [
        { key: "gone:5", tone: "problem", modId: 5, modName: "E", text: "has no files.", detail: "", actions: [] },
        { key: "plugin-near", tone: "warning", text: "Close to the limit.", detail: "", actions: [] },
      ],
    };
    expect(problemCount(r)).toBe(7);
    expect(problemLines(r)).toHaveLength(7);
    expect(problemLines(r)).toContain("E has no files.");
    expect(problemLines(r)[0]).toBe("Core is switched off, and A and 1 more need it.");
  });
  it("leaves out what the log said before the profile changed", () => {
    const r: CheckReport = { ...base, gameLog: { at: 1, beforeChange: true, issues: [{ modId: 4, modName: "D", kind: "scripts", detail: "Bad." }] } };
    expect(problemCount(r)).toBe(0);
    expect(problemLines(r)).toHaveLength(0);
  });
  it("marks the same problems the same in any order", () => {
    const a = { name: "A", modId: 1, kind: "switchedOff" as const, neededBy: ["X"] };
    const b = { name: "B", modId: 2, kind: "switchedOff" as const, neededBy: ["X"] };
    expect(problemMark({ ...base, needs: [a, b] })).toBe(problemMark({ ...base, needs: [b, a] }));
  });
});
