// A source claim's generated `nmax_real` (T7), in child vitest runs with
// `NMAX_REAL=1` from the fixture's `test.env`, importing nmax's committed
// ts/dist and its shipped addon (production fetching: https only). Each
// fixture starts a local TCP server at its top level that speaks no TLS, so
// the real tier's fetch fails without leaving the machine: the run is the
// real tier's, which the fast tier (URL rules and git only) never fetches.
// The fixture directories are in no git repository.
import { realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { NMAX, VITEST_ENTRY, makeProject, runJson } from "../support/child-vitest.js";

// git as nmax runs it, its global and system config replaced and stopped at
// the temp dir, so no repository above a fixture names an own repo.
const GIT_ENV = {
  GIT_CONFIG_GLOBAL: "/dev/null",
  GIT_CONFIG_NOSYSTEM: "1",
  GIT_CEILING_DIRECTORIES: realpathSync(tmpdir()),
};

const HEADER = "the docs say so\n  scope: a fixture\n  version: any";

/** A test file whose server answers each connection with `onConnection`'s body, and one source claim on it. */
const fixture = (onConnection: string, options: string): string => `
import { createServer } from "node:net";
import { source } from "${NMAX}";

const server = createServer(${onConnection});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
server.unref();
const { port } = server.address();

source("docs_say_so", {
  about: "toy:docs",
  statement: "the docs say so",
  scope: "a fixture",
  version: "any",
  sources: [{ url: \`https://127.0.0.1:\${port}/docs\`, quote: "the words" }],
  ${options}
});
`;

const project = (test: string): string =>
  makeProject({
    "vitest.config.js": `export default { test: ${JSON.stringify({ include: ["*.test.js"], env: { NMAX_REAL: "1" } })} };\n`,
    "s.test.js": test,
  });

describe("a source claim's nmax_real", () => {
  it("nmax_real must run the real tier: a fetch that fails is red with the header, and the block shows it on stderr", () => {
    const r = runJson(project(fixture("(socket) => socket.destroy()", "")), ["--reporter=default"]);
    const real = r.tests?.find((t) => t.fullName === "docs_say_so nmax_real");
    const fast = r.tests?.find((t) => t.fullName === "docs_say_so nmax_fast");
    expect(r.tests, r.stderr).toHaveLength(2);
    expect(fast?.status).toBe("passed");
    expect(real?.status).toBe("failed");
    expect(real?.failureMessages[0]).toContain(`NmaxRed: ${HEADER}\nthe claim's evidence doesn't hold:`);
    expect(`${r.stdout}\n${r.stderr}`).toMatch(
      /\n {2}source 1: https:\/\/127\.0\.0\.1:\d+\/docs\n {4}quote: "the words"\n {4}fetch failed at https:\/\/127\.0\.0\.1:\d+\/docs: /,
    );
  }, 60_000);

  it("source must give its generated tests its timeout", () => {
    // The server holds each connection 2 s without a byte, then drops it:
    // the fetch outlasts the 300 ms timeout but not vitest's 5 s default.
    const hold = "(socket) => setTimeout(() => socket.destroy(), 2000)";
    const r = runJson(project(fixture(hold, "timeout: 300,")));
    const real = r.tests?.find((t) => t.fullName === "docs_say_so nmax_real");
    expect(r.tests, r.stderr).toHaveLength(2);
    expect(real?.status).toBe("failed");
    expect(real?.failureMessages[0]).toContain("Test timed out in 300ms");
  }, 60_000);
});

// A green real tier needs a page that holds the quote, which the shipped
// addon (https only, real certificates) can't fetch from this machine. So
// this fixture swaps the dist's `binding.sourceReal`, before importing
// nmax, for the test addon's `sourceRealLocal` (support/test-addon.ts),
// which fetches a GitHub source's raw file from the fixture's local HTTP
// server: everything else, the generated test and its printing, is the
// dist's own.
const NATIVE_JS = fileURLToPath(new URL("native.js", NMAX));
// The test addon through its checked loader, so a stale one is refused here too.
const TEST_ADDON_LOADER = new URL("../support/test-addon.ts", import.meta.url).href;
const SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74";

const GREEN = `
import { createServer } from "node:http";
import { vi } from "${VITEST_ENTRY}";

const server = createServer((req, res) => {
  res.writeHead(200, { "Content-Type": "text/plain", Connection: "close" });
  res.end("one\\nthe words\\nthree");
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
server.unref();
const rawBase = "http://127.0.0.1:" + server.address().port;
const { testAddon: local } = await import("${TEST_ADDON_LOADER}");

vi.doMock(${JSON.stringify(NATIVE_JS)}, async (importOriginal) => {
  const real = await importOriginal();
  return { ...real, binding: { ...real.binding, sourceReal: (claim, dir) => local.sourceRealLocal(claim, dir, rawBase) } };
});
const { source } = await import("${NMAX}");

source("docs_say_so", {
  about: "github:o/r",
  statement: "the docs say so",
  scope: "a fixture",
  version: "any",
  sources: [{ url: "https://github.com/o/r/blob/${SHA}/src/x.txt", quote: "the words" }],
});
`;

describe("a source claim's green nmax_real", () => {
  it("nmax_real must print the block on stderr when green too", () => {
    const r = runJson(project(GREEN), ["--reporter=default"], GIT_ENV);
    const real = r.tests?.find((t) => t.fullName === "docs_say_so nmax_real");
    expect(r.tests, r.stderr).toHaveLength(2);
    expect(real?.status).toBe("passed");
    expect(r.stderr).toMatch(
      new RegExp(
        `\\n {2}source 1: https://github\\.com/o/r/blob/${SHA}/src/x\\.txt\\n {4}fetched as http://127\\.0\\.0\\.1:\\d+/o/r/${SHA}/src/x\\.txt\\n {4}quote: "the words"\\n {4}found once, at https://github\\.com/o/r/blob/${SHA}/src/x\\.txt#L2\\n`,
      ),
    );
  }, 60_000);
});
