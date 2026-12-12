// Claim:    at a test file's top level while vitest collects it, the first
//           V8 structured call site outside nmax gives, through
//           `getFileName()` (an absolute path under vite's module runner; a
//           `file://` URL with a `?vitest=` query without it, under Bun an
//           absolute path there too) with
//           `file://`, `?…` and `#…` stripped and the result stat'ed, the
//           same (dev, ino) as `TestRunner.getCurrentSuite().file.filepath`,
//           with the module runner, without it
//           (`experimental.viteModuleRunner: false`), and with `isolate:
//           false` in one worker, for `.test.js` and `.test.ts` files; at the
//           top level of a module that test file imports, it doesn't.
// Scope:    vitest 5.1.0 (`vitest list --no-staticParse`, default `forks`
//           pool), Node 26.13.0 (its own type stripping for `.ts` without the
//           module runner), and Bun 1.4.4 in the Bun suite (JSC's V8-style
//           call sites; its own transpiler without the module runner),
//           darwin-arm64 (macOS 15), and linux-x64 and linux-arm64
//           (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen on
//           darwin-arm64 (Q110 a); a fixture project under the system temp
//           dir (a symlinked /var path on macOS, /tmp on Linux); the reading
//           is nmax's own
//           (`stackFrames`, `callerOf`, `currentSuite` from ts/dist/site.js).
// Relied on by: ts/src/site.ts (`callerOf`, `place`): a claim or assumption
//           registers its tests only in the file that declares it.
// Fails if: the call site names another file than the one being collected
//           (the importing file, a library frame), or the suite names a file
//           other than the one evaluating: the top-level probe's `same` is
//           false; or the suite follows whatever file runs code, so an
//           imported module also matches: the imported probe's `same` is
//           true; or the raw form differs from the one stated (a module id
//           that isn't a path, a compiled `.js` name for a `.ts` file, no
//           query to strip).
//           Not modelled: a call site with no file name (eval), which
//           registration.test.ts covers as a refusal; a test file reached
//           through a symlink, also registration.test.ts's.
// Control:  the imported module's probe, in the same run, must differ.
// Seen red (2026-12-08), each clause against the other probe's or the other
//           runner's result: the top-level `same` read from the imported
//           probe (false), and the imported frame and `same` from the
//           top-level probe, in all six cases; each runner's raw form
//           checked against the other runner's. Under Bun (2026-12-08): the
//           Node form checked without the module runner ("expected
//           '/private/var/…/a.test.ts' to match /^file:\/\/\/…\?vitest=…/");
//           a call site that loses its frame is tail-calls.claim.test.ts's.
//
// Claim:    `Error.prepareStackTrace`, set to `(_error, sites) => sites`,
//           makes `new Error().stack` the array of V8 structured call sites,
//           each with `getFileName()`, at a fixture's top level under vitest,
//           in the same runs as the claim above.
// Scope:    as above; `Error.stackTraceLimit` set to Infinity by nmax.
// Relied on by: ts/src/site.ts (`stackFrames`).
// Fails if: the hook is ignored (V8 formats the stack as a string): the
//           probe throws "sites.map is not a function", the fixture's
//           collection fails, and each case fails on the listing's exit code.
// Control:  the same probe, hook set, writes its file names (the claim above).
// Seen red (2026-12-08): ts/dist/site.js with the hook not set, every case
//           failed on the exit code (TypeError: sites.map is not a function),
//           under Node and under Bun (Bun's text: "TypeError: sites.map is not
//           a function. (In 'sites.map((site) => …)', 'sites.map' is
//           undefined)").
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { NMAX, VITEST_ENTRY, listDynamic, makeProject } from "../support/child-vitest.js";
import { onRuntime } from "../support/runtime.js";

const SITE = NMAX.replace(/index\.js$/, "site.js");

// Writes probe-<tag>.json: nmax's own reading (ts/dist/site.js) of the
// declaring frame and of the current suite, at the top level of the module
// that runs it.
const probe = (tag: string, ext: "js" | "ts"): string => `
import { writeFileSync } from "node:fs";
import { callerOf, currentSuite, stackFrames, strippedPath } from "${SITE}";

const tag${ext === "ts" ? ": string" : ""} = "${tag}";
const names = stackFrames().map((f) => f.name);
const caller = callerOf(names);
const suite = currentSuite();
const raw = caller.kind === "file" ? names.find((n) => n !== undefined && strippedPath(n) === caller.path) : undefined;
const same = caller.kind === "file" && suite.kind === "collecting" && suite.id !== undefined
  && suite.id.dev === caller.id.dev && suite.id.ino === caller.id.ino;
writeFileSync(new URL("./probe-" + tag + ".json", import.meta.url), JSON.stringify({
  raw,
  frame: caller.kind === "file" ? caller.path.split("/").at(-1) : caller.frame,
  suite: suite.kind,
  same,
}));
`;

const files = (ext: "js" | "ts"): Record<string, string> => ({
  [`imported.${ext}`]: probe("imported", ext),
  [`a.test.${ext}`]: `import { test } from "${VITEST_ENTRY}";\nimport "./imported.${ext}";\n${probe("top", ext)}\ntest("t", () => {});\n`,
});

type Probe = { readonly raw: string | undefined; readonly frame: string; readonly suite: string; readonly same: boolean };

const read = (dir: string, tag: string): Probe => JSON.parse(readFileSync(join(dir, `probe-${tag}.json`), "utf8")) as Probe;

const RUNNERS = [
  { name: "with the module runner", test: {}, raw: (ext: string) => new RegExp(`^/.*/a\\.test\\.${ext}$`) },
  {
    name: "without the module runner",
    test: { experimental: { viteModuleRunner: false } },
    raw: (ext: string) =>
      onRuntime({ node: new RegExp(`^file:///.*/a\\.test\\.${ext}\\?vitest=\\d+$`), bun: new RegExp(`^/.*/a\\.test\\.${ext}$`) }),
  },
  { name: "with isolate: false in one worker", test: { isolate: false, maxWorkers: 1 }, raw: (ext: string) => new RegExp(`^/.*/a\\.test\\.${ext}$`) },
];

const CASES = RUNNERS.flatMap((r) => (["js", "ts"] as const).map((ext) => ({ ...r, ext })));

describe("the declaring file", () => {
  it.each(CASES)(
    "the first call site outside nmax must stat to the collected test file at its top level, and not in a module it imports ($name, .$ext)",
    ({ test, raw, ext }) => {
      const config = `export default { test: ${JSON.stringify({ include: [`**/*.test.${ext}`], ...test })} };\n`;
      const dir = makeProject({ ...files(ext), "vitest.config.js": config });
      const r = listDynamic(dir);
      expect(r.code, r.stderr).toBe(0);
      const top = read(dir, "top");
      const imported = read(dir, "imported");
      expect(top.raw).toMatch(raw(ext));
      expect(top.suite).toBe("collecting");
      expect(top.frame).toBe(`a.test.${ext}`);
      expect(top.same).toBe(true);
      expect(imported.suite).toBe("collecting");
      expect(imported.frame).toBe(`imported.${ext}`);
      expect(imported.same).toBe(false);
    },
    60_000,
  );
});
