// Claim:    in `vitest list --no-staticParse --json=<path>`'s listing, each
//           entry has the test's `name`, its `file` and its `projectName`;
//           a nested test's name is its `describe` titles and its own
//           joined by " > "; a test declared with `test.skip`, inside
//           `describe.skip`, behind `test.skipIf(true)` or declared with
//           `test.todo` isn't listed, nor are a file's other tests when it
//           has a `.only`; a test that calls `ctx.skip` while it runs, or
//           that a `beforeEach` skips, is listed; a file in two projects'
//           `include` is listed once per project, each entry with that
//           project's name and the same absolute file path.
// Scope:    vitest 5.1.0, Node 26.13.0, darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green
//           CI run, reds seen on darwin-arm64 (Q110 a); plain JS fixtures
//           under the system temp dir, `allowOnly: true` where `.only` is
//           used, the `forks` pool.
// Relied on by: ts/src/listing.ts and the `nmax-ratchet` bin (keys by file
//           and name, counts a key under several projects once, counts
//           names ending " > nmax_assumption", whose test calls `ctx.skip`);
//           the `nmax-real-guard` bin (its pre-run listing, and its post-run
//           count, needed because a `beforeEach` skip is still listed).
// Fails if: names are joined otherwise (" ", or the title alone): the nested
//           names in the exact listing differ; the listing keeps skipped,
//           todo or `.only`-excluded tests: the exact listing has extra
//           names; `ctx.skip` or `beforeEach`-skipped tests are left out
//           (the ratchet would count 0 assumptions; the guard's listing would
//           look like its run): the exact listing lacks them; one entry per
//           file whatever the projects, or no `projectName`: the two-project
//           listing has 3 entries, not 6, or lacks the names.
// Control:  positive claims: each listing succeeds (exit 0) and holds exactly
//           the names asserted.
// Seen red (2026-12-08), each by flipping the fixture: `inner` moved out
//           of `outer`: "inner > t" for "outer > inner > t"; `test.skip` in
//           place of `test` for `ctxskip`: the listing lacked it; the
//           `beforeEach` skip's describe made `describe.skip`: the listing
//           lacked `k > by_hook`; `skipped` declared with `test`, `ds` with
//           `describe`, `skipIf(false)`, `todo` as a plain test: each an
//           extra name; the `.only` removed: `c > nmax_real` listed; the
//           second project removed: 3 entries for 6 and no `two`; the
//           second project's file read as its base name (a stand-in for a
//           listing naming the file per project; not reachable in vitest):
//           the exact entries differed.
import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, listDynamic, makeProject } from "../support/child-vitest.js";

const SKIPS = `import { beforeEach, describe, test } from "${VITEST_ENTRY}";
describe("outer", () => { describe("inner", () => test("t", () => {})); test("u", () => {}); });
test.skip("skipped", () => {});
test("ctxskip", (ctx) => { ctx.skip("a note"); });
describe.skip("ds", () => test("in_ds", () => {}));
test.skipIf(true)("skipif", () => {});
test.todo("todo");
describe("k", () => { beforeEach((ctx) => { ctx.skip(); }); test("by_hook", () => {}); });
`;

const ONLY = `import { describe, test } from "${VITEST_ENTRY}";
describe("c", () => test("nmax_real", () => {}));
test.only("o", () => {});
`;

const names = (listed: readonly { readonly name: string }[] | undefined): string[] => (listed ?? []).map((t) => t.name).sort();

describe("vitest list --no-staticParse --json's entries", () => {
  it("nested names must join with ' > ', skip, skipIf, todo and describe.skip must be absent, ctx.skip and beforeEach skips listed", () => {
    const r = listDynamic(
      makeProject({ "vitest.config.js": `export default { test: { include: ["**/*.test.js"] } };\n`, "a.test.js": SKIPS }),
    );
    expect(r.code, r.stderr).toBe(0);
    expect(names(r.listed)).toStrictEqual(["ctxskip", "k > by_hook", "outer > inner > t", "outer > u"]);
  }, 60_000);

  it("a file with a .only must list only its .only tests", () => {
    const r = listDynamic(
      makeProject({ "vitest.config.js": `export default { test: { include: ["**/*.test.js"], allowOnly: true } };\n`, "b.test.js": ONLY }),
    );
    expect(r.code, r.stderr).toBe(0);
    expect(names(r.listed)).toStrictEqual(["o"]);
  }, 60_000);

  it("a file in two projects must be listed once per project, each entry with its file and projectName", () => {
    const r = listDynamic(
      makeProject({
        "vitest.config.js": `export default { test: { projects: [
  { test: { name: "one", include: ["**/*.test.js"] } },
  { test: { name: "two", include: ["**/*.test.js"] } },
] } };\n`,
        "a.test.js": `import { describe, test } from "${VITEST_ENTRY}";\ndescribe("d", () => test("t", () => {}));\ntest("u", () => {});\ntest("v", (ctx) => ctx.skip());\n`,
      }),
    );
    expect(r.code, r.stderr).toBe(0);
    const file = r.listed?.[0]?.file ?? "";
    expect(file).toMatch(/^\/.*\/a\.test\.js$/);
    const entries = (r.listed ?? []).map((t) => [t.projectName, t.name, t.file]);
    expect(entries.sort()).toStrictEqual([
      ["one", "d > t", file],
      ["one", "u", file],
      ["one", "v", file],
      ["two", "d > t", file],
      ["two", "u", file],
      ["two", "v", file],
    ]);
  }, 60_000);
});
