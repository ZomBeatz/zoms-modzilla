// What the profile check found that stops mods working: how many, in words, and whether the
// person already chose to play with exactly these.

import type { Applied, CheckReport } from "./api";

const BLOCKING = ["notDownloaded", "notInProfile", "switchedOff"];
const blockingNeeds = (r: CheckReport) => (r.needs ?? []).filter((n) => BLOCKING.includes(n.kind));
const found = (r: CheckReport) => (r.findings ?? []).filter((f) => f.tone === "problem");
const logIssues = (r: CheckReport) => (r.gameLog && !r.gameLog.beforeChange ? r.gameLog.issues : []);

export function problemCount(r: CheckReport) {
  return r.plugins.length + (r.launchFix ? 1 : 0) + (r.loadersMissing?.length ?? 0) + (r.misplaced?.length ?? 0) + found(r).length + logIssues(r).length + blockingNeeds(r).length;
}

/** One line for each problem `problemCount` counts. */
export function problemLines(r: CheckReport): string[] {
  const state: Record<string, string> = { notDownloaded: "isn't downloaded", notInProfile: "isn't in this profile", switchedOff: "is switched off" };
  return [
    ...blockingNeeds(r).map((n) => `${n.name} ${state[n.kind]}, and ${n.neededBy[0] ?? "a mod"}${n.neededBy.length > 1 ? ` and ${n.neededBy.length - 1} more need` : " needs"} it.`),
    ...r.plugins.map((p) => (p.kind === "missing" ? `${p.plugin} needs ${p.master}, which isn't here.` : `${p.plugin} loads before ${p.master}, which it needs.`)),
    ...(r.launchFix ? [`Steam's launch options don't let ${r.launchFix.missing.map((d) => `${d}.dll`).join(", ")} run, so mods that need ${r.launchFix.missing.length === 1 ? "it" : "them"} won't load.`] : []),
    ...(r.loadersMissing ?? []).map((l) => `${l.loader} is missing, and ${l.mods[0] ?? "a mod"}${l.mods.length > 1 ? ` and ${l.mods.length - 1} more need` : " needs"} it.`),
    ...(r.misplaced ?? []).map((m) => `${m.modName}'s files sit a folder too deep, so the game won't find them.`),
    ...found(r).map((f) => [f.modName, f.text].filter(Boolean).join(" ")),
    ...logIssues(r).map((i) => `${i.modName} had a problem last time: ${i.detail}`),
  ];
}

/** What to say when files didn't get into the game. */
export function failedWords(a: Applied) {
  const f = a.failed ?? [];
  return `${f.length === 1 ? "1 file" : `${f.length} files`} didn't get into the game, like ${f[0]?.file} from ${f[0]?.modName}. Check that its drive has room and isn't read-only, then put the mods in again.`;
}

const KEY = "zoms-modzilla:played-with";
/** The same problems give the same mark, whatever order the check lists them in. */
export const problemMark = (r: CheckReport) => problemLines(r).sort().join("|");
function kept(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, string>;
  } catch {
    return {};
  }
}
/** "Don't ask again about these": until the profile's problems change. */
export const accepted = (profile: string, r: CheckReport) => kept()[profile] === problemMark(r);
export function accept(profile: string, r: CheckReport) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...kept(), [profile]: problemMark(r) }));
  } catch {
    /* no storage: asked again next time */
  }
}
