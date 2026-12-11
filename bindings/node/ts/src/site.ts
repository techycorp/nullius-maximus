// Registration only in the declaring file (writer's call 19): the file a
// declaration is made in, read from V8's structured call sites, against
// the file vitest is collecting, compared by (dev, ino). Once a file's
// collection has ended (its `collectDuration` is set) a declaration can't
// register: vitest would drop its tests.
import { realpathSync, statSync } from "node:fs";
import { basename } from "node:path";
import { TestRunner } from "vitest";

import { isNmax, strippedPath } from "./paths.js";

export { strippedPath } from "./paths.js";

export type FileId = { readonly dev: number; readonly ino: number };

/**
 * The file a declaration was made in: its path, its identity and whether it
 * is vitest's own code, or the frame that has none.
 */
export type Caller =
  | { readonly kind: "file"; readonly path: string; readonly id: FileId; readonly vitest: boolean }
  | { readonly kind: "none"; readonly frame: string };

/** A stack frame: its file name, if any, and whether the engine marks it native. */
export type Frame = { readonly name: string | undefined; readonly native: boolean };

/**
 * What follows the declaring file's outermost frame, native and task-queue frames skipped: the
 * module loader, nothing, or the file that called into it (`id` when it is a file that can be
 * found; `vitest` when it is vitest's own).
 */
export type Below =
  | { readonly kind: "file"; readonly path: string; readonly id: FileId | undefined; readonly vitest: boolean }
  | { readonly kind: "loader" }
  | { readonly kind: "none" };

/** The current suite's file: being collected, collected already, or none. */
export type Suite =
  | { readonly kind: "collecting"; readonly id: FileId | undefined }
  | { readonly kind: "collected"; readonly path: string }
  | { readonly kind: "none" };

export type Placement =
  | { readonly kind: "register" }
  | { readonly kind: "elsewhere" }
  | { readonly kind: "refused"; readonly message: string };

const isTestFile = (path: string): boolean => /\.(test|spec)\./.test(basename(path));

const TOP_LEVEL = "declare it at a test file's top level";
const IN_ITS_FILE = "declare it in the file that runs it, at its top level";

const BUN = process.versions["bun"] !== undefined;

const sameFile = (a: FileId, b: FileId): boolean => a.dev === b.dev && a.ino === b.ino;

/** Where a declaration registers its tests, given where it was made and what vitest is doing. */
export const placement = (
  who: string,
  name: string,
  caller: Caller,
  below: Below,
  suite: Suite,
  runningTest: string | undefined,
): Placement => {
  if (caller.kind === "none")
    return { kind: "refused", message: `${who}: ${name} is declared from ${caller.frame}: ${TOP_LEVEL}` };
  if (runningTest !== undefined)
    return { kind: "refused", message: `${who}: ${name} is declared while the test "${runningTest}" runs: ${TOP_LEVEL}` };
  if (suite.kind === "collected")
    return {
      kind: "refused",
      message: `${who}: ${name} is declared after ${suite.path} was collected (in a hook or a timer): ${TOP_LEVEL}`,
    };
  // The collected file first: one reached through a symlink has the target's path, whatever its name.
  const id = suite.kind === "collecting" ? suite.id : undefined;
  if (id !== undefined && sameFile(id, caller.id)) return { kind: "register" };
  // Under Bun (JSC's proper tail calls) `describe("d", () => claim(…))` leaves no frame of the test
  // file's callback, so the first frame outside nmax is vitest's own (product.md §8).
  if (caller.vitest)
    return {
      kind: "refused",
      message: `${who}: ${name} is declared from vitest's own code (${caller.path}): a tail call dropped the declaring frame; give the callback a block body`,
    };
  if (!isTestFile(caller.path))
    return {
      kind: "refused",
      message: `${who}: ${name} is declared in ${caller.path}, which isn't a test file (no .test. or .spec. in its name): ${TOP_LEVEL}`,
    };
  // Another test file, not loading (Q86 a): in the shapes trusted/loader-frames.claim.test.ts tests,
  // a loading file's outermost frame is followed by the module loader or nothing, and the file registers
  // when it is collected itself. A file there is a call into it from user code or vitest's collector,
  // which its own collection never makes. Bun's require() shows the requiring file next (Q87 a), and a
  // describe block in an imported test file shows vitest's collector (Q88 a): both refused too.
  if (suite.kind === "collecting" && below.kind === "file")
    return { kind: "refused", message: calledFrom(`${who}: ${name} is declared in ${caller.path}`, caller.path, below, id) };
  return { kind: "elsewhere" };
};

const VITEST_COLLECTOR = /^run\.[\w-]+\.js$/;

const calledFrom = (declared: string, declaring: string, below: Below & { readonly kind: "file" }, collected: FileId | undefined): string => {
  if (below.vitest && VITEST_COLLECTOR.test(basename(below.path)))
    return `${declared}, called from vitest's collector (${below.path}), so it registers nowhere: ${IN_ITS_FILE}, and not inside a describe block of a test file another test file imports`;
  if (below.vitest) return `${declared}, called from vitest's own code (${below.path}), so it registers nowhere: ${IN_ITS_FILE}`;
  // A Node module's frame: an emitter (synchronous or not), a stream's listener, a timer.
  if (below.path.startsWith("node:"))
    return `${declared}, called from ${below.path}, so it registers nowhere: declare it synchronously at the top level of the file that runs it`;
  if (!isTestFile(below.path)) return `${declared}, called from ${below.path}, so it registers nowhere: ${IN_ITS_FILE}`;
  const collecting = collected !== undefined && below.id !== undefined && sameFile(collected, below.id);
  const require = BUN ? `; if ${declaring} is loaded with require(), load it with import` : "";
  return `${declared}, called from ${below.path}${collecting ? ", the file vitest is collecting," : ","} so it registers in neither: ${IN_ITS_FILE}${require}`;
};

const fileId = (path: string): FileId | undefined => {
  try {
    const { dev, ino } = statSync(path);
    return { dev, ino };
  } catch {
    return undefined;
  }
};

/** Each frame's `getFileName()` and `isNative()`, innermost first: the whole stack, so its outermost frames are there. */
export const stackFrames = (): readonly Frame[] => {
  const { prepareStackTrace, stackTraceLimit } = Error;
  Error.prepareStackTrace = (_error, sites) => sites;
  Error.stackTraceLimit = Infinity;
  try {
    const sites = new Error().stack as unknown as readonly NodeJS.CallSite[];
    return sites.map((site) => ({ name: site.getFileName() ?? undefined, native: site.isNative() }));
  } finally {
    Error.prepareStackTrace = prepareStackTrace;
    Error.stackTraceLimit = stackTraceLimit;
  }
};

/** A path inside any installed copy of `vitest` or an `@vitest/` package, not only the one nmax resolves. */
const VITEST_PACKAGE = /[\\/]node_modules[\\/](?:vitest|@vitest[\\/][^\\/]+)[\\/]/;

const isVitest = (path: string): boolean => {
  try {
    return VITEST_PACKAGE.test(realpathSync(path));
  } catch {
    return false;
  }
};

/** The first frame outside nmax: the file the declaration was made in. */
export const callerOf = (names: readonly (string | undefined)[]): Caller => {
  const name = names.find((n) => n === undefined || !isNmax(strippedPath(n)));
  if (name === undefined) return { kind: "none", frame: "a frame with no file (eval or native code)" };
  const path = strippedPath(name);
  const id = fileId(path);
  return id === undefined
    ? { kind: "none", frame: `${name}, which isn't a file that can be found` }
    : { kind: "file", path, id, vitest: isVitest(path) };
};

// The module loader's files, by internal name (vitest 5.1.0, Node 26.13.0;
// trusted/loader-frames.claim.test.ts): a rename in an upgrade refuses a loading file, loudly.
const NODE_LOADER = /^node:internal\/modules\/(?:esm|cjs)\//;
const RUNNER_LOADER = /[\\/]node_modules[\\/]vitest[\\/]dist[\\/]module-evaluator\.js$/;
const TASK_QUEUES = "node:internal/process/task_queues";

const isLoader = (name: string): boolean => {
  if (NODE_LOADER.test(name)) return true;
  try {
    return RUNNER_LOADER.test(realpathSync(strippedPath(name)));
  } catch {
    return false;
  }
};

const skipped = (f: Frame): boolean => f.name === undefined || f.native || f.name === TASK_QUEUES;

/** What follows `caller`'s outermost frame (`caller` is the first frame outside nmax). */
export const belowCaller = (frames: readonly Frame[], caller: Caller): Below => {
  if (caller.kind === "none") return { kind: "none" };
  const outermost = frames.findLastIndex((f) => f.name !== undefined && strippedPath(f.name) === caller.path);
  const next = frames.slice(outermost + 1).find((f) => !skipped(f))?.name;
  if (next === undefined) return { kind: "none" };
  if (isLoader(next)) return { kind: "loader" };
  const path = strippedPath(next);
  return { kind: "file", path, id: fileId(path), vitest: isVitest(path) };
};

/** The current suite's file and whether its collection has ended. */
export const currentSuite = (): Suite => {
  const file = TestRunner.getCurrentSuite()?.file;
  if (file === undefined) return { kind: "none" };
  return file.collectDuration === undefined
    ? { kind: "collecting", id: fileId(file.filepath) }
    : { kind: "collected", path: file.filepath };
};

/**
 * Registers a declaration's tests with `register` when it is made at the
 * top level of the test file vitest is collecting; nothing when it is
 * imported elsewhere; throws when it can't be placed.
 */
export const place = (who: string, name: string, register: () => void): void => {
  const frames = stackFrames();
  const caller = callerOf(frames.map((f) => f.name));
  const p = placement(who, name, caller, belowCaller(frames, caller), currentSuite(), TestRunner.getCurrentTest()?.name);
  if (p.kind === "refused") throw new Error(p.message);
  if (p.kind === "register") register();
};
