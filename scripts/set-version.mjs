// The app's version, in every file that has it, so they can't drift apart.
//   node scripts/set-version.mjs 0.0.5          sets it everywhere
//   node scripts/set-version.mjs --check        fails when the files don't all agree
//   node scripts/set-version.mjs --check v0.0.5 fails unless they all say 0.0.5 (the release build)
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const VERSION = /^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$/;

/** Each file, and what comes right before the version in it. */
const PLACES = [
  ["package.json", /^(\s*"version": ")([^"]+)/m],
  ["package-lock.json", /^(\s*"version": ")([^"]+)/m],
  ["package-lock.json", /("packages": \{\s*"": \{\s*"name": "[^"]+",\s*"version": ")([^"]+)/],
  ["src-tauri/tauri.conf.json", /^(\s*"version": ")([^"]+)/m],
  ["src-tauri/Cargo.toml", /(\[package\]\nname = "zoms-modzilla"\nversion = ")([^"]+)/],
  ["src-tauri/Cargo.lock", /(name = "zoms-modzilla"\nversion = ")([^"]+)/],
  ["packaging/decky/package.json", /^(\s*"version": ")([^"]+)/m],
  ["packaging/decky/package-lock.json", /^(\s*"version": ")([^"]+)/m],
  ["packaging/decky/package-lock.json", /("packages": \{\s*"": \{\s*"name": "[^"]+",\s*"version": ")([^"]+)/],
];

const read = (file) => readFileSync(join(root, file), "utf8");
function found([file, place]) {
  const m = read(file).match(place);
  if (!m) throw new Error(`Couldn't find the version in ${file}.`);
  return m[2];
}

const args = process.argv.slice(2);
if (args[0] === "--check") {
  const want = (args[1] ?? found(PLACES[0])).replace(/^v/, "");
  const wrong = PLACES.map((p) => [p[0], found(p)]).filter(([, v]) => v !== want);
  for (const [file, v] of wrong) console.error(`${file} says ${v}, not ${want}.`);
  if (args[1] && !read("CHANGELOG.md").split("\n").includes(`## ${want}`)) {
    console.error(`CHANGELOG.md has no "## ${want}" section.`);
    process.exitCode = 1;
  }
  if (wrong.length) process.exitCode = 1;
  if (!process.exitCode) console.log(`Every file says ${want}.`);
} else {
  const v = (args[0] ?? "").replace(/^v/, "");
  if (!VERSION.test(v)) {
    console.error("Give a version, like: node scripts/set-version.mjs 0.0.5");
    process.exit(1);
  }
  PLACES.forEach(found); // all there before any is written
  for (const [file, place] of PLACES) writeFileSync(join(root, file), read(file).replace(place, (_, before) => before + v));
  console.log(`Set ${v} in ${new Set(PLACES.map(([f]) => f)).size} files. Next: its section in CHANGELOG.md.`);
}
