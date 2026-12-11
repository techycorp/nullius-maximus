// Registration only in the declaring file (writer's call 19), through
// child `vitest list --no-staticParse --json=<temp>` runs on fixture
// projects under the system temp dir: a claim and an assumption imported
// into another test file are listed once, under their own file, whatever
// `isolate` is and with or without vite's module runner; declarations
// that can't be placed are refused at collection with their message.
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { describe, expect, it, onTestFinished } from "vitest";

import { NMAX, VITEST_ENTRY, byFile, childEnvWith, listDynamic, makeProject, vitest } from "../support/child-vitest.js";
import { BUN, onRuntime } from "../support/runtime.js";
import { ONE_OS, appliesOn } from "../support/one-os.js";

// Under Bun, vitest without its module runner warns, once per worker, that
// module.registerHooks is missing (Bun reports itself as Node v26.3.0), so
// module mocking isn't available there (product.md §8). That warning is
// asserted present exactly then, and nothing else may be on stderr.
const REGISTER_HOOKS =
  / WARNING {2}"module\.registerHooks" is not supported in Node\.js v26\.3\.0\. This means that some features like module mocking or in-source testing are not supported\. Upgrade your Node\.js version to at least 22\.15 or disable "experimental\.nodeLoader" flag manually\.\n\n/g;

const expectQuiet = (stderr: string, test: Record<string, unknown>): void => {
  const moduleRunner = !("experimental" in test);
  expect((stderr.match(REGISTER_HOOKS) ?? []).length > 0, stderr).toBe(BUN && !moduleRunner);
  expect(stderr.replace(REGISTER_HOOKS, "")).toBe("");
};

// Appends "<this file>@<the file vitest is collecting>" to load.log beside it.
const logLoad = (self: string): string => `
import { appendFileSync } from "node:fs";
import { TestRunner } from "${VITEST_ENTRY}";
appendFileSync(new URL("./load.log", import.meta.url), "${self}@" + TestRunner.getCurrentSuite().file.filepath.split("/").at(-1) + "\\n");
`;

const A = `
import { assumption, claim, standIn, subject } from "${NMAX}";
${logLoad("a.test.js")}

export const GEO = subject({ about: "toy:geocoder", real: () => "OK", unreachable: () => "down" });
export const stateless = assumption("stateless", {
  about: "toy:geocoder",
  statement: "answers don't change between calls",
  context: "a fixture's belief",
});
const faithful = standIn(GEO, "faithful", () => "OK", { dependsOn: [stateless] });
const zero = standIn(GEO, "zero", () => "ZERO_RESULTS");
export const known = claim(
  GEO,
  "known",
  { statement: "a known address returns OK", scope: "a fixture", version: "any", control: "none", faithful: [faithful], failsIf: [zero] },
  () => {},
);
`;

// Padded so the default sequencer (larger files first) collects it before a.test.js.
const B = `
import { claim, standIn } from "${NMAX}";
import { GEO, known, stateless } from "./a.test.js";
${logLoad("b.test.js")}

const faithful = standIn(GEO, "faithful_b", () => "OK", { dependsOn: [stateless] });
const zero = standIn(GEO, "zero_b", () => "ZERO_RESULTS");
claim(
  GEO,
  "known_b",
  { statement: "a known address returns OK", scope: "a fixture", version: "any", control: known, faithful: [faithful], failsIf: [zero] },
  () => {},
);
${"// padding\n".repeat(80)}`;

const config = (test: Record<string, unknown>): string =>
  `export default { test: ${JSON.stringify({ include: ["**/*.test.js"], ...test })} };\n`;

// In one worker, b.test.js is collected first (evaluating a.test.js, which
// it imports), then a.test.js, evaluated again: the order the isolate: false
// cases exercise. With isolate: true the two files load in parallel workers.
const B_FIRST = ["a.test.js@b.test.js", "b.test.js@b.test.js", "a.test.js@a.test.js"];

const CONFIGS = [
  { name: "isolate true", test: { isolate: true }, order: undefined },
  { name: "isolate false, one worker", test: { isolate: false, maxWorkers: 1 }, order: B_FIRST },
  { name: "no module runner", test: { experimental: { viteModuleRunner: false } }, order: undefined },
  {
    name: "no module runner, isolate false",
    test: { isolate: false, maxWorkers: 1, experimental: { viteModuleRunner: false } },
    order: B_FIRST,
  },
];

describe("registration", () => {
  it.each(CONFIGS)(
    "a claim and an assumption imported into another test file must be listed once, under their own file ($name)",
    ({ test, order }) => {
      const dir = makeProject({ "vitest.config.js": config(test), "a.test.js": A, "b.test.js": B });
      const r = listDynamic(dir);
      expectQuiet(r.stderr, test);
      expect(r.code).toBe(0);
      expect(r.listed).toBeDefined();
      expect(byFile(r.listed ?? [])).toStrictEqual({
        "a.test.js": ["known > nmax_fast", "stateless > nmax_assumption"],
        "b.test.js": ["known_b > nmax_fast"],
      });
      if (order !== undefined) expect(readFileSync(join(dir, "load.log"), "utf8").trim().split("\n")).toStrictEqual(order);
    },
    60_000,
  );
});

describe("a symlinked test file", () => {
  // Frames name the link's target, vitest names the link: only (dev, ino) tells they are one file.
  it.each(CONFIGS)(
    "a claim in a test file reached through a symlink must be listed under the link ($name)",
    ({ test }) => {
      const dir = makeProject({ "vitest.config.js": config(test), "target/claims.js": A });
      symlinkSync(join(dir, "target/claims.js"), join(dir, "link.test.js"));
      const r = listDynamic(dir);
      expectQuiet(r.stderr, test);
      expect(r.code).toBe(0);
      expect(byFile(r.listed ?? [])).toStrictEqual({ "link.test.js": ["known > nmax_fast", "stateless > nmax_assumption"] });
    },
    60_000,
  );
});

const GEO_ONLY = `
import { claim, standIn, subject } from "${NMAX}";
export const GEO = subject({ about: "geo", real: () => "OK", unreachable: () => "down" });
const zero = standIn(GEO, "zero", () => "ZERO_RESULTS");
const options = { statement: "s", scope: "a fixture", version: "any", control: "none", failsIf: [zero] };
`;

// `listed`: where a runtime lists the case's claim instead of refusing it
// with `message` (`bunMessage` under Bun when given). Under JSC's proper tail
// calls a helper that returns `claim(…)` directly leaves no frame
// (trusted/tail-calls.claim.test.ts), and eval'd code's frame names the file
// that called eval, so Bun places the declaration in that test file; with
// vite's module runner a helper that keeps the result is refused, and
// without it (`test`) Bun drops that helper's frame too. A `describe`
// callback that returns `claim(…)` directly leaves vitest's own frame first
// under Bun: refused, naming the tail call (product.md §8's Bun rows). `test`:
// the case's vitest `test` config, `{}` (the module runner) when not given.
type Refusal = {
  readonly name: string;
  readonly test?: Record<string, unknown>;
  readonly files: Record<string, string>;
  readonly message: RegExp;
  readonly bunMessage?: RegExp;
  readonly listed?: { readonly node?: Record<string, string[]>; readonly bun?: Record<string, string[]> };
};

// A declaration in b.test.js's exported function, called from the file being
// collected, would register in neither file (Q84 d). The import case, where
// b.test.js imports a.test.js's top-level declarations, still registers in
// its own file: the "registration" cases above.
// Under Bun, where require() shows the requiring file next (Q87 a), the message adds how to fix that.
const CALLED_FROM = (name: string, declaring: string, from: string, collecting: boolean): RegExp =>
  new RegExp(
    `nmax\\.claim: ${name} is declared in \\S*/${declaring}, called from \\S*/${from}${collecting ? ", the file vitest is collecting," : ","} so it registers in neither: declare it in the file that runs it, at its top level${BUN ? `; if \\S*/${declaring} is loaded with require\\(\\), load it with import` : "(?!;)"}`,
  );
// Called from a module that isn't a test file: it registers nowhere.
const CALLED_FROM_MODULE = (name: string, declaring: string, from: string): RegExp =>
  new RegExp(
    `nmax\\.claim: ${name} is declared in \\S*/${declaring}, called from \\S*${from}, so it registers nowhere: declare it in the file that runs it, at its top level(?![;,])`,
  );
// Called from a Node module (an emitter, a stream's listener, a timer): it registers nowhere.
const CALLED_FROM_NODE = (name: string, declaring: string, from: string): RegExp =>
  new RegExp(
    `nmax\\.claim: ${name} is declared in \\S*/${declaring}, called from ${from}, so it registers nowhere: declare it synchronously at the top level of the file that runs it(?![;,])`,
  );
// Called from vitest's code other than its collector.
const VITEST_OWN = (name: string, declaring: string, from: string): RegExp =>
  new RegExp(
    `nmax\\.claim: ${name} is declared in \\S*/${declaring}, called from vitest's own code \\(\\S*${from}\\), so it registers nowhere: declare it in the file that runs it, at its top level(?![;,])`,
  );
// Run by vitest's collector: describe("d", f) with f another test file's, or a describe block in an imported test file (Q88 a).
const RUN_BY_COLLECTOR = (name: string, declaring: string): RegExp =>
  new RegExp(
    `nmax\\.claim: ${name} is declared in \\S*/${declaring}, called from vitest's collector \\(\\S*/node_modules/vitest/dist/chunks/run\\.[\\w-]+\\.js\\), so it registers nowhere: declare it in the file that runs it, at its top level, and not inside a describe block of a test file another test file imports`,
  );
const CALLED_FROM_A = (name: string): RegExp => CALLED_FROM(name, "b\\.test\\.js", "a\\.test\\.js", true);

const NO_MODULE_RUNNER = { experimental: { viteModuleRunner: false } };

const REFUSALS: readonly Refusal[] = [
  {
    name: "a claim declared in a module that isn't a test file",
    files: {
      "support.js": `${GEO_ONLY}\nexport const c = claim(GEO, "in_support", options, () => {});\n`,
      "x.test.js": `import "./support.js";\n`,
    },
    message: /nmax\.claim: in_support is declared in \S*\/support\.js, which isn't a test file \(no \.test\. or \.spec\. in its name\): declare it at a test file's top level/,
  },
  {
    name: "a claim declared through a helper module",
    files: {
      "helpers.js": `${GEO_ONLY}\nexport const declareKnown = () => claim(GEO, "through_helper", options, () => {});\n`,
      "y.test.js": `import { declareKnown } from "./helpers.js";\ndeclareKnown();\n`,
    },
    message: /nmax\.claim: through_helper is declared in \S*\/helpers\.js, which isn't a test file/,
    listed: { bun: { "y.test.js": ["through_helper > nmax_fast"] } },
  },
  {
    name: "a claim declared through a helper module that keeps it before returning it",
    files: {
      "helpers.js": `${GEO_ONLY}\nexport const declareKept = () => {\n  const c = claim(GEO, "kept_in_helper", options, () => {});\n  return c;\n};\n`,
      "k.test.js": `import { declareKept } from "./helpers.js";\ndeclareKept();\n`,
    },
    message: /nmax\.claim: kept_in_helper is declared in \S*\/helpers\.js, which isn't a test file/,
  },
  {
    name: "a claim declared from eval'd code",
    files: {
      "w.test.js": `${GEO_ONLY}\nglobalThis.__nmax = { claim, GEO, options };\n(0, eval)('globalThis.__nmax.claim(globalThis.__nmax.GEO, "from_eval", globalThis.__nmax.options, () => {})');\n`,
    },
    message: /nmax\.claim: from_eval is declared from a frame with no file \(eval or native code\): declare it at a test file's top level/,
    listed: { bun: { "w.test.js": ["from_eval > nmax_fast"] } },
  },
  {
    name: "a claim a describe callback returns directly",
    files: {
      "d.test.js": `${GEO_ONLY}\nimport { describe } from "${VITEST_ENTRY}";\ndescribe("d", () => claim(GEO, "in_describe", options, () => {}));\n`,
    },
    message: /never refused under Node/,
    bunMessage:
      /nmax\.claim: in_describe is declared from vitest's own code \(\S*\): a tail call dropped the declaring frame; give the callback a block body/,
    listed: { node: { "d.test.js": ["d > in_describe > nmax_fast"] } },
  },
  {
    name: "a test file's exported helper called at another's top level",
    files: {
      "b.test.js": `${GEO_ONLY}\nexport const declareFromB = () => {\n  const c = claim(GEO, "from_b", options, () => {});\n  return c;\n};\n`,
      "a.test.js": `import { declareFromB } from "./b.test.js";\ndeclareFromB();\n`,
    },
    message: CALLED_FROM_A("from_b"),
  },
  {
    name: "a test file's exported helper called after another's await",
    files: {
      "b.test.js": `${GEO_ONLY}\nexport const declareFromB = () => {\n  const c = claim(GEO, "after_await", options, () => {});\n  return c;\n};\n`,
      "a.test.js": `import { declareFromB } from "./b.test.js";\nawait Promise.resolve();\ndeclareFromB();\n`,
    },
    message: CALLED_FROM_A("after_await"),
  },
  {
    name: "a test file's exported helper returning claim(…) directly",
    files: {
      "b.test.js": `${GEO_ONLY}\nexport const declareFromB = () => claim(GEO, "tail_from_b", options, () => {});\n`,
      "a.test.js": `import { declareFromB } from "./b.test.js";\ndeclareFromB();\n`,
    },
    message: CALLED_FROM_A("tail_from_b"),
    listed: { bun: { "a.test.js": ["tail_from_b > nmax_fast"] } },
  },
  {
    name: "a test file's exported helper keeping its result, without the module runner",
    test: NO_MODULE_RUNNER,
    files: {
      "b.test.js": `${GEO_ONLY}\nexport const declareFromB = () => {\n  const c = claim(GEO, "kept_no_runner", options, () => {});\n  return c;\n};\n`,
      "a.test.js": `import { declareFromB } from "./b.test.js";\ndeclareFromB();\n`,
    },
    message: CALLED_FROM_A("kept_no_runner"),
    listed: { bun: { "a.test.js": ["kept_no_runner > nmax_fast"] } },
  },
  {
    name: "a helper module keeping its result, without the module runner",
    test: NO_MODULE_RUNNER,
    files: {
      "helpers.js": `${GEO_ONLY}\nexport const declareKept = () => {\n  const c = claim(GEO, "kept_no_runner_helper", options, () => {});\n  return c;\n};\n`,
      "k.test.js": `import { declareKept } from "./helpers.js";\ndeclareKept();\n`,
    },
    message: /nmax\.claim: kept_no_runner_helper is declared in \S*\/helpers\.js, which isn't a test file/,
    listed: { bun: { "k.test.js": ["kept_no_runner_helper > nmax_fast"] } },
  },
  {
    name: "an assumption declared in a module that isn't a test file",
    files: {
      "shared.js": `import { assumption } from "${NMAX}";\nexport const a = assumption("in_shared", { about: "geo", statement: "s", context: "c" });\n`,
      "v.test.js": `import "./shared.js";\n`,
    },
    message: /nmax\.assumption: in_shared is declared in \S*\/shared\.js, which isn't a test file/,
  },
];

// Declarations that run after the file's collection: vitest would drop the
// tests they register, and no test is current there.
const LATE = `claim(GEO, "late", options, () => {})`;
const AFTER_COLLECTION: readonly { name: string; body: string }[] = [
  { name: "in beforeAll", body: `beforeAll(() => { ${LATE}; });` },
  { name: "in a nested beforeAll", body: `describe("inner", () => { beforeAll(() => { ${LATE}; }); test("inner passes", () => {}); });` },
  { name: "in afterAll", body: `afterAll(() => { ${LATE}; });` },
  {
    name: "in a timer firing during beforeAll",
    body: `beforeAll(() => new Promise((resolve) => setTimeout(() => { resolve(); ${LATE}; }, 10)));`,
  },
];

describe("refusals at collection", () => {
  it.each(REFUSALS)(
    "collection must fail on $name, with its message, unless the case lists it on this runtime",
    ({ test, files, message, bunMessage, listed }) => {
      const dir = makeProject({ "vitest.config.js": config(test ?? {}), ...files });
      const r = listDynamic(dir);
      const wanted = onRuntime({ node: listed?.node, bun: listed?.bun });
      const expected =
        wanted === undefined ? { exit: "nonzero", refusal: true, listed: {} } : { exit: "zero", refusal: false, listed: wanted };
      const refusal = onRuntime({ node: message, bun: bunMessage ?? message });
      expect(
        { exit: r.code === 0 ? "zero" : "nonzero", refusal: refusal.test(r.stderr), listed: byFile(r.listed ?? []) },
        r.stderr,
      ).toStrictEqual(expected);
    },
    60_000,
  );

  // A second copy of vitest, not the one nmax resolves, runs the fixture: a
  // consumer whose package manager installed two. The copy lives under nmax's
  // node_modules so its own dependencies resolve there.
  it("a describe callback returning claim(…) must be listed under Node and refused naming the tail call under Bun, when another copy of vitest runs it", () => {
    const nmaxModules = join(dirname(fileURLToPath(import.meta.url)), "../../../node_modules");
    mkdirSync(join(nmaxModules, ".nmax-copies"), { recursive: true });
    const copies = mkdtempSync(join(nmaxModules, ".nmax-copies", "vitest-"));
    onTestFinished(() => rmSync(copies, { recursive: true, force: true }));
    const copy = join(copies, "node_modules/vitest");
    cpSync(join(nmaxModules, "vitest"), copy, { recursive: true });
    const entry = pathToFileURL(join(copy, "dist/index.js")).href;
    const dir = makeProject({
      "vitest.config.js": config({}),
      "d.test.js": `${GEO_ONLY}\nimport { describe } from "${entry}";\ndescribe("d", () => claim(GEO, "in_describe", options, () => {}));\n`,
    });
    const out = join(copies, "list.json");
    const r = spawnSync(process.execPath, [join(copy, "vitest.mjs"), "list", "--no-staticParse", `--json=${out}`], {
      cwd: dir,
      env: childEnvWith({ VITEST_MAX_WORKERS: "1" }),
      encoding: "utf8",
    });
    const listed = r.status === 0 ? byFile(JSON.parse(readFileSync(out, "utf8")) as Parameters<typeof byFile>[0]) : {};
    const tailCall =
      /nmax\.claim: in_describe is declared from vitest's own code \(\S*\/\.nmax-copies\/vitest-\w+\/node_modules\/vitest\/\S*\): a tail call dropped the declaring frame; give the callback a block body/;
    expect({ exit: r.status === 0 ? "zero" : "nonzero", tailCall: tailCall.test(r.stderr), listed }, r.stderr).toStrictEqual(
      onRuntime({
        node: { exit: "zero", tailCall: false, listed: { "d.test.js": ["d > in_describe > nmax_fast"] } },
        bun: { exit: "nonzero", tailCall: true, listed: {} },
      }),
    );
  }, 60_000);

  it.each(AFTER_COLLECTION)(
    "a claim declared $name must be refused with its message once the file is collected",
    ({ body }) => {
      const dir = makeProject({
        "vitest.config.js": config({}),
        "h.test.js": `${GEO_ONLY}\nimport { afterAll, beforeAll, describe, test } from "${VITEST_ENTRY}";\n${body}\ntest("passes", () => {});\n`,
      });
      const r = vitest(dir, ["run"]);
      expect(r.code).not.toBe(0);
      expect(r.stdout + r.stderr).toMatch(
        /nmax\.claim: late is declared after \S*\/h\.test\.js was collected \(in a hook or a timer\): declare it at a test file's top level/,
      );
    },
    60_000,
  );

  it("a claim declared inside a running test must fail that test with its message, and a test declaring nothing must pass", () => {
    const dir = makeProject({
      "vitest.config.js": config({}),
      "z.test.js": `${GEO_ONLY}\nimport { test } from "vitest";\ntest("declares nothing", () => {});\ntest("declares inside", () => { claim(GEO, "inner", options, () => {}); });\n`,
    });
    const control = vitest(dir, ["run", "-t", "declares nothing"]);
    expect(control.code).toBe(0);
    const r = vitest(dir, ["run", "-t", "declares inside"]);
    expect(r.code).not.toBe(0);
    expect(r.stdout + r.stderr).toMatch(
      /nmax\.claim: inner is declared while the test "declares inside" runs: declare it at a test file's top level/,
    );
  }, 60_000);
});

// Q86 a (with Q87 a and Q88 a): a declaration in another test file defers
// when what follows that file's outermost frame is the module loader or
// nothing (the file is loading, and registers when it is collected itself),
// and is refused otherwise (trusted/loader-frames.claim.test.ts). Every
// shape runs in every config, every test file collected unless the shape
// says otherwise. a.test.* is padded so the default sequencer (larger files
// first) collects it first, and each loading b logs "<b>@<collected file>"
// to load.log, asserted, so the case shows b loading while a is collected.
const GEO_CJS = `
const { claim, standIn, subject } = require(${JSON.stringify(fileURLToPath(NMAX))});
const GEO = subject({ about: "geo", real: () => "OK", unreachable: () => "down" });
const zero = standIn(GEO, "zero", () => "ZERO_RESULTS");
const options = { statement: "s", scope: "a fixture", version: "any", control: "none", failsIf: [zero] };
`;
const logLoadCjs = (self: string): string => `
const { appendFileSync } = require("node:fs");
const { TestRunner } = require(${JSON.stringify(fileURLToPath(VITEST_ENTRY))});
appendFileSync(require("node:path").join(__dirname, "load.log"), "${self}@" + TestRunner.getCurrentSuite().file.filepath.split("/").at(-1) + "\\n");
`;
const PAD = "// padding\n".repeat(80);
const A_TEST = `import { test } from "${VITEST_ENTRY}";\ntest("a", () => {});\n${PAD}`;
const IN_B = `claim(GEO, "in_b", options, () => {});\n`;
const KEPT_IN_B = `const c = claim(GEO, "in_b", options, () => {});\n  return [c];`;
const REQUIRES = (file: string): string => `import { createRequire } from "node:module";\ncreateRequire(import.meta.url)("./${file}");\n${A_TEST}`;
const EXPORTS_F = (name: string): string =>
  `${GEO_ONLY}\nexport const f = () => {\n  const c = claim(GEO, "${name}", options, () => {});\n  return [c];\n};\n`;

// `only`: the log lines for b are exactly `log`. `refusedLater`: refused from a callback that fires
// after collection's synchronous part, so the refusal is an uncaught error: `vitest list` prints it and
// exits 0 listing nothing, and `vitest run` fails on it (vitest 5.1.0, observed under Node and Bun).
type Outcome =
  | { readonly listed: Record<string, string[]>; readonly log?: readonly string[]; readonly only?: true }
  | { readonly refused: RegExp }
  | { readonly refusedLater: RegExp };
type Q86Shape = {
  readonly name: string;
  readonly include?: readonly string[];
  readonly files: Record<string, string>;
  readonly outcome: (bun: boolean, runner: boolean, isolate: boolean) => Outcome;
};

type Ext = "js" | "ts" | "cjs";
const A_OF: Record<Ext, string> = { js: "a.test.js", ts: "a.test.ts", cjs: "a.test.js" };
const LISTED_IN_B = (ext: Ext): Outcome => ({
  listed: { [A_OF[ext]]: ["a"], [`b.test.${ext}`]: ["in_b > nmax_fast"] },
  log: [`b.test.${ext}@${A_OF[ext]}`],
});
// Not Q86's: under Node without the module runner, in one worker (isolate: false), a .cjs test file
// another loaded first isn't run again when it is collected (load.log has no "b.test.cjs@b.test.cjs";
// Node's CommonJS cache is the likely cause, not verified), so its declarations register nowhere,
// unrefused (product.md §8).
const CJS_NOT_RUN_AGAIN: Outcome = { listed: { "a.test.js": ["a"] }, log: ["b.test.cjs@a.test.js"], only: true };
const cjsOutcome = (bun: boolean, runner: boolean, isolate: boolean): Outcome =>
  !bun && !runner && !isolate ? CJS_NOT_RUN_AGAIN : LISTED_IN_B("cjs");

/** b.test.<ext> with `body` after its load log and the claim's setup, and a.test.* starting with `a`. */
const loads = (name: string, body: string, a: string, ext: Ext = "js"): Q86Shape => ({
  name,
  files: {
    [`b.test.${ext}`]: ext === "cjs" ? `${logLoadCjs("b.test.cjs")}${GEO_CJS}${body}` : `${logLoad(`b.test.${ext}`)}${GEO_ONLY}${body}`,
    [A_OF[ext]]: `${a}\n${A_TEST}`,
  },
  outcome: (bun, runner, isolate) => (ext === "cjs" ? cjsOutcome(bun, runner, isolate) : LISTED_IN_B(ext)),
});

const IMPORT_B = `import "./b.test.js";`;
const IMPORT_B_TS = `import "./b.test.ts";`;

const Q86_SHAPES: readonly Q86Shape[] = [
  loads("a static import", IN_B, IMPORT_B),
  loads("a dynamic import() at the top level", IN_B, `await import("./b.test.js");`),
  loads(
    "a dynamic import() inside an async function",
    IN_B,
    `const load = async () => {\n  const m = await import("./b.test.js");\n  return m;\n};\nawait load();`,
  ),
  loads("top-level await in the imported file", `await 0;\n${IN_B}`, IMPORT_B),
  loads("an IIFE in the imported file's body", `(() => {\n  ${KEPT_IN_B}\n})();\n`, IMPORT_B),
  loads("the imported file's own function called from its body", `const g = () => {\n  ${KEPT_IN_B}\n};\ng();\n`, IMPORT_B),
  loads("a re-export", `${IN_B}export const x = 1;\n`, `export { x } from "./b.test.js";`),
  loads("a .ts file", `const n: number = 1;\n${IN_B}`, IMPORT_B_TS, "ts"),
  loads("a .cjs file imported", IN_B, `import "./b.test.cjs";`, "cjs"),
  loads("a .cjs file imported with import()", IN_B, `await import("./b.test.cjs");`, "cjs"),
  // From the Q86 reviews: the imported file reaches the claim through a callback or another frame of its own.
  loads("an arrow passed to map in the imported file's body", `[1].map(() => {\n  ${KEPT_IN_B}\n});\n`, IMPORT_B),
  loads("its own function passed to forEach in the imported file's body", `const g = () => {\n  ${KEPT_IN_B}\n};\n[1].forEach(g);\n`, IMPORT_B),
  loads("an arrow passed to map in an imported .ts file's body", `[1].map((n: number) => {\n  ${KEPT_IN_B}\n});\n`, IMPORT_B_TS, "ts"),
  loads("eval of its own function in the imported file's body", `const g = () => {\n  ${KEPT_IN_B}\n};\neval("g()");\n`, IMPORT_B),
  loads(
    "new Function calling its own function in the imported file's body",
    `globalThis.__nmaxG = () => {\n  ${KEPT_IN_B}\n};\nnew Function("return globalThis.__nmaxG()")();\n`,
    IMPORT_B,
  ),
  loads(
    "a Promise executor in the imported file's body",
    `new Promise((resolve) => {\n  const c = claim(GEO, "in_b", options, () => {});\n  resolve([c]);\n});\n`,
    IMPORT_B,
  ),
  loads("a callback a helper module calls in the imported file's body", `import { each } from "./h.js";\neach([1], () => {\n  ${KEPT_IN_B}\n});\n`, IMPORT_B),
  loads(
    "an EventEmitter listener in the imported file's body",
    `import { EventEmitter } from "node:events";\nconst e = new EventEmitter();\ne.on("x", () => {\n  ${KEPT_IN_B}\n});\ne.emit("x");\n`,
    IMPORT_B,
  ),
  loads(
    "a declaration 100 calls deep in the imported file's body",
    `const deep = (n) => {\n  if (n > 0) {\n    const r = deep(n - 1);\n    return [r];\n  }\n  ${KEPT_IN_B}\n};\ndeep(100);\n`,
    IMPORT_B,
  ),
  // Bun shows the requiring file next (Q87 a): refused, with the message's require() clause.
  {
    name: "an ES module test file loaded with require()",
    files: { "b.test.js": `${GEO_ONLY}${IN_B}`, "a.test.js": REQUIRES("b.test.js") },
    outcome: (bun) =>
      bun
        ? { refused: CALLED_FROM("in_b", "b\\.test\\.js", "a\\.test\\.js", true) }
        : { listed: { "a.test.js": ["a"], "b.test.js": ["in_b > nmax_fast"] } },
  },
  {
    name: "a .cjs test file loaded with require()",
    files: { "b.test.cjs": `${logLoadCjs("b.test.cjs")}${GEO_CJS}${IN_B}`, "a.test.js": REQUIRES("b.test.cjs") },
    outcome: (bun, runner, isolate) =>
      bun ? { refused: CALLED_FROM("in_b", "b\\.test\\.cjs", "a\\.test\\.js", true) } : cjsOutcome(bun, runner, isolate),
  },
  // Q88 a: vitest's collector runs this callback as it runs describe("d", f) with f from another test file.
  {
    name: "a describe block in the imported file",
    files: {
      "b.test.js": `${GEO_ONLY}import { describe } from "${VITEST_ENTRY}";\ndescribe("d", () => {\n  claim(GEO, "in_describe", options, () => {});\n});\n`,
      "a.test.js": `${IMPORT_B}\n${A_TEST}`,
    },
    outcome: () => ({ refused: RUN_BY_COLLECTOR("in_describe", "b\\.test\\.js") }),
  },
  {
    name: "another test file's function called through [x].map(() => f())",
    files: { "b.test.js": EXPORTS_F("map_arrow"), "a.test.js": `import { f } from "./b.test.js";\n[1].map(() => f());\n${A_TEST}` },
    outcome: () => ({ refused: CALLED_FROM_A("map_arrow") }),
  },
  {
    name: "another test file's function passed to [x].map(f)",
    files: { "b.test.js": EXPORTS_F("map_direct"), "a.test.js": `import { f } from "./b.test.js";\n[1].map(f);\n${A_TEST}` },
    outcome: () => ({ refused: CALLED_FROM_A("map_direct") }),
  },
  {
    name: "another test file's function as a describe callback",
    files: {
      "b.test.js": EXPORTS_F("as_describe"),
      "a.test.js": `import { describe } from "${VITEST_ENTRY}";\nimport { f } from "./b.test.js";\ndescribe("d", f);\n${A_TEST}`,
    },
    outcome: () => ({ refused: RUN_BY_COLLECTOR("as_describe", "b\\.test\\.js") }),
  },
  {
    name: "another test file's function called through a helper module",
    files: {
      "b.test.js": EXPORTS_F("through_h"),
      "h.js": `import { f } from "./b.test.js";\nexport const h = () => {\n  const c = f();\n  return [c];\n};\n`,
      "a.test.js": `import { h } from "./h.js";\nh();\n${A_TEST}`,
    },
    outcome: () => ({ refused: CALLED_FROM_MODULE("through_h", "b\\.test\\.js", "/h\\.js") }),
  },
  {
    name: "another test file's function declaring 100 calls deep",
    files: {
      "b.test.js": `${GEO_ONLY}\nexport const f = (n) => {\n  if (n > 0) {\n    const r = f(n - 1);\n    return [r];\n  }\n  const c = claim(GEO, "deep", options, () => {});\n  return [c];\n};\n`,
      "a.test.js": `import { f } from "./b.test.js";\nf(100);\n${A_TEST}`,
    },
    outcome: () => ({ refused: CALLED_FROM_A("deep") }),
  },
  // Under Bun without the module runner nothing follows, as when loading: listed nowhere, not caught (product.md §8).
  {
    name: "another test file's async export declaring after its own await, awaited",
    files: {
      "b.test.js": `${GEO_ONLY}\nexport const later = async () => {\n  await 0;\n  const c = claim(GEO, "later", options, () => {});\n  return [c];\n};\n`,
      "a.test.js": `import { later } from "./b.test.js";\nawait later();\n${A_TEST}`,
    },
    outcome: (bun, runner) => (bun && !runner ? { listed: { "a.test.js": ["a"] } } : { refused: CALLED_FROM_A("later") }),
  },
  // From review 2, not caught (product.md §8): a microtask runs f with nothing below it.
  {
    name: "another test file's function queued with queueMicrotask",
    files: { "b.test.js": EXPORTS_F("queued"), "a.test.js": `import { f } from "./b.test.js";\nqueueMicrotask(f);\nawait 0;\n${A_TEST}` },
    outcome: () => ({ listed: { "a.test.js": ["a"] } }),
  },
  // From review 2: refused under Node (the awaiting file's async frame follows), not caught under Bun (nothing follows).
  {
    name: "another test file's function passed to then and awaited",
    files: { "b.test.js": EXPORTS_F("then_f"), "a.test.js": `import { f } from "./b.test.js";\nawait Promise.resolve().then(f);\n${A_TEST}` },
    outcome: (bun) => (bun ? { listed: { "a.test.js": ["a"] } } : { refused: CALLED_FROM_A("then_f") }),
  },
  // From re-review 1 (S1): a listener a stream calls after the imported file's top-level await, as a
  // timer would: refused, loud rather than silent, with its own advice.
  {
    name: "a stream's data listener after the imported file's top-level await",
    files: {
      "b.test.js": `${GEO_ONLY}import { Readable } from "node:stream";\nawait new Promise((resolve) => {\n  Readable.from(["x"]).on("data", () => {\n    try {\n      claim(GEO, "in_listener", options, () => {});\n    } finally {\n      resolve();\n    }\n  });\n});\n`,
      "a.test.js": `${IMPORT_B}\n${A_TEST}`,
    },
    outcome: () => ({ refusedLater: CALLED_FROM_NODE("in_listener", "b\\.test\\.js", "node:\\S+") }),
  },
  // From the delta review: an emitter emitted synchronously from a, its listener another test file's.
  {
    name: "sync emit in a, listener f another test file's",
    files: {
      "b.test.js": EXPORTS_F("emitted"),
      "a.test.js": `import { EventEmitter } from "node:events";\nimport { f } from "./b.test.js";\nconst e = new EventEmitter();\ne.on("x", f);\ne.emit("x");\n${A_TEST}`,
    },
    outcome: () => ({ refused: CALLED_FROM_NODE("emitted", "b\\.test\\.js", "node:\\S+") }),
  },
  // From re-review 2: under Bun a timer or promise job leaves nothing below another test file's
  // function, so it registers nowhere (product.md §8); under Node a timer's frame follows.
  {
    name: "setTimeout(f) in a, f another test file's",
    files: {
      "b.test.js": EXPORTS_F("timer_f"),
      "a.test.js": `import { f } from "./b.test.js";\nsetTimeout(f, 0);\nawait new Promise((resolve) => setTimeout(resolve, 0));\n${A_TEST}`,
    },
    outcome: (bun) => (bun ? { listed: { "a.test.js": ["a"] } } : { refusedLater: CALLED_FROM_NODE("timer_f", "b\\.test\\.js", "node:internal/timers") }),
  },
  {
    name: "then-chained async export in a's function",
    files: {
      "b.test.js": `${GEO_ONLY}\nexport const later = async () => {\n  await 0;\n  const c = claim(GEO, "chained", options, () => {});\n  return [c];\n};\n`,
      "a.test.js": `import { later } from "./b.test.js";\nconst go = () => later().then((x) => x);\nawait go();\n${A_TEST}`,
    },
    outcome: (bun) => (bun ? { listed: { "a.test.js": ["a"] } } : { refused: CALLED_FROM_A("chained") }),
  },
  {
    name: "vi.fn(f)() in a, f another test file's",
    files: {
      "b.test.js": EXPORTS_F("mocked"),
      "a.test.js": `import { vi } from "${VITEST_ENTRY}";\nimport { f } from "./b.test.js";\nvi.fn(f)();\n${A_TEST}`,
    },
    outcome: () => ({ refused: VITEST_OWN("mocked", "b\\.test\\.js", "/node_modules/vitest/dist/chunks/spy\\.[\\w-]+\\.js") }),
  },
  // A review's reproduction; a.test.js the only file collected. Bun without the module
  // runner loads both spellings as one module, so the collected file follows.
  {
    name: "a case-variant self-import called from a third file",
    include: ["a.test.js"],
    files: {
      "b.test.js": `${GEO_ONLY}\nimport { g as g2 } from "./B.test.js";\nexport const g = () => { const c = claim(GEO, "case_x", options, () => {}); return [c]; };\nexport const f = () => { const c = g2(); return [c]; };\n`,
      "a.test.js": `import { f } from "./b.test.js";\nf();\n${A_TEST}`,
    },
    outcome: (bun, runner) =>
      bun && !runner
        ? { refused: CALLED_FROM("case_x", "b\\.test\\.js", "a\\.test\\.js", true) }
        : { refused: CALLED_FROM("case_x", "B\\.test\\.js", "b\\.test\\.js", false) },
  },
];

// The helper module of the "callback a helper module calls" shape; a shape's own h.js replaces it.
const EACH = `export const each = (xs, cb) => xs.map((x) => cb(x));\n`;

const Q86_CASES = Q86_SHAPES.filter((shape) => appliesOn(ONE_OS, "ts/tests/integration/registration.test.ts", shape.name, process.platform)).flatMap((shape) =>
  CONFIGS.map((c) => ({ ...shape, config: c.name, test: c.test })),
);

const loadLog = (dir: string): string[] => {
  try {
    return readFileSync(join(dir, "load.log"), "utf8").trim().split("\n");
  } catch {
    return [];
  }
};

describe("another test file's frames (Q86 a)", () => {
  it.each(Q86_CASES)(
    "$name must defer while loading and be refused otherwise ($config)",
    ({ include, files, outcome, test }) => {
      const runner = !("experimental" in test);
      const isolate = !("isolate" in test) || test.isolate !== false;
      const dir = makeProject({
        "vitest.config.js": `export default { test: ${JSON.stringify({ include: include ?? ["**/*.test.{js,ts,cjs}"], ...test })} };\n`,
        "h.js": EACH,
        ...files,
      });
      const r = listDynamic(dir);
      const wanted = outcome(BUN, runner, isolate);
      const observed = {
        exit: r.code === 0 ? "zero" : "nonzero",
        refusal: /so it registers (?:in neither|nowhere)/.test(r.stderr),
        listed: byFile(r.listed ?? []),
      };
      if ("refused" in wanted) {
        expect(observed, r.stderr).toStrictEqual({ exit: "nonzero", refusal: true, listed: {} });
        expect(r.stderr).toMatch(wanted.refused);
        return;
      }
      if ("refusedLater" in wanted) {
        expect(observed, r.stderr).toStrictEqual({ exit: "zero", refusal: true, listed: {} });
        expect(r.stderr).toMatch(wanted.refusedLater);
        const run = vitest(dir, ["run"]);
        expect(run.code, run.stdout + run.stderr).not.toBe(0);
        expect(run.stdout + run.stderr).toMatch(wanted.refusedLater);
        return;
      }
      expect(observed, r.stderr).toStrictEqual({ exit: "zero", refusal: false, listed: wanted.listed });
      if (wanted.log === undefined) return;
      // b loaded while a was collected; for the .cjs file not run again, only then.
      const log = loadLog(dir);
      expect(log).toEqual(expect.arrayContaining([...wanted.log]));
      if (wanted.only === true) expect(log.filter((l) => l.startsWith("b.test.cjs@"))).toStrictEqual([...wanted.log]);
    },
    60_000,
  );
});
