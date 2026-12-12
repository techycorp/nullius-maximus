// Claim:    a failed matcher of vitest's `expect` throws a non-null object
//           whose `name` is "AssertionError", and so do `node:assert`'s
//           `ok` and `strictEqual`; a `toMatchInlineSnapshot` mismatch and
//           an `expect.extend` matcher's failure throw objects whose `name`
//           is "Error".
// Scope:    vitest 5.1.0 (its `expect`, chai 6.3.0 underneath), Node 26.13.0,
//           and Bun 1.4.4 (its own `node:assert`) in the Bun suite,
//           darwin-arm64 (macOS 15), and linux-x64 and linux-arm64
//           (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen on
//           darwin-arm64 (Q110 a), `forks`; the snapshot and `expect.extend`
//           cases in a child vitest run on a plain JS fixture (a caught
//           snapshot mismatch still counts as a failed snapshot in its run).
// Relied on by: the runner's classification under Q79 b
//           (ts/src/thrown.ts `isAssertionError`): a throw inside
//           `t.clause` or `t.asserting` is an assertion failure exactly when
//           the thrown value's `name` is "AssertionError"; product.md §8's
//           row that snapshot and `expect.extend` failures inside a clause
//           error the run.
// Fails if: vitest's or node's assertion errors carry another name (e.g.
//           "Error"): every assertion failure inside a clause would error
//           the run, and the expect and assert assertions fail; or snapshot
//           and `expect.extend` failures are named "AssertionError": §8's
//           row would be wrong, and the names file differs.
// Control:  the same name check gives "Error" for `new Error()`, so it reads
//           the name, not a constant.
// Seen red (2026-12-08): each `AssertionError` assertion run against
//           `new Error()` ("expected 'Error' to be 'AssertionError'"); the
//           names file's assertion against ["snapshot AssertionError",
//           "extend AssertionError"]. Under Bun (2026-12-08): `node:assert`'s
//           `ok` assertion run against `new Error()` ("expected 'Error' to be
//           'AssertionError'").
import assert from "node:assert";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, vitest } from "../support/child-vitest.js";

/** What `f` threw, or a marker that it threw nothing. */
const thrownBy = (f: () => unknown): unknown => {
  try {
    f();
  } catch (e) {
    return e;
  }
  return "nothing thrown";
};

const nameOf = (value: unknown): unknown =>
  typeof value === "object" && value !== null ? (value as { name?: unknown }).name : `not an object: ${String(value)}`;

const OTHER_NAMES = `import { test, expect } from "${VITEST_ENTRY}";
import { appendFileSync } from "node:fs";
const log = (s) => appendFileSync("names.txt", s + "\\n");
const nameOf = (f) => { try { f(); } catch (e) { return typeof e === "object" && e !== null ? String(e.name) : "a primitive"; } return "nothing thrown"; };
test("names", () => {
  log("snapshot " + nameOf(() => expect(1).toMatchInlineSnapshot(\`2\`)));
  expect.extend({ toBeX: () => ({ pass: false, message: () => "not x" }) });
  log("extend " + nameOf(() => expect(1).toBeX()));
});
`;

describe("assertion errors", () => {
  it("vitest's expect and node:assert must throw values named AssertionError", () => {
    expect(nameOf(new Error())).toBe("Error");
    expect(nameOf(thrownBy(() => expect(1).toBe(2)))).toBe("AssertionError");
    expect(nameOf(thrownBy(() => expect({ a: 1 }).toStrictEqual({ a: 2 })))).toBe("AssertionError");
    expect(nameOf(thrownBy(() => assert.ok(false)))).toBe("AssertionError");
    expect(nameOf(thrownBy(() => assert.strictEqual(1, 2)))).toBe("AssertionError");
  });

  it("a snapshot mismatch and an expect.extend failure must throw values named Error", () => {
    const dir = makeProject({
      "vitest.config.js": "export default { test: { include: ['**/*.test.js'] } };\n",
      "a.test.js": OTHER_NAMES,
    });
    const r = vitest(dir, ["run"]);
    const names = join(dir, "names.txt");
    expect(existsSync(names), r.stderr + r.stdout).toBe(true);
    expect(readFileSync(names, "utf8").split("\n").filter(Boolean)).toStrictEqual(["snapshot Error", "extend Error"]);
  }, 60_000);
});
