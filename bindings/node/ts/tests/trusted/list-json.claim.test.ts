// Claim:    `vitest list --no-staticParse --json=<path>` writes the listing
//           to <path>.
// Scope:    vitest 5.1.0, Node 26.13.0, darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green
//           CI run, reds seen on darwin-arm64 (Q110 a); a plain JS fixture
//           under the system temp dir; <path> in a fresh temp directory,
//           given as the last argument. The listing's shape (`describe >
//           test` names, absolute file paths) is not claimed here: the
//           registration tests assert exact names and would fail on another
//           shape; T6 claims the nested name.
// Relied on by: ts/tests/support/child-vitest.ts's `listDynamic`, which the
//           registration and trusted tests read (T3, T5), and T6's ratchet
//           and guard (writer's call 16).
// Fails if: vitest takes `--json=<path>` as the bare `--json` (the listing on
//           stdout, no file), so the file read finds nothing.
// Control:  a positive claim: the file holds a JSON list of the fixture's
//           two tests.
// Seen red (2026-12-08): the same run with the bare `--json` (stdout) left no
//           file at <path>, failing the existence assertion.
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { describe, expect, it, onTestFinished } from "vitest";

import { VITEST_ENTRY, makeProject, vitest } from "../support/child-vitest.js";

describe("vitest list --json=<path>", () => {
  it("vitest list must write its listing to the path given with --json=", () => {
    const dir = makeProject({
      "vitest.config.js": `export default { test: { include: ["**/*.test.js"] } };\n`,
      "a.test.js": `import { describe, test } from "${VITEST_ENTRY}";\ndescribe("group", () => test("inner", () => {}));\ntest("outer", () => {});\n`,
    });
    const outDir = mkdtempSync(join(tmpdir(), "nmax-t3-json-"));
    onTestFinished(() => rmSync(outDir, { recursive: true, force: true }));
    const out = join(outDir, "list.json");
    const r = vitest(dir, ["list", "--no-staticParse", `--json=${out}`]);
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(out)).toBe(true);
    const listed = JSON.parse(readFileSync(out, "utf8")) as unknown[];
    expect(listed).toHaveLength(2);
  }, 60_000);
});
