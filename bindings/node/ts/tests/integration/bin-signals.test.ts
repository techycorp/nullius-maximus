// Both bins on SIGINT and SIGTERM: they stop the vitest they run, remove
// their temp directories and exit 128 + the signal's number. Each bin runs
// with its own empty TMPDIR, and a fixture that blocks while vitest runs
// (the guard's real-tier test) or lists (the ratchet's collection), after
// writing a marker with vitest's process id; the signal is sent once the
// marker and the bin's temp directory both exist, and the bin waits for
// vitest to end before exiting, so nothing depends on timing.
import { type ChildProcess, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { constants, tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { describe, expect, it, onTestFinished } from "vitest";

import { NMAX, VITEST_ENTRY, binPath, childEnvWith, linkVitest, makeProject } from "../support/child-vitest.js";

/** Writes vitest's own process id (the worker's parent) to `started`, then blocks for 30 s. */
const BLOCK = `writeFileSync(new URL("./started", import.meta.url), String(process.ppid));
await new Promise((r) => setTimeout(r, 30_000));`;

const GUARDED = `import { writeFileSync } from "node:fs";
import { expect } from "${VITEST_ENTRY}";
import { claim, standIn, perturbation, subject } from "${NMAX}";
const svc = (status) => ({ status });
const SVC = subject({ about: "toy:svc", real: async () => { ${BLOCK} return svc(200); }, unreachable: () => svc(503) });
claim(SVC, "slow", { statement: "the status is 200", scope: "a toy service in this process", version: "any", control: "none", faithful: [standIn(SVC, "ok", () => svc(200))], failsIf: [perturbation(SVC, "status_500", () => svc(500))], timeout: 60_000 }, (v, t) => {
  t.asserting(() => expect(v.status).toBe(200));
});
`;

const LISTED = `import { writeFileSync } from "node:fs";
import { test } from "${VITEST_ENTRY}";
${BLOCK}
test("t", () => {});
`;

const REAL_CONFIG = `export default { test: { projects: [{ test: { name: "real", include: ["**/*.test.js"], testTimeout: 60_000, env: { NMAX_REAL: "1" } } }] } };\n`;

const nmaxDirs = (dir: string): string[] => readdirSync(dir).filter((d) => d.startsWith("nmax-"));

/** Waits, without a deadline of its own (the test's timeout is the bound), until `ready` holds. */
const until = async (ready: () => boolean): Promise<void> => {
  while (!ready()) await sleep(20);
};

const alive = (pid: number): boolean => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

const closed = (child: ChildProcess): Promise<{ code: number | null; signal: NodeJS.Signals | null }> =>
  new Promise((done) => child.on("close", (code, signal) => done({ code, signal })));

const CASES = [
  { bin: "nmax-real-guard", signal: "SIGTERM", files: { "vitest.config.js": REAL_CONFIG, "a.test.js": GUARDED } },
  { bin: "nmax-real-guard", signal: "SIGINT", files: { "vitest.config.js": REAL_CONFIG, "a.test.js": GUARDED } },
  { bin: "nmax-ratchet", signal: "SIGTERM", files: { "vitest.config.js": `export default { test: { include: ["**/*.test.js"] } };\n`, "a.test.js": LISTED } },
  { bin: "nmax-ratchet", signal: "SIGINT", files: { "vitest.config.js": `export default { test: { include: ["**/*.test.js"] } };\n`, "a.test.js": LISTED } },
] as const;

describe("the bins on a signal", () => {
  it.each(CASES)("$bin must stop vitest, remove its temp directory and exit 128 + n on $signal", async ({ bin, signal, files }) => {
    const dir = makeProject(files);
    linkVitest(dir);
    const tmp = mkdtempSync(join(tmpdir(), "nmax-t6-signal-"));
    onTestFinished(() => rmSync(tmp, { recursive: true, force: true }));
    const child = spawn(process.execPath, [binPath(bin)], { cwd: dir, env: childEnvWith({ TMPDIR: tmp }), stdio: ["ignore", "pipe", "pipe"] });
    let stderr = "";
    child.stderr.setEncoding("utf8").on("data", (chunk: string) => {
      stderr += chunk;
    });
    const end = closed(child);
    const marker = join(dir, "started");
    await until(() => existsSync(marker) && readFileSync(marker, "utf8") !== "" && nmaxDirs(tmp).length > 0);
    const vitestPid = Number(readFileSync(marker, "utf8"));
    expect(vitestPid).not.toBe(child.pid);
    expect(alive(vitestPid)).toBe(true);
    expect(nmaxDirs(tmp)).toHaveLength(1);

    child.kill(signal);
    const { code } = await end;

    expect(stderr.trimEnd().split("\n").at(-1)).toBe(`${bin}: stopped by ${signal}`);
    expect(code).toBe(128 + constants.signals[signal]);
    expect(nmaxDirs(tmp)).toStrictEqual([]);
    // The bin waits for vitest to end before it exits, so vitest is gone (and reaped) by now.
    expect(alive(vitestPid)).toBe(false);
  }, 60_000);
});
