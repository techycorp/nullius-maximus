// Child vitest runs on throwaway fixture projects under the system temp
// dir (on macOS a symlinked /var path), with nmax's own vitest and Node.
// Fixtures import nmax's committed ts/dist (kept fresh by the gate).
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { onTestFinished } from "vitest";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const VITEST = join(ROOT, "node_modules/vitest/vitest.mjs");

/** The import specifier of nmax's own vitest, for fixture files (no node_modules of their own). */
export const VITEST_ENTRY = pathToFileURL(join(ROOT, "node_modules/vitest/dist/index.js")).href;

/** The import specifier of nmax's vitest entry, for fixture files. */
export const NMAX = pathToFileURL(join(ROOT, "ts/dist/index.js")).href;

/** A fixture project: `files` (paths relative to it) and an ESM package.json, removed after the test. */
export const makeProject = (files: Readonly<Record<string, string>>): string => {
  const dir = mkdtempSync(join(tmpdir(), "nmax-t3-"));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  for (const [path, text] of Object.entries({ "package.json": '{ "type": "module" }\n', ...files })) {
    mkdirSync(dirname(join(dir, path)), { recursive: true });
    writeFileSync(join(dir, path), text);
  }
  return dir;
};

/** Variables a child never inherits: they change what the tests read. */
const DROPPED = new Set(["NODE_ENV", "NMAX_REAL", "FORCE_COLOR"]);

/**
 * The environment a child vitest gets: ours, without this worker's vitest
 * variables, `NMAX_REAL` or `FORCE_COLOR`, uncoloured (the tests match plain
 * text, and CI runners may force colour), and one worker per child (vitest
 * 5.1.0 reads VITEST_MAX_WORKERS), since the suite runs many children at once.
 */
const childEnv = (): NodeJS.ProcessEnv => ({
  ...Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith("VITEST") && !DROPPED.has(k))),
  NO_COLOR: "1",
  VITEST_MAX_WORKERS: "1",
});

export type Child = { readonly code: number | null; readonly stdout: string; readonly stderr: string };

/** Runs vitest's CLI in `dir` with `args`, its environment ours plus `extra`. */
export const vitestWith = (dir: string, args: readonly string[], extra: Readonly<Record<string, string>>): Child => {
  const r = spawnSync(process.execPath, [VITEST, ...args], { cwd: dir, env: { ...childEnv(), ...extra }, encoding: "utf8" });
  return { code: r.status, stdout: r.stdout, stderr: r.stderr };
};

/** Runs vitest's CLI in `dir` with `args`. */
export const vitest = (dir: string, args: readonly string[]): Child => vitestWith(dir, args, {});

/** Links nmax's own vitest into `dir`'s node_modules, where a consumer's install puts it, for nmax's bins to find. */
export const linkVitest = (dir: string): void => {
  mkdirSync(join(dir, "node_modules"), { recursive: true });
  symlinkSync(join(ROOT, "node_modules/vitest"), join(dir, "node_modules/vitest"), "dir");
};

/** The path of nmax's committed bin `name`. */
export const binPath = (name: string): string => join(ROOT, "ts/dist/bin", `${name}.js`);

/** The environment a child of the tests gets: `childEnv`'s, plus `extra`. */
export const childEnvWith = (extra: Readonly<Record<string, string>> = {}): NodeJS.ProcessEnv => ({ ...childEnv(), ...extra });

/** Runs nmax's committed bin `name` (ts/dist/bin/<name>.js) with `runtime` in `cwd`, its environment ours plus `extra`. */
export const runBinWith = (
  runtime: string,
  name: string,
  cwd: string,
  args: readonly string[] = [],
  extra: Readonly<Record<string, string>> = {},
): Child => {
  const r = spawnSync(runtime, [binPath(name), ...args], { cwd, env: childEnvWith(extra), encoding: "utf8" });
  return { code: r.status, stdout: r.stdout, stderr: r.stderr };
};

/** Runs nmax's committed bin `name` under the suite's own runtime in `cwd`, its environment ours plus `extra`. */
export const runBin = (name: string, cwd: string, args: readonly string[] = [], extra: Readonly<Record<string, string>> = {}): Child =>
  runBinWith(process.execPath, name, cwd, args, extra);

export type Listed = { readonly name: string; readonly file: string; readonly projectName?: string };

/** `vitest list --no-staticParse` with the listing written to a temp file, `--json=<path>` last. */
export const listDynamic = (dir: string, args: readonly string[] = []): Child & { readonly listed: Listed[] | undefined } => {
  const out = join(mkdtempSync(join(tmpdir(), "nmax-t3-list-")), "list.json");
  onTestFinished(() => rmSync(dirname(out), { recursive: true, force: true }));
  const child = vitest(dir, ["list", "--no-staticParse", ...args, `--json=${out}`]);
  let listed: Listed[] | undefined;
  try {
    listed = JSON.parse(readFileSync(out, "utf8")) as Listed[];
  } catch {
    listed = undefined;
  }
  return { ...child, listed };
};

/** Each listed test's name under its file's base name, sorted. */
export const byFile = (listed: readonly Listed[]): Record<string, string[]> =>
  Object.fromEntries(
    [...new Set(listed.map((t) => t.file.split("/").at(-1) ?? ""))]
      .sort()
      .map((f) => [f, listed.filter((t) => t.file.endsWith(`/${f}`)).map((t) => t.name).sort()]),
  );

export type Reported = { readonly fullName: string; readonly status: string; readonly failureMessages: readonly string[] };

/** `vitest run` with vitest's JSON reporter writing to a temp file: the exit, the output and each test's result; the child's environment ours plus `extra`. */
export const runJson = (
  dir: string,
  args: readonly string[] = [],
  extra: Readonly<Record<string, string>> = {},
): Child & { readonly tests: Reported[] | undefined } => {
  const out = join(mkdtempSync(join(tmpdir(), "nmax-t4-run-")), "run.json");
  onTestFinished(() => rmSync(dirname(out), { recursive: true, force: true }));
  const child = vitestWith(dir, ["run", ...args, "--reporter=json", `--outputFile=${out}`], extra);
  let tests: Reported[] | undefined;
  try {
    const report = JSON.parse(readFileSync(out, "utf8")) as { testResults: { assertionResults: Reported[] }[] };
    tests = report.testResults.flatMap((f) => f.assertionResults);
  } catch {
    tests = undefined;
  }
  return { ...child, tests };
};

/** The status of the reported test named `fullName`. */
export const statusOf = (tests: readonly Reported[] | undefined, fullName: string): string | undefined =>
  tests?.find((t) => t.fullName === fullName)?.status;
