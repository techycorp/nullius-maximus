#!/usr/bin/env node
// The TypeScript red corpus (the archive's ts-wrapper plan, T8), the
// counterpart of scripts/negative-check's red.rs run: each test a
// ts/red/*.test.ts file names in an `expect:` line runs alone, in a child
// vitest on ts/red's own project, and must be the one test that ran, fail,
// and print every `expect:` line it names and none of its `never:` lines;
// each `green:` test, run alone, must pass. The text searched is the
// report alone, never the test's source: the test's failure messages (JSON
// reporter: the red text and its error's stack) and the lines of the
// child's output that start with "nmax: " (run names, notes, the timeout
// hint, on stderr). vitest's code frames, which quote the test file, are
// left out. Children run in parallel, one worker each, each killed after
// 60 s (a hang catch only). One more child collects the whole corpus (a run
// whose `-t` matches no test, so each is reported skipped): every claim it
// lists must be named by some `expect:` or `green:` line. Every problem is
// reported, then the check exits 1 if there was any.
import { spawn } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "bindings", "node");
const dir = process.argv[2] ?? "ts/red";
const vitest = join(root, "node_modules/vitest/vitest.mjs");
const CHILD_TIMEOUT_MS = 60_000;

/**
 * Each named test's file, `expect:` and `never:` lines, and whether it is
 * the green control; and the malformed lines: an `expect:` or `never:`
 * with no ` | <text>`, a `green:` with one.
 */
const corpus = () => {
  const tests = new Map();
  const malformed = [];
  const files = readdirSync(join(root, dir))
    .filter((f) => f.endsWith(".test.ts"))
    .sort();
  for (const file of files) {
    for (const [i, line] of readFileSync(join(root, dir, file), "utf8").split("\n").entries()) {
      const m = /^\/\/ (expect|never|green): (.*?)(?: \| (.*))?$/.exec(line);
      if (!m) continue;
      const [, kind, name, text] = m;
      if ((kind === "green") !== (text === undefined) || text === "") {
        malformed.push(`${file}:${i + 1}: ${kind === "green" ? "a green: line takes no text" : `${kind === "expect" ? "an" : "a"} ${kind}: line needs " | <text>"`}: ${line}`);
        continue;
      }
      const t = tests.get(name) ?? { name, file, expects: [], nevers: [], green: false };
      if (t.file !== file) throw new Error(`ts-red: ${name} is named in ${t.file} and ${file}`);
      if (kind === "green") t.green = true;
      else (kind === "expect" ? t.expects : t.nevers).push(text);
      tests.set(name, t);
    }
  }
  return { tests: [...tests.values()], malformed };
};

/** The environment a child gets: ours without vitest's variables, `NMAX_REAL` (the project sets it) or colour. */
const childEnv = () => ({
  ...Object.fromEntries(
    Object.entries(process.env).filter(([k]) => !k.startsWith("VITEST") && !["NODE_ENV", "NMAX_REAL", "FORCE_COLOR"].includes(k)),
  ),
  VITEST_MAX_WORKERS: "1",
  NO_COLOR: "1",
});

/** `<claim> > <test>` as vitest's `-t` pattern, anchored (vitest 5.1.0 matches `-t` against the " > "-joined name). */
const pattern = (name) => `^${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}$`;

/** A child vitest on the corpus given `filter`: the exit code, the output, and each test's result (with its file's name) from vitest's JSON report. */
const runVitest = (filter) =>
  new Promise((resolve) => {
    const tmp = mkdtempSync(join(tmpdir(), "nmax-red-"));
    const report = join(tmp, "report.json");
    const args = [vitest, "run", "--config", `${dir}/vitest.config.ts`, "--reporter=default", "--reporter=json", `--outputFile.json=${report}`, ...filter];
    const child = spawn(process.execPath, args, { cwd: root, env: childEnv() });
    let hung = false;
    const timer = setTimeout(() => {
      hung = true;
      child.kill("SIGKILL");
    }, CHILD_TIMEOUT_MS);
    let output = "";
    child.stdout.on("data", (d) => (output += d));
    child.stderr.on("data", (d) => (output += d));
    child.on("close", (code) => {
      clearTimeout(timer);
      let results;
      try {
        results = JSON.parse(readFileSync(report, "utf8")).testResults.flatMap((f) => f.assertionResults.map((r) => ({ ...r, file: basename(f.name) })));
      } catch {
        results = undefined;
      }
      rmSync(tmp, { recursive: true, force: true });
      resolve({ code, output, results, hung });
    });
  });

/** Runs `t` alone. */
const runAlone = (t) => runVitest(["-t", pattern(t.name), t.file]);

const TIER = / > nmax_(?:fast|real)$/;

/**
 * Each claim the whole corpus's collection lists that no line names, or why
 * the collection gave no list (a collection that lists no claim would leave
 * every claim unchecked, silently).
 */
const unchecked = async (tests) => {
  const { code, output, results, hung } = await runVitest(["-t", "^$"]);
  if (hung) return [`${dir}: collecting still running after ${CHILD_TIMEOUT_MS / 1000} s, killed`];
  if (code !== 0 || results === undefined) return [`${dir}: collecting exited ${code}:\n${output}`];
  const claims = new Set(results.filter((r) => TIER.test(` > ${r.title}`)).map((r) => `${r.file}: ${r.ancestorTitles.join(" > ")}`));
  if (claims.size === 0) return [`${dir}: vitest's collection lists no claim (no <claim> > nmax_fast or nmax_real test)`];
  const checked = new Set(tests.map((t) => `${t.file}: ${t.name.replace(TIER, "")}`));
  return [...claims].filter((k) => !checked.has(k)).map((k) => `${k}: a claim no expect: or green: line checks`);
};

/** The problems with `t`'s run, none when it failed (or, green, passed) as its lines say. */
const judge = (t, { code, output, results, hung }) => {
  if (hung) return [`${t.name}: still running after ${CHILD_TIMEOUT_MS / 1000} s, killed`];
  if (results === undefined) return [`${t.name}: no JSON report (vitest exited ${code})`];
  const ran = results.filter((r) => r.status === "passed" || r.status === "failed");
  // The JSON reporter's fullName joins the names with spaces.
  const full = t.name.split(" > ").join(" ");
  if (ran.length !== 1 || ran[0].fullName !== full)
    return [`${t.name}: ${ran.length} tests ran (${ran.map((r) => r.fullName).join(", ")}), wanted it alone`];
  const want = t.green ? "passed" : "failed";
  if (ran[0].status !== want) return [`${t.name}: ${ran[0].status}, wanted ${want}`];
  if (t.green !== (code === 0)) return [`${t.name}: vitest exited ${code}`];
  const said = output.split("\n").filter((line) => line.startsWith("nmax: "));
  const text = [...ran[0].failureMessages, ...said].join("\n");
  return [
    ...t.expects.filter((line) => !text.includes(line)).map((line) => `${t.name}: lacks "${line}"`),
    ...t.nevers.filter((line) => text.includes(line)).map((line) => `${t.name}: says "${line}"`),
  ];
};

/** Runs every test, at most `width` at once, in the corpus's order. */
const runAll = async (tests, width) => {
  const results = new Array(tests.length);
  let next = 0;
  const worker = async () => {
    while (next < tests.length) {
      const i = next++;
      results[i] = await runAlone(tests[i]);
    }
  };
  await Promise.all(Array.from({ length: Math.min(width, tests.length) }, worker));
  return results;
};

const { tests, malformed } = corpus();
const reds = tests.filter((t) => !t.green);
const greens = tests.filter((t) => t.green);
const [results, unnamed] = await Promise.all([runAll(tests, Math.max(1, Math.min(8, availableParallelism() - 1))), unchecked(tests)]);
const problems = [
  ...malformed,
  ...unnamed,
  ...(reds.length === 0 ? [`${dir} names no red test`] : []),
  ...(greens.length === 0 ? [`${dir} names no green test`] : []),
  ...tests.filter((t) => t.green && (t.expects.length > 0 || t.nevers.length > 0)).map((t) => `${t.name}: green, with expect or never lines`),
  ...reds.filter((t) => t.expects.length === 0).map((t) => `${t.name}: never lines and no expect line`),
];
for (const p of problems) console.error(`ts-red: ${p}`);
const failed = tests.map((t, i) => ({ t, found: judge(t, results[i]), output: results[i].output })).filter((x) => x.found.length > 0);
for (const { t, found, output } of failed) {
  for (const p of found) console.error(`ts-red: ${p}`);
  console.error(`ts-red: ${t.name}'s output:\n${output}`);
}
if (problems.length > 0 || failed.length > 0) process.exit(1);
console.log(`ts-red: ok (${reds.length} red cases failed as expected, ${greens.length === 1 ? "the green control" : `${greens.length} green controls`} passed)`);
