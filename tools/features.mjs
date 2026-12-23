// The table of docs/specs/README.md, made from what each app says it has.
//
// Each repository has a `features.json` at its root: for every spec, whether
// its app has it and since which version. This one's also lists the specs,
// and speaks for the Linux app and for `daftar-cli`. The other two are kept
// here as copies in docs/specs/features/, so the table and CI need no network
// and a commit elsewhere never breaks this repository.
//
//   node tools/features.mjs table [--check]        writes the table, or fails when it is not the one the files give
//   node tools/features.mjs refresh                copies the other apps' files here, then writes the table
//   node tools/features.mjs stale                  warns when a copy is not what the app has on main; never fails
//   node tools/features.mjs check [<repository>]   checks a repository's own file against its code, tags and version
//   node tools/features.mjs stamp <repository> <version>   gives what waits for a release that version
//
// The other repositories run this same file, from a checkout beside theirs or
// downloaded in CI: node alone, with no package.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HOME = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const FILE = "features.json";
const README = "docs/specs/README.md";
const BEGIN = "<!-- features: made by `just features`, never by hand -->";
const END = "<!-- /features -->";

/** The columns, in the table's order. `key` is the platform's name in commands.json. */
const APPS = {
  mac: { name: "macOS", repository: "daftar-mac", key: "mac", commands: "Sources/DaftarUI/Resources/commands.json" },
  linux: { name: "Linux", repository: "daftar-linux", key: "linux", commands: "docs/specs/commands.json" },
  android: { name: "Android", repository: "daftar-android", key: "android", commands: "core/obsidian/src/main/resources/commands.json" },
  cli: { name: "`daftar-cli`", repository: "daftar-linux" },
};
const SIBLINGS = ["mac", "android"];

/** Each state, and the fields it must have; any other field but `note` and `parts` is refused. */
const STATES = {
  released: ["version", "evidence"],
  unreleased: ["evidence"],
  partial: ["version", "lacks", "evidence"],
  missing: [],
  "not planned": [],
};

const inActions = process.env.GITHUB_ACTIONS === "true";
let errors = 0;
function say(kind, text) {
  if (kind === "error") errors += 1;
  console.error(inActions ? `::${kind} file=${FILE}::${text}` : `${kind}: ${text}`);
}

const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const written = (value) => `${JSON.stringify(value, null, 2)}\n`;
const specs = () => read(join(HOME, FILE)).specs;
const snapshot = (app) => join(HOME, "docs/specs/features", `${app}.json`);

const VERSION = /^\d+\.\d+\.\d+$/;
function newer(a, b) {
  const [x, y] = [a, b].map((version) => version.split(".").map(Number));
  const at = x.findIndex((part, index) => part !== y[index]);
  return at >= 0 && x[at] > y[at];
}

/** What is wrong with the shape of one app's entry for a spec. */
function shapeProblems(entry) {
  const needs = STATES[entry?.state];
  if (!needs) return [`unknown state ${JSON.stringify(entry?.state)}: ${Object.keys(STATES).join(", ")}`];
  const problems = needs.filter((field) => !(field in entry)).map((field) => `"${entry.state}" needs "${field}"`);
  for (const field of Object.keys(entry)) {
    if (!["state", "note", "parts", ...needs].includes(field)) problems.push(`"${field}" has no place in "${entry.state}"`);
  }
  if ("version" in entry && !(VERSION.test(entry.version) || (entry.state === "partial" && entry.version === null))) {
    problems.push(`version ${JSON.stringify(entry.version)} is not X.Y.Z`);
  }
  for (const field of ["note", "lacks"]) {
    if (field in entry && (typeof entry[field] !== "string" || !entry[field].trim() || /[|\n]/.test(entry[field]))) {
      problems.push(`"${field}" is a short text on one line, with no "|"`);
    }
  }
  if ("evidence" in entry && !(Array.isArray(entry.evidence) && entry.evidence.length && entry.evidence.every((e) => typeof e === "string"))) {
    problems.push(`"evidence" is a list of "path" or "path#text"`);
  }
  if ("parts" in entry && !Array.isArray(entry.parts)) return [...problems, `"parts" is a list`];
  for (const part of entry.parts ?? []) {
    if (typeof part?.what !== "string" || /[|\n]/.test(part.what)) problems.push(`a part needs "what", on one line and with no "|"`);
    if (part?.version !== null && !VERSION.test(part?.version)) problems.push(`the version of a part is X.Y.Z, or null until its release`);
  }
  return problems;
}

/** Every entry of a file as [app, spec, entry], with its shape checked. */
function entriesOf(file, apps, known, from) {
  const found = Object.keys(file.features ?? {});
  if (found.join() !== apps.join()) say("error", `${from}: "features" is for ${apps.join(", ")}, not ${found.join(", ") || "nothing"}`);
  const entries = [];
  for (const app of found.filter((name) => apps.includes(name))) {
    for (const [spec, entry] of Object.entries(file.features[app])) {
      if (!Object.hasOwn(known, spec)) say("error", `${from}: ${app}: no spec is named "${spec}"`);
      const problems = shapeProblems(entry);
      for (const problem of problems) say("error", `${from}: ${app}: ${spec}: ${problem}`);
      if (!problems.length) entries.push([app, spec, entry]);
    }
  }
  return entries;
}

/** A git command's output, or null when it fails: no repository, no such tag, no match. */
function git(repository, ...args) {
  try {
    return execFileSync("git", ["-C", repository, ...args], { encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] });
  } catch {
    return null;
  }
}

function currentVersion(repository) {
  const gradle = join(repository, "app/build.gradle.kts");
  if (existsSync(gradle)) return readFileSync(gradle, "utf8").match(/versionName = "([^"]+)"/)[1];
  return readFileSync(join(repository, "VERSION"), "utf8").trim();
}

const appsOf = (file) => Object.keys(APPS).filter((app) => Object.hasOwn(file.features ?? {}, app));
const waiting = (entry) => entry.state === "unreleased" || entry.version === null || (entry.parts ?? []).some((part) => part.version === null);

/** Whether [tag] has [evidence]: its text anywhere in the tag's code, since a file moves. */
function heldBy(repository, tag, evidence) {
  const [path, text] = evidence.split(/#(.*)/s);
  const answer = text ? git(repository, "grep", "-qF", "-e", text, tag, "--", ".", ":!docs", ":!*.md", `:!${FILE}`) : git(repository, "cat-file", "-e", `${tag}:${path}`);
  return answer !== null;
}

/** A repository's own file: its shape, its versions, its evidence, and the command table's word. */
function check(repository) {
  const file = read(join(repository, FILE));
  const known = specs();
  const apps = appsOf(file);
  const mine = apps.includes("linux") ? ["linux", "cli"] : apps.slice(0, 1);
  const entries = entriesOf(file, mine, known, FILE);
  const current = currentVersion(repository);
  const tags = new Set((git(repository, "tag", "--list", "v*") ?? "").split("\n").filter(Boolean));
  if (!tags.size) say("notice", "no tags here, so versions are held only to the current one");

  if (file.specs) {
    const notes = readdirSync(join(repository, "docs/specs")).filter((name) => name.endsWith(".md") && name !== "README.md");
    for (const name of notes) if (!Object.hasOwn(known, basename(name, ".md"))) say("error", `docs/specs/${name} is not in "specs"`);
    for (const name of Object.keys(known)) if (!notes.includes(`${name}.md`)) say("error", `"specs" has ${name}, and docs/specs/${name}.md is not there`);
  }
  for (const app of mine) {
    const absent = Object.keys(known).filter((spec) => !Object.hasOwn(file.features[app] ?? {}, spec));
    // A new spec is written here first, so elsewhere its absence is only said.
    if (absent.length) say(file.specs ? "error" : "warning", `${app} says nothing of ${absent.join(", ")}`);
  }

  const shipped = tags.has(`v${current}`) ? git(repository, "show", `v${current}:${FILE}`) : null;
  const atTag = shipped && JSON.parse(shipped).features;
  for (const [app, spec, entry] of entries) {
    const where = `${app}: ${spec}`;
    for (const version of [entry.version, ...(entry.parts ?? []).map((part) => part.version)].filter(Boolean)) {
      if (newer(version, current)) say("error", `${where}: ${version} is newer than this repository's ${current}`);
      else if (tags.size && version !== current && !tags.has(`v${version}`)) say("error", `${where}: there is no tag v${version}`);
    }
    const old = atTag?.[app]?.[spec];
    if (waiting(entry) && old && JSON.stringify(old) === JSON.stringify(entry)) {
      say("error", `${where}: still waits for a release, and v${current} has it: run \`stamp . ${current}\``);
    }
    for (const evidence of entry.evidence ?? []) {
      const [path, text] = evidence.split(/#(.*)/s);
      if (!existsSync(join(repository, path))) say("error", `${where}: its evidence ${path} is not there`);
      else if (text && !readFileSync(join(repository, path), "utf8").includes(text)) say("error", `${where}: ${path} has no "${text}"`);
    }
    // The evidence was in the tagged code too, else the version is wrong: the
    // first in the entry's own version, the others in one of its parts'.
    const versions = [entry.version, ...(entry.parts ?? []).map((part) => part.version)];
    for (const [index, evidence] of (entry.evidence ?? []).entries()) {
      const from = index ? versions : versions.slice(0, 1);
      if (from.some((version) => !version || !tags.has(`v${version}`) || heldBy(repository, `v${version}`, evidence))) continue;
      say("warning", `${where}: v${from.join(" and v")} has no ${evidence}: a wrong version, or evidence that was renamed since`);
    }
  }
  commandProblems(repository, entries, known);
  if (!errors) console.log(`${FILE}: ${entries.length} entries, at ${current}`);
}

/** The command table is held to the app's code by each app's tests, so an entry may not say otherwise. */
function commandProblems(repository, entries, known) {
  for (const [app, spec, entry] of entries) {
    const id = known[spec]?.command;
    if (!id || !APPS[app].key) continue;
    const row = read(join(repository, APPS[app].commands)).commands.find((command) => command.id === id);
    if (!row) {
      say("error", `${spec}: commands.json has no ${id}`);
      continue;
    }
    const later = (row.later ?? []).includes(APPS[app].key);
    const offered = row[APPS[app].key] != null && !later;
    if (later && entry.state === "released") say("error", `${app}: ${spec}: released, and commands.json has ${id} as "later"`);
    if (offered && ["missing", "not planned"].includes(entry.state)) say("error", `${app}: ${spec}: ${entry.state}, and commands.json has ${id}`);
  }
}

const release = (version) => version ?? "next release";
function cell(entry) {
  if (!entry) return "not declared";
  if (entry.state === "partial") return `${release(entry.version)}, in part`;
  return { released: entry.version, unreleased: release(null), missing: "not yet", "not planned": "–" }[entry.state];
}
function remark(entry) {
  const parts = (entry?.parts ?? []).map((part) => part.version ? `${part.what} since ${part.version}` : `${part.what} in the next release`);
  return [entry?.note, entry?.lacks && `not yet: ${entry.lacks}`, ...parts].filter(Boolean).join("; ");
}

/** The README with its table made again. */
function table() {
  const known = specs();
  const features = {};
  const take = (path, apps, from) => {
    const file = read(path);
    entriesOf(file, apps, known, from);
    Object.assign(features, file.features);
  };
  take(join(HOME, FILE), ["linux", "cli"], FILE);
  for (const app of SIBLINGS) take(snapshot(app), [app], `docs/specs/features/${app}.json`);
  if (errors) process.exit(1);

  const apps = Object.keys(APPS);
  const rows = Object.entries(known).map(([spec, { title }]) => {
    const notes = apps.map((app) => [APPS[app].name, remark(features[app][spec])]).filter(([, text]) => text);
    const cells = [`[${title}](${spec}.md)`, ...apps.map((app) => cell(features[app][spec])), notes.map(([name, text]) => `${name}: ${text}.`).join(" ")];
    return `| ${cells.join(" | ").trimEnd()} |`;
  });
  const head = ["Spec", ...apps.map((app) => APPS[app].name), "Notes"];
  const made = [`| ${head.join(" | ")} |`, `|${" --- |".repeat(head.length)}`, ...rows].join("\n");

  const text = readFileSync(join(HOME, README), "utf8");
  const [start, end] = [text.indexOf(BEGIN), text.indexOf(END)];
  if (start < 0 || end < start) throw new Error(`${README} has lost its markers, ${BEGIN} and ${END}`);
  return { text, made: `${text.slice(0, start + BEGIN.length)}\n\n${made}\n\n${text.slice(end)}` };
}

function writeTable() {
  const { text, made } = table();
  if (text !== made) writeFileSync(join(HOME, README), made);
  console.log(`${README}: ${text === made ? "no change" : "written"}`);
}

async function onMain(app) {
  const url = `https://raw.githubusercontent.com/elcuaderno/${APPS[app].repository}/main/${FILE}`;
  const answer = await fetch(url, { signal: AbortSignal.timeout(20_000) });
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
  return answer.text();
}

/** The checkout beside this one, or the one that DAFTAR_MAC or DAFTAR_ANDROID names (a worktree); else GitHub's main. */
async function refresh() {
  for (const app of SIBLINGS) {
    const named = process.env[`DAFTAR_${app.toUpperCase()}`];
    const beside = join(named ? resolve(named) : join(HOME, "..", APPS[app].repository), FILE);
    if (named && !existsSync(beside)) throw new Error(`${beside} is not there`);
    const local = existsSync(beside);
    writeFileSync(snapshot(app), local ? readFileSync(beside, "utf8") : await onMain(app));
    console.log(`${app}: from ${local ? beside : "GitHub's main"}`);
  }
  writeTable();
}

/** For CI: another repository's commit is news here, not a failure. */
async function stale() {
  for (const app of SIBLINGS) {
    try {
      const same = (await onMain(app)) === readFileSync(snapshot(app), "utf8");
      if (same) console.log(`${app}: the copy is main's`);
      else say("warning", `${APPS[app].repository}'s ${FILE} on main is not the copy here: run \`just features-refresh\``);
    } catch (error) {
      say("warning", `${app}: not compared: ${error.message}`);
    }
  }
}

function stamp(repository, version) {
  if (!VERSION.test(version ?? "")) throw new Error(`stamp <repository> <version>: "${version}" is not X.Y.Z`);
  const path = join(repository, FILE);
  const file = read(path);
  let count = 0;
  for (const app of appsOf(file)) {
    for (const [spec, entry] of Object.entries(file.features[app])) {
      if (!waiting(entry)) continue;
      count += 1;
      console.log(`${app}: ${spec}: ${version}`);
      if (entry.version === null) entry.version = version;
      for (const part of entry.parts ?? []) part.version ??= version;
      if (entry.state === "unreleased") {
        const { state: _, ...rest } = entry;
        file.features[app][spec] = { state: "released", version, ...rest };
      }
    }
  }
  if (count) writeFileSync(path, written(file));
  else console.log("nothing waits for a release");
  if (file.specs) writeTable();
}

const [command, ...args] = process.argv.slice(2);
if (command === "table" && args[0] === "--check") {
  const { text, made } = table();
  if (text !== made) {
    say("error", `${README}: the table is not the one the files give: change ${FILE}, never the table, and run \`just features\``);
    const [is, should] = [text.split("\n"), made.split("\n")];
    for (const line of is.filter((l) => !should.includes(l))) console.error(`- ${line}`);
    for (const line of should.filter((l) => !is.includes(l))) console.error(`+ ${line}`);
  }
} else if (command === "table") writeTable();
else if (command === "refresh") await refresh();
else if (command === "stale") await stale();
else if (command === "check") check(resolve(args[0] ?? HOME));
else if (command === "stamp") stamp(resolve(args[0] ?? HOME), args[1]);
else {
  console.error("table [--check] | refresh | stale | check [<repository>] | stamp <repository> <version>");
  process.exit(2);
}
if (errors) process.exitCode = 1;
