// Claim:    while vitest collects a test file, for a call made inside
//           another test file, nmax's reading of the structured call sites
//           (`stackFrames`, `callerOf`, `belowCaller`) finds that other file
//           as the declaring file, and the first call site after its run of
//           frames is: when the collected file calls the other file's
//           exported function at its top level, before or after a top-level
//           `await`, the collected file's; when the collected file imports
//           the other file and the call is made at the other file's top
//           level, not a call site of the collected file.
// Scope:    vitest 5.1.0 (`vitest list --no-staticParse`, default `forks`
//           pool), with the module runner, without it
//           (`experimental.viteModuleRunner: false`), and with `isolate:
//           false` in one worker; Node 26.13.0, and Bun 1.4.4 in the Bun
//           suite; darwin-arm64 (macOS 15), and linux-x64 and linux-arm64
//           (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen on
//           darwin-arm64 (Q110 a); `.test.js` files in a fixture project
//           under the system temp dir; the other test file is imported but
//           not itself collected; the reading is nmax's own, from
//           ts/dist/site.js. The exported function is written
//           `record(tag); return 1;`, which keeps its frame under both
//           runtimes in all three configs. Other forms can lose it under Bun:
//           one returning a call directly (tail-calls.claim.test.ts), and,
//           without the module runner, one written `const c = f(); return c;`
//           too; the call is then placed in the collected file itself
//           (registration.test.ts).
// Relied on by: ts/src/site.ts (`placement`, `place`): a declaration made in
//           a function another test file exports, called from the top level
//           of the file being collected, is refused naming both files (Q84
//           d, Q85 b); one made at the top level of a test file the
//           collected file imports isn't refused there, and registers in its
//           own file when that file is collected.
// Fails if: the declaring file is read as another frame's (the outermost,
//           vitest's): a probe's `caller` isn't b.test.js, and nothing about
//           b.test.js is read; or the suite isn't the collecting one: a
//           probe's `suite` isn't "collecting"; or the collected file's call
//           site isn't the next one (a native, microtask or loader frame
//           between, the site dropped): a call probe's `below` isn't
//           a.test.js, and the refusal never fires; or an import runs the
//           imported file's top level as a call from the importer's frame,
//           async or not: the import probe's `below` is a.test.js, and nmax
//           would refuse the supported import case.
//           Not modelled: a native frame (`[x].map(fn)`) or a non-test
//           helper module between the two files, where the next site isn't
//           the collected file's; an awaited async function of the other
//           file that declares after its own `await` (under Bun with the
//           module runner the collected file's site is next, and the
//           declaration is refused, registration.test.ts; under Node a
//           microtask frame is next; under Bun without the module runner no
//           site follows). What follows the other file's frames in those
//           shapes, and when it is loading, is loader-frames.claim.test.ts's
//           (Q86 a).
// Control:  the call probes, in the same run, show the collected file's site
//           next, the case the import clause rules out.
// Seen red (2026-12-09, after Q85 b), in all three configs, under Node and
//           under Bun: the declaring-file clause with ts/dist/site.js's
//           `callerOf` taking the outermost frame (`findLast`, a stand-in):
//           "expected 'init.CO4AB7HZ.js' to be 'b.test.js'" (Bun:
//           'module-evaluator.js' or 'a.test.js'); the collecting clause with
//           `currentSuite` reading `collectDuration` inverted (a stand-in):
//           "expected 'collected' to be 'collecting'"; the call clause read
//           from the import probe: "expected 'none' to be 'a.test.js'" (Bun
//           with the module runner: 'module-evaluator.js'); the after-`await`
//           call made through a native frame, `["call-after-await"].map(viaCall)`
//           (real): "expected 'none' to be 'a.test.js'"; the import clause
//           read from the call probe: "expected 'a.test.js' not to be
//           'a.test.js'".
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { NMAX, VITEST_ENTRY, listDynamic, makeProject } from "../support/child-vitest.js";

const SITE = NMAX.replace(/index\.js$/, "site.js");

// b.test.js: `record(tag)` writes probe-<tag>.json: nmax's reading of the
// declaring file and of the call site after its run, and the suite's state.
// Called at b's top level (the import probe) and through `viaCall`, which
// keeps its frame (see Scope).
const B = `
import { writeFileSync } from "node:fs";
import { belowCaller, callerOf, currentSuite, stackFrames } from "${SITE}";

const base = (path) => path.split("/").at(-1);
const record = (tag) => {
  const frames = stackFrames();
  const caller = callerOf(frames.map((f) => f.name));
  const below = belowCaller(frames, caller);
  writeFileSync(new URL("./probe-" + tag + ".json", import.meta.url), JSON.stringify({
    caller: caller.kind === "file" ? base(caller.path) : caller.frame,
    below: below.kind === "file" ? base(below.path) : below.kind,
    suite: currentSuite().kind,
  }));
};

record("import");
export const viaCall = (tag) => {
  record(tag);
  return 1;
};
`;

const A = `
import { test } from "${VITEST_ENTRY}";
import { viaCall } from "./b.test.js";

viaCall("call");
await Promise.resolve();
viaCall("call-after-await");
test("a", () => {});
`;

type Probe = { readonly caller: string; readonly below: string; readonly suite: string };

const read = (dir: string, tag: string): Probe => JSON.parse(readFileSync(join(dir, `probe-${tag}.json`), "utf8")) as Probe;

const RUNNERS = [
  { name: "with the module runner", test: {} },
  { name: "without the module runner", test: { experimental: { viteModuleRunner: false } } },
  { name: "with isolate: false in one worker", test: { isolate: false, maxWorkers: 1 } },
];

describe("the call site below another test file's frames", () => {
  it.each(RUNNERS)(
    "a call from the collected file's top level must show its site next, and an import must not ($name)",
    ({ test }) => {
      const config = `export default { test: ${JSON.stringify({ include: ["a.test.js"], ...test })} };\n`;
      const dir = makeProject({ "a.test.js": A, "b.test.js": B, "vitest.config.js": config });
      const r = listDynamic(dir);
      expect(r.code, r.stderr).toBe(0);
      const imported = read(dir, "import");
      const call = read(dir, "call");
      const afterAwait = read(dir, "call-after-await");
      for (const p of [imported, call, afterAwait]) {
        expect(p.caller).toBe("b.test.js");
        expect(p.suite).toBe("collecting");
      }
      expect(call.below).toBe("a.test.js");
      expect(afterAwait.below).toBe("a.test.js");
      expect(imported.below).not.toBe("a.test.js");
    },
    60_000,
  );
});
