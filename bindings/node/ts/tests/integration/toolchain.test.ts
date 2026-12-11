// The gate runs Node and Bun through `mise exec`, so they are the versions
// mise.toml pins: the Node suite (vitest.config.ts) on Node, the Bun suite
// (vitest.bun.config.ts, `bun --bun vitest`) on Bun. Each config names its
// runtime in NMAX_TEST_RUNTIME; these tests fail if another runs the suite
// (`bunx vitest` without `--bun` starts vitest's Node shebang), or if the
// child vitest runs the tests start run elsewhere.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, vitest } from "../support/child-vitest.js";
import { BUN } from "../support/runtime.js";

const pinned = (tool: string): string | undefined =>
  readFileSync(new URL("../../../../../mise.toml", import.meta.url), "utf8").match(new RegExp(`^${tool} = "([^"]+)"$`, "m"))?.[1];

type Runtime = { readonly runtime: string; readonly version: string | undefined };

const RUNNING: Runtime = BUN
  ? { runtime: "bun", version: process.versions["bun"] }
  : { runtime: "node", version: process.version.replace(/^v/, "") };

const CHILD = `import { test } from "${VITEST_ENTRY}";
import { writeFileSync } from "node:fs";
test("writes its runtime", () => {
  const bun = process.versions.bun;
  writeFileSync("runtime.json", JSON.stringify(bun === undefined ? { runtime: "node", version: process.version.replace(/^v/, "") } : { runtime: "bun", version: bun }));
});
`;

describe("the toolchain", () => {
  it("the suite must run on the runtime its config names, at the version mise.toml pins", () => {
    const named = process.env["NMAX_TEST_RUNTIME"];
    expect(named === "node" || named === "bun", `NMAX_TEST_RUNTIME is ${String(named)}`).toBe(true);
    const pin = pinned(named ?? "");
    expect(pin).toMatch(/^\d+\.\d+\.\d+$/);
    expect(RUNNING).toStrictEqual({ runtime: named, version: pin });
  });

  it("a child vitest the tests start must run its tests on the suite's runtime", () => {
    const dir = makeProject({ "vitest.config.js": "export default { test: { include: ['**/*.test.js'] } };\n", "a.test.js": CHILD });
    const r = vitest(dir, ["run"]);
    expect(r.code, r.stderr + r.stdout).toBe(0);
    expect(JSON.parse(readFileSync(join(dir, "runtime.json"), "utf8"))).toStrictEqual(RUNNING);
  }, 60_000);
});
