// Claim:    while vitest collects a test file, the first structured call
//           site after another test file's outermost frame (the stack taken
//           whole), skipping sites with no file name, native sites
//           (`isNative()`) and `node:internal/process/task_queues`, is:
//           LOADER: when that other file is loading and reaches the capture
//           from its own top level (a static import, a dynamic `import()` at
//           the top level and inside an async function, its own top-level
//           await, an IIFE or its own function called in its body, a
//           re-export through a third test file and directly, a `.ts` file,
//           a CommonJS `.cjs` file imported or dynamically imported, under
//           Node a `require()` of an ES module or of a `.cjs` file; and
//           through its own callbacks: an arrow passed to `map`, its own
//           function passed to `forEach`, an arrow passed to `map` in a `.ts`
//           file, `eval` and `new Function` calling its own function, a
//           `Promise` executor, a callback a helper module calls, an
//           `EventEmitter` listener, and a capture 100 calls deep): with the
//           module runner, vitest's `dist/module-evaluator.js`, except a
//           `require()` under Node; without it, under Node a
//           `node:internal/modules/esm/` site (a `node:internal/modules/cjs/`
//           one for a `.cjs` file) and nothing after the file's own top-level
//           await, and under Bun nothing; under Node a `require()` shows a
//           `node:internal/modules/esm/` site (an ES module) or a
//           `node:internal/modules/cjs/` one (a `.cjs` file) in both modes;
//           BUN_REQUIRE: under Bun, a file loaded with `require()` (an ES
//           module or `.cjs`) shows the requiring file, in both modes;
//           IMPORTED_DESCRIBE: a `describe` block in the imported file, run
//           while the importing file is collected, shows vitest's collector
//           `dist/chunks/run.*.js`, as `describe("d", f)` does (Q88);
//           CALLED: when the other file's exported function is called from
//           elsewhere (directly, from a `.ts` file, `[x].map(() => f())`,
//           `[x].map(f)`, `describe("d", f)`, through a helper module, an
//           awaited async export declaring after its own `await`, a
//           case-variant self-import, a capture 100 calls deep), the caller:
//           the collected file, the helper module, vitest's collector, or the
//           case-variant file's other spelling (the collected file under Bun
//           without the module runner, which loads both spellings as one
//           module); except an awaited async export under Bun without the
//           module runner, where nothing follows.
// Scope:    vitest 5.1.0 and vite 8.4.2 (`vitest list --no-staticParse`,
//           default `forks` pool), with the module runner and without it
//           (`experimental.viteModuleRunner: false`), each also with
//           `isolate: false` in one worker; Node 26.13.0, and Bun 1.4.4 in
//           the Bun suite; darwin-arm64 (macOS 15), and linux-x64 and
//           linux-arm64 (ubuntu-24.04, glibc 2.39) on a green CI run, reds
//           seen on darwin-arm64 (Q110 a); the caseVariant shape on
//           darwin-arm64 only (needs a case-insensitive file system:
//           ts/tests/support/one-os.ts); one fixture project per config under
//           the system temp dir, each shape in its own directory, only the
//           `a.test.*` files collected. The sites are captured in the other
//           file by the fixture itself (`Error.prepareStackTrace`,
//           `Error.stackTraceLimit` Infinity, as ts/src/site.ts's
//           `stackFrames` does), so the declaring frames start at that
//           capture, not under nmax's own frames; the functions keep their
//           frame (`const c = …; return [c];`). The loader file names are
//           vitest's and Node's internals at these versions. Other shapes are
//           not covered: the Q86 reviews found `queueMicrotask(f)` and
//           `Promise.resolve().then(f)` from the collected file
//           (registration.test.ts asserts what nmax does).
// Relied on by: ts/src/site.ts (`stackFrames`, `belowCaller`, `placement`): a
//           declaration in another test file defers (registers when that file
//           is collected) when the module loader or nothing follows its
//           outermost frame, and is refused otherwise (Q86 a); Bun's
//           `require()` of a test file (Q87 a) and a `describe` block in an
//           imported test file (Q88 a) are refused.
// Fails if: LOADER: an upgrade renames vitest's evaluator file or Node its
//           internal loader paths, or the importing file's own site follows
//           the loading file (as under Bun's `require()`), or the stack is
//           cut before the loading file's outermost frame: a loading shape's
//           label isn't its loader's, and nmax would refuse a file that is
//           only loading. BUN_REQUIRE: Bun shows a loader or nothing after a
//           `require()`d file: the label isn't a.test.js, and the refusal
//           product.md §8 documents (Q87 a) doesn't happen.
//           IMPORTED_DESCRIBE: vitest runs a describe callback while the file
//           that declares it loads: the label is the loader's, and Q88 would
//           have another answer. CALLED: the caller's site is dropped, or a
//           loader site comes before it: a called shape's label is "nothing"
//           or a loader's, and the call registers nowhere, unrefused.
//           Not modelled: a `.cjs` file `require()`d from CommonJS (no shape
//           loads a test file from CommonJS).
// Control:  every run holds both kinds: the called shapes show user code or
//           vitest's collector, the loading shapes a loader or nothing; each
//           label is asserted exactly, and each shape's capture must exist
//           and start in its declaring file.
// Seen red (2026-12-09), each from a perturbed copy of this file, on the
//           clause's own assertion: LOADER, an upgrade renaming the evaluator
//           (real: a copy of vitest 5.1.0 with `dist/module-evaluator.js`
//           renamed and its references rewritten), under Node and Bun with
//           the module runner, the loading shapes labelled
//           'module-evaluator-renamed.js'; LOADER, the importer's site next
//           (real: Bun's `require()` shapes expected as loading), under Bun
//           in all four configs; LOADER, Node renaming its loader paths (a
//           stand-in: `node:internal/modules/` rewritten in the captures),
//           under Node in all four configs, e.g. 'module_job' for 'esm';
//           LOADER, the stack cut (real: the capture's limit set to 64),
//           under Node the 100-deep loading shape 'nothing' for 'evaluator' or
//           'esm', and under Bun the 100-deep call 'evaluator' or 'nothing'
//           for 'a.test.js' (CALLED's assertion: JSC's limited stack keeps
//           some outer frames, observed); BUN_REQUIRE, the require replaced by
//           `await import` (a stand-in), under Bun in all four configs,
//           'evaluator' or 'nothing' for 'a.test.js'; IMPORTED_DESCRIBE,
//           `describe` replaced by a function that runs its callback at once
//           (a stand-in for vitest running it while the file loads), under
//           Node and Bun in all four configs, 'evaluator', 'esm' or 'nothing'
//           for 'collector'; CALLED, each called capture cut after the
//           declaring run (a stand-in for a dropped caller site), under Node
//           and Bun in all four configs, 'nothing' for 'a.test.js'.
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, listDynamic, makeProject } from "../support/child-vitest.js";
import { BUN } from "../support/runtime.js";
import { ONE_OS, appliesOn } from "../support/one-os.js";

// The capture, in ESM and in CommonJS: each site's file name and whether it is native.
const CAPTURE = `
const capture = (write) => {
  const { prepareStackTrace, stackTraceLimit } = Error;
  Error.prepareStackTrace = (_e, s) => s;
  Error.stackTraceLimit = Infinity;
  const sites = new Error().stack;
  Error.prepareStackTrace = prepareStackTrace;
  Error.stackTraceLimit = stackTraceLimit;
  write(JSON.stringify(sites.map((s) => ({ name: s.getFileName() ?? null, native: s.isNative() }))));
  return 1;
};
`;
const ESM = `import { writeFileSync } from "node:fs";\n${CAPTURE}const record = () => capture((t) => writeFileSync(new URL("./frames.json", import.meta.url), t));\n`;
const CJS = `const { writeFileSync } = require("node:fs");\n${CAPTURE}const record = () => capture((t) => writeFileSync(require("node:path").join(__dirname, "frames.json"), t));\n`;

const TEST = `import { test } from "${VITEST_ENTRY}";\ntest("t", () => {});\n`;
const CALLS_F = (call: string): string => `import { f } from "./b.test.js";\n${call}\n${TEST}`;
const EXPORTS_F = `${ESM}export const f = () => { const c = record(); return [c]; };\n`;
const KEPT = "const c = record(); return [c];";
const IMPORT_B = `import "./b.test.js";\n${TEST}`;
const DEEP = `const deep = (n) => { if (n > 0) { const r = deep(n - 1); return [r]; } ${KEPT} };\n`;
const REQUIRES = (file: string): string =>
  `import { createRequire } from "node:module";\ncreateRequire(import.meta.url)("./${file}");\n${TEST}`;

type Files = Readonly<Record<string, string>>;

const LOADING: Readonly<Record<string, Files>> = {
  static: { "b.test.js": `${ESM}record();\n`, "a.test.js": `import "./b.test.js";\n${TEST}` },
  dynamic: { "b.test.js": `${ESM}record();\n`, "a.test.js": `await import("./b.test.js");\n${TEST}` },
  dynamicInFunction: {
    "b.test.js": `${ESM}record();\n`,
    "a.test.js": `const load = async () => { const m = await import("./b.test.js"); return m; };\nawait load();\n${TEST}`,
  },
  topLevelAwait: { "b.test.js": `${ESM}await 0;\nrecord();\n`, "a.test.js": `import "./b.test.js";\n${TEST}` },
  iife: { "b.test.js": `${ESM}(() => { const c = record(); return [c]; })();\n`, "a.test.js": `import "./b.test.js";\n${TEST}` },
  ownFunction: { "b.test.js": `${ESM}const g = () => { const c = record(); return [c]; };\ng();\n`, "a.test.js": `import "./b.test.js";\n${TEST}` },
  reexportThrough: {
    "b.test.js": `${ESM}record();\nexport const x = 1;\n`,
    "r.test.js": `export * from "./b.test.js";\n`,
    "a.test.js": `import { x } from "./r.test.js";\n${TEST}`,
  },
  reexport: { "b.test.js": `${ESM}record();\nexport const x = 1;\n`, "a.test.js": `export { x } from "./b.test.js";\n${TEST}` },
  ts: { "b.test.ts": `${ESM}const n: number = 1;\nrecord();\n`, "a.test.ts": `import "./b.test.ts";\n${TEST}` },
  cjsImport: { "b.test.cjs": `${CJS}record();\n`, "a.test.js": `import "./b.test.cjs";\n${TEST}` },
  cjsDynamic: { "b.test.cjs": `${CJS}record();\n`, "a.test.js": `await import("./b.test.cjs");\n${TEST}` },
  mapArrow: { "b.test.js": `${ESM}[1].map(() => { ${KEPT} });\n`, "a.test.js": IMPORT_B },
  forEachOwn: { "b.test.js": `${ESM}const g = () => { ${KEPT} };\n[1].forEach(g);\n`, "a.test.js": IMPORT_B },
  tsMapArrow: { "b.test.ts": `${ESM}[1].map((n: number) => { ${KEPT} });\n`, "a.test.ts": `import "./b.test.ts";\n${TEST}` },
  eval: { "b.test.js": `${ESM}const g = () => { ${KEPT} };\neval("g()");\n`, "a.test.js": IMPORT_B },
  newFunction: {
    "b.test.js": `${ESM}globalThis.__nmaxG = () => { ${KEPT} };\nnew Function("return globalThis.__nmaxG()")();\n`,
    "a.test.js": IMPORT_B,
  },
  promiseExecutor: { "b.test.js": `${ESM}new Promise((resolve) => { const c = record(); resolve([c]); });\n`, "a.test.js": IMPORT_B },
  helperCallback: {
    "b.test.js": `${ESM}import { each } from "./h.js";\neach([1], () => { ${KEPT} });\n`,
    "h.js": `export const each = (xs, cb) => xs.map((x) => cb(x));\n`,
    "a.test.js": IMPORT_B,
  },
  eventEmitter: {
    "b.test.js": `${ESM}import { EventEmitter } from "node:events";\nconst e = new EventEmitter();\ne.on("x", () => { ${KEPT} });\ne.emit("x");\n`,
    "a.test.js": IMPORT_B,
  },
  deep: { "b.test.js": `${ESM}${DEEP}deep(100);\n`, "a.test.js": IMPORT_B },
};

// Loading under Node, the requiring file next under Bun (Q87 a).
const REQUIRED: Readonly<Record<string, Files>> = {
  require: { "b.test.js": `${ESM}record();\n`, "a.test.js": REQUIRES("b.test.js") },
  cjsRequire: { "b.test.cjs": `${CJS}record();\n`, "a.test.js": REQUIRES("b.test.cjs") },
};

// Q88: vitest's collector runs it while a.test.js is collected.
const IMPORTED_DESCRIBE: Readonly<Record<string, Files>> = {
  describeInB: {
    "b.test.js": `${ESM}import { describe } from "${VITEST_ENTRY}";\ndescribe("d", () => { ${KEPT} });\n`,
    "a.test.js": IMPORT_B,
  },
};

const CALLED: Readonly<Record<string, Files>> = {
  direct: { "b.test.js": EXPORTS_F, "a.test.js": CALLS_F("f();") },
  ts: {
    "b.test.ts": `${ESM}export const f = (): unknown => { const c: unknown = record(); return [c]; };\n`,
    "a.test.ts": `import { f } from "./b.test.ts";\nf();\n${TEST}`,
  },
  mapArrow: { "b.test.js": EXPORTS_F, "a.test.js": CALLS_F("[1].map(() => f());") },
  mapDirect: { "b.test.js": EXPORTS_F, "a.test.js": CALLS_F("[1].map(f);") },
  describe: {
    "b.test.js": EXPORTS_F,
    "a.test.js": `import { describe, test } from "${VITEST_ENTRY}";\nimport { f } from "./b.test.js";\ndescribe("d", f);\ntest("t", () => {});\n`,
  },
  helper: {
    "b.test.js": EXPORTS_F,
    "h.js": `import { f } from "./b.test.js";\nexport const h = () => { const c = f(); return [c]; };\n`,
    "a.test.js": `import { h } from "./h.js";\nh();\n${TEST}`,
  },
  awaited: {
    "b.test.js": `${ESM}export const later = async () => { await 0; const c = record(); return [c]; };\n`,
    "a.test.js": `import { later } from "./b.test.js";\nawait later();\n${TEST}`,
  },
  caseVariant: {
    "b.test.js": `${ESM}import { g as g2 } from "./B.test.js";\nexport const g = () => { const c = record(); return [c]; };\nexport const f = () => { const c = g2(); return [c]; };\n`,
    "a.test.js": CALLS_F("f();"),
  },
  deep: { "b.test.js": `${ESM}export const f = (n) => { if (n > 0) { const r = f(n - 1); return [r]; } ${KEPT} };\n`, "a.test.js": CALLS_F("f(100);") },
};

/** `shapes` without those support/one-os.ts keeps to another OS. */
const here = <T>(shapes: Readonly<Record<string, T>>): Record<string, T> =>
  Object.fromEntries(Object.entries(shapes).filter(([shape]) => appliesOn(ONE_OS, "ts/tests/trusted/loader-frames.claim.test.ts", shape, process.platform)));

const GROUPS = { loading: LOADING, required: REQUIRED, importedDescribe: IMPORTED_DESCRIBE, called: here(CALLED) };

type Frame = { readonly name: string | null; readonly native: boolean };

const stripped = (name: string): string => {
  const bare = name.replace(/[?#].*$/, "");
  return bare.startsWith("file://") ? fileURLToPath(bare) : bare;
};

const real = (path: string): string => {
  try {
    return realpathSync(path);
  } catch {
    return path;
  }
};

const skipped = (f: Frame): boolean => f.name === null || f.native || f.name === "node:internal/process/task_queues";

/** The site after the first frame's file's outermost frame, skipping no-file, native and task-queue sites, as a label. */
const follows = (frames: readonly Frame[]): string => {
  const declaring = stripped(frames[0]?.name ?? "");
  const outermost = frames.findLastIndex((f) => f.name !== null && stripped(f.name) === declaring);
  const name = frames.slice(outermost + 1).find((f) => !skipped(f))?.name;
  if (name == null) return "nothing";
  if (name.startsWith("node:internal/modules/esm/")) return "esm";
  if (name.startsWith("node:internal/modules/cjs/")) return "cjs";
  const path = real(stripped(name));
  if (/[\\/]node_modules[\\/]vitest[\\/]dist[\\/]module-evaluator\.js$/.test(path)) return "evaluator";
  if (/[\\/]node_modules[\\/]vitest[\\/]dist[\\/]chunks[\\/]run\.[\w-]+\.js$/.test(path)) return "collector";
  return basename(path);
};

const loader = (runner: boolean, nodeLoader: "esm" | "cjs" = "esm"): string => (runner ? "evaluator" : BUN ? "nothing" : nodeLoader);

const expectedLoading = (runner: boolean): Record<string, string> => ({
  static: loader(runner),
  dynamic: loader(runner),
  dynamicInFunction: loader(runner),
  topLevelAwait: runner ? "evaluator" : "nothing",
  iife: loader(runner),
  ownFunction: loader(runner),
  reexportThrough: loader(runner),
  reexport: loader(runner),
  ts: loader(runner),
  cjsImport: loader(runner, "cjs"),
  cjsDynamic: loader(runner, "cjs"),
  mapArrow: loader(runner),
  forEachOwn: loader(runner),
  tsMapArrow: loader(runner),
  eval: loader(runner),
  newFunction: loader(runner),
  promiseExecutor: loader(runner),
  helperCallback: loader(runner),
  eventEmitter: loader(runner),
  deep: loader(runner),
  ...(BUN ? {} : { require: "esm", cjsRequire: "cjs" }),
});


const expectedCalled = (runner: boolean): Record<string, string> =>
  here({
  direct: "a.test.js",
  ts: "a.test.ts",
  mapArrow: "a.test.js",
  mapDirect: "a.test.js",
  describe: "collector",
  helper: "h.js",
  awaited: BUN && !runner ? "nothing" : "a.test.js",
  caseVariant: BUN && !runner ? "a.test.js" : "b.test.js",
  deep: "a.test.js",
  });

const CONFIGS = [
  { name: "with the module runner", runner: true, test: {} },
  { name: "with the module runner, isolate: false in one worker", runner: true, test: { isolate: false, maxWorkers: 1 } },
  { name: "without the module runner", runner: false, test: { experimental: { viteModuleRunner: false } } },
  {
    name: "without the module runner, isolate: false in one worker",
    runner: false,
    test: { isolate: false, maxWorkers: 1, experimental: { viteModuleRunner: false } },
  },
];

const project = (test: Record<string, unknown>): string =>
  makeProject({
    "vitest.config.js": `export default { test: ${JSON.stringify({ include: ["*/*/a.test.{js,ts}"], ...test })} };\n`,
    ...Object.fromEntries(
      Object.entries(GROUPS).flatMap(([group, shapes]) =>
        Object.entries(shapes).flatMap(([shape, files]) => Object.entries(files).map(([file, text]) => [`${group}/${shape}/${file}`, text])),
      ),
    ),
  });

/** Each shape's label, after checking its capture exists and starts in its declaring file. */
const labels = (dir: string, group: keyof typeof GROUPS): Record<string, string> =>
  Object.fromEntries(
    Object.keys(GROUPS[group]).map((shape) => {
      const path = join(dir, group, shape, "frames.json");
      expect(existsSync(path), `${group}/${shape} wrote no capture`).toBe(true);
      const frames = JSON.parse(readFileSync(path, "utf8")) as Frame[];
      expect(basename(stripped(frames[0]?.name ?? "")), `${group}/${shape}`).toMatch(/^b\.test\.(js|ts|cjs)$/i);
      return [shape, follows(frames)];
    }),
  );

describe("what follows another test file's frames", () => {
  it.each(CONFIGS)(
    "a loading file must show the module loader or nothing after its outermost frame, Bun's require() the requiring file, an imported describe block and a called function their caller ($name)",
    ({ runner, test }) => {
      const dir = project(test);
      const r = listDynamic(dir);
      expect(r.code, r.stderr).toBe(0);
      const loading = labels(dir, "loading");
      const required = labels(dir, "required");
      // Under Node, require() is a loading shape; under Bun, the BUN_REQUIRE clause.
      expect(BUN ? loading : { ...loading, ...required }).toStrictEqual(expectedLoading(runner));
      if (BUN) expect(required).toStrictEqual({ require: "a.test.js", cjsRequire: "a.test.js" });
      expect(labels(dir, "importedDescribe")).toStrictEqual({ describeInB: "collector" });
      expect(labels(dir, "called")).toStrictEqual(expectedCalled(runner));
    },
    120_000,
  );
});
