// A source claim's generated tests (T7), in child vitest runs on fixture
// projects importing nmax's committed ts/dist: `nmax_fast` refuses a source
// into the own repo of the git repository holding the declaring file, with
// no network; `nmax_real` is registered only under `NMAX_REAL=1`. git runs
// as nmax runs it, its global and system config replaced (as the Rust
// suite's tempgit does), so the user's `insteadOf` rules can't change the
// answer.
import { spawnSync } from "node:child_process";
import { realpathSync } from "node:fs";
import { tmpdir } from "node:os";

import { describe, expect, it } from "vitest";

import { NMAX, byFile, listDynamic, makeProject, runJson } from "../support/child-vitest.js";

const SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74";

const GIT_ENV = {
  GIT_CONFIG_GLOBAL: "/dev/null",
  GIT_CONFIG_NOSYSTEM: "1",
  GIT_CEILING_DIRECTORIES: realpathSync(tmpdir()),
};

/** Runs isolated git in `dir`, which must succeed. */
const git = (dir: string, args: readonly string[]): void => {
  const r = spawnSync("git", args, { cwd: dir, env: { ...process.env, ...GIT_ENV }, encoding: "utf8" });
  expect(r.status, r.stderr).toBe(0);
};

// Two source claims in tests/, one quoting a file in github.com/o/r, one
// in github.com/o/r2.
const CLAIMS = `
import { exact, source } from "${NMAX}";

const options = (repo) => ({
  about: "github:" + repo,
  statement: "the file says so",
  scope: "a fixture",
  version: exact("${SHA}"),
  sources: [{ url: "https://github.com/" + repo + "/blob/${SHA}/x.rs", quote: "the words" }],
});

source("into_own", options("o/r"));
source("elsewhere", options("o/r2"));
`;

const HEADER = `the file says so\n  scope: a fixture\n  version: exact("${SHA}")`;

const project = (env: Record<string, string> = {}): string =>
  makeProject({
    "vitest.config.js": `export default { test: ${JSON.stringify({ include: ["tests/*.test.js"], env })} };\n`,
    "tests/sources.test.js": CLAIMS,
  });

describe("a source claim's nmax_fast", () => {
  it("nmax_fast must refuse a source into the own repo, asked of git in the declaring file's repository, and pass one elsewhere", () => {
    const dir = project();
    git(dir, ["init", "-q"]);
    git(dir, ["remote", "add", "origin", "git@github.com:o/r.git"]);
    const r = runJson(dir, [], GIT_ENV);
    const own = r.tests?.find((t) => t.fullName === "into_own nmax_fast");
    const elsewhere = r.tests?.find((t) => t.fullName === "elsewhere nmax_fast");
    expect(r.tests, r.stderr).toHaveLength(2);
    expect(elsewhere?.status).toBe("passed");
    expect(own?.status).toBe("failed");
    expect(own?.failureMessages[0]).toContain(
      `NmaxRed: ${HEADER}\nthe claim's sources break a rule:\n  source 1 points into this claim's own repo (github.com/o/r): evidence we wrote ourselves is circular; write a test, or declare an assumption`,
    );
  }, 60_000);

  it("nmax_fast must refuse nothing where the declaring file is in no repository", () => {
    const r = runJson(project(), [], GIT_ENV);
    expect(r.tests, r.stderr).toHaveLength(2);
    expect(r.tests?.map((t) => t.status)).toStrictEqual(["passed", "passed"]);
  }, 60_000);
});

// The declaring file sits in sub/, its own repository (origin o/sub), inside
// the project's repository (origin o/root), where vitest runs: the own
// repo is the declaring file's, not the working directory's.
const NESTED = `
import { exact, source } from "${NMAX}";

const options = (repo) => ({
  about: "github:" + repo,
  statement: "the file says so",
  scope: "a fixture",
  version: exact("${SHA}"),
  sources: [{ url: "https://github.com/" + repo + "/blob/${SHA}/x.rs", quote: "the words" }],
});

source("into_sub", options("o/sub"));
source("into_root", options("o/root"));
`;

describe("a source claim's own repo", () => {
  it("nmax_fast must ask git in the declaring file's directory, not vitest's working directory", () => {
    const dir = makeProject({
      "vitest.config.js": `export default { test: ${JSON.stringify({ include: ["sub/tests/*.test.js"] })} };\n`,
      "sub/tests/s.test.js": NESTED,
    });
    git(dir, ["init", "-q"]);
    git(dir, ["remote", "add", "origin", "git@github.com:o/root.git"]);
    git(`${dir}/sub`, ["init", "-q"]);
    git(`${dir}/sub`, ["remote", "add", "origin", "git@github.com:o/sub.git"]);
    const r = runJson(dir, [], GIT_ENV);
    const sub = r.tests?.find((t) => t.fullName === "into_sub nmax_fast");
    const root = r.tests?.find((t) => t.fullName === "into_root nmax_fast");
    expect(r.tests, r.stderr).toHaveLength(2);
    expect(root?.status).toBe("passed");
    expect(sub?.status).toBe("failed");
    expect(sub?.failureMessages[0]).toContain("source 1 points into this claim's own repo (github.com/o/sub)");
  }, 60_000);
});

describe("a source claim's registration", () => {
  it("source must register nmax_real only when the project's test.env sets NMAX_REAL to 1", () => {
    const fast = listDynamic(project());
    const real = listDynamic(project({ NMAX_REAL: "1" }));
    expect(fast.code, fast.stderr).toBe(0);
    expect(real.code, real.stderr).toBe(0);
    expect(byFile(fast.listed ?? [])).toStrictEqual({ "sources.test.js": ["elsewhere > nmax_fast", "into_own > nmax_fast"] });
    expect(byFile(real.listed ?? [])).toStrictEqual({
      "sources.test.js": ["elsewhere > nmax_fast", "elsewhere > nmax_real", "into_own > nmax_fast", "into_own > nmax_real"],
    });
  }, 60_000);
});
