// Claim:    under vitest's module runner, the `.stack` text of an Error made
//           in a `.ts` test file names, in its frame for that file, the
//           file's absolute path and the `.ts` source's line and column,
//           though the code that runs is transformed and sits elsewhere
//           (here moved down by an enum). Without the module runner the
//           frame names the file as a `file://` URL with a `?vitest=<n>`
//           query; under Bun, as `<anonymous> (<absolute path>:<line>:<col>)`
//           at the source's line (JSC's column is the constructor name's).
// Scope:    vitest 5.1.0 (default config, and `experimental.viteModuleRunner:
//           false`), Node 26.13.0, and Bun 1.4.4 in the Bun suite,
//           darwin-arm64 (macOS 15), and linux-x64 and linux-arm64
//           (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen on
//           darwin-arm64 (Q110 a); a child vitest run on a `.ts` fixture.
//           Without the module runner Node strips the types in place, so the
//           running code's positions are the source's and nothing here can
//           tell a mapped position from a raw one: seen to be the source's
//           (2026-12-08), not claimed.
// Relied on by: a run's place and an assertion's site (ts/src/thrown.ts):
//           both are read from the first frame outside nmax in a `.stack`
//           text, with `file://`, `?…` and `#…` stripped, so a red report
//           and the site note name the consumer's `.ts` line (writer's
//           calls 10 and 18).
// Fails if: vitest's source maps don't reach `.stack` (the frame gives the
//           transformed code's line, not the source's),
//           or the frame names the file another way (a URL under the module
//           runner, a bare path without it): the place parser would name
//           another line or no file.
// Control:  the raw call site of the same line, read through structured
//           call sites (no source map), is on another line, so the fixture's
//           transform does move the code.
// Seen red (2026-12-08): the source-position assertion against the raw call
//           site's line (the transformed code's); the URL assertion against the
//           module runner's frame (a bare path). Under Bun (2026-12-08): the
//           Node form checked without the module runner (the frame was
//           "    at <anonymous> (/private/var/…/a.test.ts:15:22)"); the Bun
//           form at the source's column ("expected false to be true").
import { readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, vitest } from "../support/child-vitest.js";
import { onRuntime } from "../support/runtime.js";

const LINE = `  const mapped = new Error("here").stack!.split("\\n")[1]; const raw = rawSite();`;

const fixture = (withEnum: boolean): string => `import { test } from "${VITEST_ENTRY}";
import { writeFileSync } from "node:fs";
${withEnum ? "enum Colour {\n  Red,\n  Green,\n  Blue,\n}\n" : ""}const rawSite = (): string => {
  const p = Error.prepareStackTrace;
  Error.prepareStackTrace = (_e, s) => s;
  try {
    const s = new Error().stack as unknown as NodeJS.CallSite[];
    return String(s[1]?.getLineNumber());
  } finally {
    Error.prepareStackTrace = p;
  }
};
test("where", () => {
  const typed: { readonly colour: number } = { colour: ${withEnum ? "Colour.Blue" : "2"} };
${LINE}
  writeFileSync("where.json", JSON.stringify({ mapped, raw, typed }));
});
`;

type Where = { readonly mapped: string; readonly raw: string };

const where = (moduleRunner: boolean): { readonly dir: string; readonly line: number; readonly found: Where } => {
  const source = fixture(moduleRunner);
  const dir = makeProject({
    "vitest.config.js": `export default { test: { include: ["**/*.test.ts"]${moduleRunner ? "" : ", experimental: { viteModuleRunner: false }"} } };\n`,
    "a.test.ts": source,
  });
  const r = vitest(dir, ["run"]);
  expect(r.code, r.stderr + r.stdout).toBe(0);
  const line = source.split("\n").indexOf(LINE) + 1;
  expect(line).toBeGreaterThan(0);
  return { dir: realpathSync(dir), line, found: JSON.parse(readFileSync(join(dir, "where.json"), "utf8")) as Where };
};

const COLUMN = LINE.indexOf("new Error") + 1;

describe("a .ts test file's stack", () => {
  it("under the module runner a .stack frame must name the absolute path and the .ts source's line and column", () => {
    const { dir, line, found } = where(true);
    expect(found.raw).not.toBe(String(line));
    expect(found.mapped).toBe(`    at ${join(dir, "a.test.ts")}:${line}:${COLUMN}`);
  }, 60_000);

  it("without the module runner a .stack frame must name the file as a file:// URL with a ?vitest= query, under Bun as its absolute path at the source's line", () => {
    const { dir, line, found } = where(false);
    const url = `file://${join(dir, "a.test.ts")}`.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const node = new RegExp(`^    at ${url}\\?vitest=\\d+:\\d+:\\d+$`);
    // JSC's column for `new Error(…)` is the constructor name's, past `new `.
    const bun = `    at <anonymous> (${join(dir, "a.test.ts")}:${line}:${COLUMN + "new ".length})`;
    expect(onRuntime({ node: node.test(found.mapped), bun: found.mapped === bun }), found.mapped).toBe(true);
  }, 60_000);
});
