// Claim:    while a test runs, its test context's `task.file.filepath` is an
//           absolute path that stats to the same (dev, ino) as the test file
//           vitest is running, also when the test's function was made in a
//           module in another directory that the test file imports; and its
//           directory is the test file's directory, not that module's; each
//           test file's own when two test files in different directories run
//           in one worker sharing that module (`isolate: false`).
// Scope:    vitest 5.1.0 (`vitest run`, default `forks` pool), Node 26.13.0,
//           darwin-arm64 (macOS 15), and linux-x64 and linux-arm64
//           (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen on
//           darwin-arm64 (Q110 a); with the module runner, without it
//           (`experimental.viteModuleRunner: false`), and with `isolate:
//           false` in one worker; `.test.js` and `.test.ts` files; two test
//           files, in tests/ and more/; a fixture project under the system
//           temp dir (a symlinked /var path).
// Relied on by: ts/src/index.ts (`source`'s generated tests): a source
//           claim's own repo is asked of git in the directory of
//           `task.file.filepath` (writer's call 11), the declaring file's,
//           since a declaration registers only in its declaring file.
// Fails if: the path names the module that made the test function (where
//           the code runs, not the file being run): the (dev, ino) and
//           directory assertions fail, since that module sits in `lib/`
//           and the test file in `tests/`; or the path is relative to the
//           project root (vitest's `task.file.name` is): the absolute-path
//           assertion fails; or, with the module shared across files, the
//           path is the first file's for the second: one file's (dev, ino)
//           assertion fails.
//           Not modelled: a test file reached through a symlink (the own
//           repo is asked of the directory either name gives, which git
//           resolves alike), and vitest's other pools (`threads` is an
//           assumption for the whole addon: `addon_loads_under_vitest_threads`).
// Control:  the helper module's own path, written by the same probe, must
//           stat to another file in another directory, so the assertions
//           can tell the two apart.
// Seen red (2026-12-08), in all six cases: the probe writing the helper's
//           own `import.meta.url` path for the test path (the plan's "a
//           path from an imported module"), failing on the (dev, ino)
//           assertion; the same world with the (dev, ino) assertion taken
//           out, failing on the directory assertion (`lib/` for `tests/`);
//           the probe writing `task.file.name`, failing on the
//           absolute-path assertion. The shared-module world (2026-12-08):
//           the probe keeping the first path it saw in a module-level
//           variable, red on the (dev, ino) assertion in the two `isolate:
//           false` cases only, the other four green (each file evaluates the
//           helper afresh there).
import { readFileSync, realpathSync, statSync } from "node:fs";
import { dirname, isAbsolute, join } from "node:path";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, vitest } from "../support/child-vitest.js";

// The test function, made in lib/helper.js: it writes the running test's
// `task.file.filepath` and the helper's own path to the file `out`.
const HELPER = `
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const own = fileURLToPath(import.meta.url);
export const probe = (out) => (ctx) => {
  writeFileSync(out, JSON.stringify({ path: ctx.task.file.filepath, own }));
};
`;

// Two test files in different directories, each probing to its own file.
const TEST_FILES = [
  { file: "tests/a", out: "probe-a.json" },
  { file: "more/b", out: "probe-b.json" },
] as const;

const testFile = (out: string): string =>
  `import { test } from "${VITEST_ENTRY}";\nimport { probe } from "../lib/helper.js";\n\ntest("t", probe(new URL("../${out}", import.meta.url)));\n`;

const files = (ext: "js" | "ts"): Record<string, string> => ({
  "lib/helper.js": HELPER,
  ...Object.fromEntries(TEST_FILES.map(({ file, out }) => [`${file}.test.${ext}`, testFile(out)])),
});

const RUNNERS = [
  { name: "with the module runner", test: {} },
  { name: "without the module runner", test: { experimental: { viteModuleRunner: false } } },
  { name: "with isolate: false in one worker", test: { isolate: false, maxWorkers: 1 } },
];

const CASES = RUNNERS.flatMap((r) => (["js", "ts"] as const).map((ext) => ({ ...r, ext })));

const sameFile = (a: string, b: string): boolean => {
  const x = statSync(a);
  const y = statSync(b);
  return x.dev === y.dev && x.ino === y.ino;
};

type Probe = { readonly path: unknown; readonly own: unknown };

describe("the running test's path", () => {
  it.each(CASES)(
    "task.file.filepath must name the running test file and its directory, not the module that made the test ($name, .$ext)",
    ({ test, ext }) => {
      const include = TEST_FILES.map(({ file }) => `${dirname(file)}/*.test.${ext}`);
      const config = `export default { test: ${JSON.stringify({ include, ...test })} };\n`;
      const dir = makeProject({ ...files(ext), "vitest.config.js": config });
      const r = vitest(dir, ["run"]);
      expect(r.code, r.stderr).toBe(0);
      for (const { file, out } of TEST_FILES) {
        const probe = JSON.parse(readFileSync(join(dir, out), "utf8")) as Probe;
        expect(typeof probe.path).toBe("string");
        expect(typeof probe.own).toBe("string");
        const path = probe.path as string;
        const own = probe.own as string;
        const running = join(dir, `${file}.test.${ext}`);
        expect(sameFile(own, join(dir, "lib/helper.js"))).toBe(true);
        expect(sameFile(own, running)).toBe(false);
        expect(isAbsolute(path)).toBe(true);
        expect(sameFile(path, running), `${file}: ${path}`).toBe(true);
        expect(realpathSync(dirname(path))).toBe(realpathSync(join(dir, dirname(file))));
      }
    },
    60_000,
  );
});
