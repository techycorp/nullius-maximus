#!/usr/bin/env node
// The type-level negative cases (the archive's ts-wrapper plan,
// "Negative cases"): ts/negative/cf_*.ts compiled together as one `tsc`
// program against the package's types. Each case file must carry exactly
// one error, at its `expect-at` line and column, with its `expect-code`,
// and its `expect-text` in the error's message or its chain; an error in
// any other file (ts/negative/support.ts, the sources) fails the check.
// Every problem is reported, then the check exits 1 if there was any.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "bindings", "node");
const dir = "ts/negative";

const tsc = spawnSync(join(root, "node_modules/.bin/tsc"), ["-p", `${dir}/tsconfig.json`, "--pretty", "false"], {
  cwd: root,
  encoding: "utf8",
});
if (tsc.error) throw tsc.error;

/** Each diagnostic: its file, line, column, code, and message with its chain. */
const diagnostics = [];
for (const line of tsc.stdout.split("\n")) {
  const m = /^(\S+)\((\d+),(\d+)\): error (TS\d+): (.*)$/.exec(line);
  if (m) diagnostics.push({ file: m[1], at: `${m[2]}:${m[3]}`, code: m[4], text: m[5] });
  else if (line.trim() !== "" && diagnostics.length > 0) diagnostics.at(-1).text += `\n${line.trim()}`;
  else if (line.trim() !== "") diagnostics.push({ file: "(tsc)", at: "", code: "", text: line });
}

const header = (text, key) => new RegExp(`^// ${key}: (.*)$`, "m").exec(text)?.[1];
const cases = readdirSync(join(root, dir))
  .filter((f) => /^cf_.*\.ts$/.test(f))
  .sort();

const problems = [];
if (cases.length === 0) problems.push("no case in ts/negative");
for (const file of cases) {
  const path = `${dir}/${file}`;
  const source = readFileSync(join(root, path), "utf8");
  const [at, code, text] = ["expect-at", "expect-code", "expect-text"].map((k) => header(source, k));
  if (!at || !code || !text) {
    problems.push(`${file}: no expect-at, expect-code or expect-text`);
    continue;
  }
  const mine = diagnostics.filter((d) => d.file === path);
  if (mine.length !== 1) {
    problems.push(`${file}: ${mine.length === 0 ? "no error" : `${mine.length} errors, wanted 1`}`);
    continue;
  }
  const [d] = mine;
  if (d.at !== at) problems.push(`${file}: the error is at ${d.at}, not ${at}: ${d.text}`);
  if (d.code !== code) problems.push(`${file}: ${d.code}, not ${code}: ${d.text}`);
  if (!d.text.includes(text)) problems.push(`${file}: lacks "${text}": ${d.text}`);
}
const others = diagnostics.filter((d) => !cases.some((f) => d.file === `${dir}/${f}`));
for (const d of others) problems.push(`an error outside the cases: ${d.file}(${d.at}) ${d.code}: ${d.text}`);

if (problems.length > 0) {
  for (const p of problems) console.error(`ts-negative: ${p}`);
  process.exit(1);
}
console.log(`ts-negative: ${cases.length} type-level cases, each refused as expected`);
