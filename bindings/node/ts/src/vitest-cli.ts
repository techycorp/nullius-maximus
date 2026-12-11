// The bins' I/O (writer's call 16): finding the consumer's package and its
// own vitest, running vitest's CLI, temp files and the count file, and
// cleaning up on SIGINT or SIGTERM. The logic is in listing.ts.
import { type ChildProcess, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { constants, tmpdir } from "node:os";
import { dirname, join } from "node:path";

import { childEnvironment } from "./config.js";
import { type Entry, type Outcome, andThenAsync, readListing } from "./listing.js";

const causeText = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/** What a signal must clean up: the vitest running now and the temp directories in use. */
const live: { child: ChildProcess | undefined; readonly dirs: Set<string> } = { child: undefined, dirs: new Set() };

/**
 * On SIGINT or SIGTERM: pass the signal to the vitest running and wait
 * for it to end, remove the temp directories, say so, and exit 128 + the
 * signal's number, as a shell reports a process the signal ended. A
 * second signal gets Node's default: the bin ends at once.
 */
export const cleanUpOnSignals = (bin: string): void => {
  for (const signal of ["SIGINT", "SIGTERM"] as const)
    process.once(signal, () => {
      const finish = (): never => {
        for (const dir of live.dirs) rmSync(dir, { recursive: true, force: true });
        process.stderr.write(`${bin}: stopped by ${signal}\n`);
        process.exit(128 + constants.signals[signal]);
      };
      const child = live.child;
      if (child === undefined) finish();
      else {
        child.once("close", finish);
        child.kill(signal);
      }
    });
};

/** The nearest directory from `cwd` up holding a package.json: the consumer's package. */
export const packageRoot = (cwd: string): Outcome<string> => {
  for (let dir = cwd; ; dir = dirname(dir)) {
    if (existsSync(join(dir, "package.json"))) return { ok: true, value: dir };
    if (dirname(dir) === dir) return { ok: false, message: `no package.json in ${cwd} or above` };
  }
};

/** The vitest CLI the package at `root` installed, so the bin runs the consumer's pinned vitest. */
export const vitestBin = (root: string): Outcome<string> => {
  const manifest = join(root, "package.json");
  try {
    const pkg = createRequire(manifest).resolve("vitest/package.json");
    const { bin } = JSON.parse(readFileSync(pkg, "utf8")) as { bin?: { vitest?: string } };
    if (bin?.vitest === undefined) return { ok: false, message: `can't find vitest from ${manifest}: its package.json names no vitest bin` };
    return { ok: true, value: join(dirname(pkg), bin.vitest) };
  } catch (e) {
    return { ok: false, message: `can't find vitest from ${manifest}: ${causeText(e)}` };
  }
};

export type Exit = {
  readonly code: number | null;
  readonly signal: NodeJS.Signals | null;
  readonly stderr: string;
  readonly error: string | undefined;
};

/**
 * Runs vitest's CLI `bin` under this Node in `root` with `args`, its
 * environment ours plus `extra`. Piped: its stdout is dropped and its
 * stderr returned; inherited: both shown as they come.
 */
export const runVitest = (
  bin: string,
  root: string,
  args: readonly string[],
  stdio: "pipe" | "inherit",
  extra: Readonly<Record<string, string>> = {},
): Promise<Exit> =>
  new Promise((done) => {
    const child = spawn(process.execPath, [bin, ...args], {
      cwd: root,
      env: childEnvironment(extra),
      stdio: stdio === "pipe" ? ["ignore", "ignore", "pipe"] : "inherit",
    });
    live.child = child;
    let stderr = "";
    child.stderr?.setEncoding("utf8");
    child.stderr?.on("data", (chunk: string) => {
      stderr += chunk;
    });
    const end = (exit: Exit): void => {
      live.child = undefined;
      done(exit);
    };
    child.on("error", (e) => end({ code: null, signal: null, stderr, error: causeText(e) }));
    child.on("close", (code, signal) => end({ code, signal, stderr, error: undefined }));
  });

/** The last `n` lines of `text`. */
export const tail = (text: string, n: number): string => text.trimEnd().split("\n").slice(-n).join("\n");

/** Calls `use` with a path named `name` in a fresh temp directory, removed after, or on a signal. */
export const withTempFile = async <T>(name: string, use: (path: string) => Promise<T>): Promise<T> => {
  const dir = mkdtempSync(join(tmpdir(), "nmax-"));
  live.dirs.add(dir);
  try {
    return await use(join(dir, name));
  } finally {
    rmSync(dir, { recursive: true, force: true });
    live.dirs.delete(dir);
  }
};

/** The text at `path`, undefined when there is no file there. */
export const readIfThere = (path: string): Outcome<string | undefined> => {
  try {
    return { ok: true, value: readFileSync(path, "utf8") };
  } catch (e) {
    if ((e as { code?: unknown }).code === "ENOENT") return { ok: true, value: undefined };
    return { ok: false, message: `${path}: ${causeText(e)}` };
  }
};

/**
 * Why a bin refuses when vitest can't list the tests. A `.only` under
 * `allowOnly: false` also fails the listing, with no message of vitest's
 * (trusted/list-failures.claim.test.ts).
 */
export const LIST_FAILED = "vitest list failed (does every test file collect, with no .only under allowOnly: false?)";

/** The tests vitest lists in `root` with `args`; on a failed listing, the tail of vitest's stderr goes to ours. */
export const listTests = (bin: string, root: string, args: readonly string[]): Promise<Outcome<Entry[]>> =>
  withTempFile("list.json", async (out) => {
    const run = await runVitest(bin, root, ["list", "--no-staticParse", ...args, `--json=${out}`], "pipe");
    if (run.error !== undefined) return { ok: false, message: `vitest didn't start: ${run.error}` };
    if (run.code !== 0) {
      if (run.stderr.trim() !== "") process.stderr.write(`${tail(run.stderr, 20)}\n`);
      return { ok: false, message: LIST_FAILED };
    }
    return andThenAsync(readIfThere(out), (text) =>
      text === undefined ? { ok: false, message: `vitest list wrote no listing to ${out}` } : readListing(text),
    );
  });
