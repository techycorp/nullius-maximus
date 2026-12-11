// The listing's logic behind `nmax-ratchet` and `nmax-real-guard` (writer's
// call 16): reading `vitest list --json`'s file, one name per (file, name)
// key across projects, every listed real-tier test matched to a result
// that passed or failed, and the bins' arguments.
import { describe, expect, it } from "vitest";

import {
  type Entry,
  type TestOutcome,
  judgeRealRun,
  parseArgs,
  readListing,
  readResults,
  realTests,
  shardGiven,
  uniqueNames,
} from "../../src/listing.js";

const entry = (file: string, name: string, projectName?: string): Entry => ({ file, name, ...(projectName === undefined ? {} : { projectName }) });

describe("uniqueNames", () => {
  it("uniqueNames must keep a file's test once across projects, and the same name in two files twice", () => {
    expect(
      uniqueNames([
        entry("/p/a.test.ts", "q > nmax_assumption", "fast"),
        entry("/p/a.test.ts", "q > nmax_assumption", "real"),
        entry("/p/b.test.ts", "q > nmax_assumption", "fast"),
        entry("/p/a.test.ts", "c > nmax_fast", "fast"),
        entry("/p/a.test.ts", "c > nmax_fast", "real"),
        entry("/p/a.test.ts", "c > nmax_real", "real"),
      ]),
    ).toStrictEqual(["q > nmax_assumption", "q > nmax_assumption", "c > nmax_fast", "c > nmax_real"]);
  });

  // Every list of up to three entries over two files, two names and two
  // projects (585 lists), against an independent statement: the number of
  // distinct (file, name) pairs, each name kept once per pair.
  it("uniqueNames must give one name per distinct (file, name) pair, for every list of up to three entries", () => {
    const pool = ["/a", "/b"].flatMap((f) => ["x", "y"].flatMap((n) => ["one", "two"].map((p) => entry(f, n, p))));
    const lists: Entry[][] = [[]];
    for (let size = 1; size <= 3; size++) {
      for (const prefix of lists.filter((l) => l.length === size - 1)) lists.push(...pool.map((e) => [...prefix, e]));
    }
    expect(lists).toHaveLength(1 + 8 + 64 + 512);
    for (const list of lists) {
      const pairs = new Set(list.map((e) => JSON.stringify([e.file, e.name])));
      const names = uniqueNames(list);
      expect(names).toHaveLength(pairs.size);
      expect(names.sort()).toStrictEqual([...pairs].map((p) => (JSON.parse(p) as string[])[1]).sort());
    }
  });
});

describe("readListing", () => {
  it("readListing must read vitest's entries, projectName optional", () => {
    expect(readListing('[{"name":"a > b","file":"/p/a.test.ts","projectName":"fast"},{"name":"c","file":"/p/c.test.ts"}]')).toStrictEqual({
      ok: true,
      value: [entry("/p/a.test.ts", "a > b", "fast"), entry("/p/c.test.ts", "c")],
    });
    expect(readListing("[]")).toStrictEqual({ ok: true, value: [] });
  });

  it.each([
    { text: "not json", why: "isn't JSON" },
    { text: '{"name":"a"}', why: "isn't a list" },
    { text: '[{"name":"a"}]', why: "entry 0 has no file" },
    { text: '[{"file":"/a"}]', why: "entry 0 has no name" },
    { text: '[{"name":"a","file":"/a"},{"name":3,"file":"/a"}]', why: "entry 1 has no name" },
    { text: '[{"name":"a","file":"/a","projectName":1}]', why: "entry 0's projectName isn't a string" },
    { text: "[null]", why: "entry 0 isn't an object" },
  ])("readListing must refuse a listing that $why", ({ text, why }) => {
    expect(readListing(text)).toStrictEqual({ ok: false, message: `vitest's listing ${why}` });
  });
});

const result = (fullName: string, state: string, project = "real", file = "/p/a.test.ts"): TestOutcome => ({ file, fullName, project, state });
const listedReal = (name: string, projectName?: string, file = "/p/a.test.ts"): Entry => entry(file, name, projectName);

describe("realTests", () => {
  it("realTests must keep the listed <claim> > nmax_real tests, keyed by project, file and name, once each", () => {
    expect(
      realTests([
        listedReal("a > nmax_real", "real"),
        listedReal("a > nmax_real", "real"),
        listedReal("a > nmax_real", "fast"),
        listedReal("a > nmax_fast", "real"),
        listedReal("nmax_real", "real"),
        listedReal("b > nmax_real_not", "real"),
        listedReal("c > nmax_real"),
      ]),
    ).toStrictEqual([
      { project: "real", file: "/p/a.test.ts", name: "a > nmax_real" },
      { project: "fast", file: "/p/a.test.ts", name: "a > nmax_real" },
      { project: "", file: "/p/a.test.ts", name: "c > nmax_real" },
    ]);
  });
});

describe("judgeRealRun", () => {
  const listed = realTests([listedReal("a > nmax_real", "real"), listedReal("b > c > nmax_real", "real"), listedReal("a > nmax_real", "fast")]);

  it("judgeRealRun must count the distinct tests that ran when every listed one passed or failed", () => {
    expect(
      judgeRealRun(listed, [
        result("a > nmax_real", "passed"),
        result("b > c > nmax_real", "failed"),
        result("a > nmax_real", "passed", "fast"),
        result("other", "skipped"),
      ]),
    ).toStrictEqual({ ok: true, value: 2 });
  });

  it.each([
    { why: "skipped", results: [result("a > nmax_real", "passed"), result("b > c > nmax_real", "skipped"), result("a > nmax_real", "passed", "fast")] },
    { why: "pending", results: [result("a > nmax_real", "passed"), result("b > c > nmax_real", "pending"), result("a > nmax_real", "passed", "fast")] },
    { why: "absent", results: [result("a > nmax_real", "passed"), result("a > nmax_real", "passed", "fast")] },
    { why: "in another file", results: [result("a > nmax_real", "passed"), result("b > c > nmax_real", "passed", "real", "/p/b.test.ts"), result("a > nmax_real", "passed", "fast")] },
  ])("judgeRealRun must refuse a listed test that is $why, naming it", ({ results }) => {
    expect(judgeRealRun(listed, results)).toStrictEqual({
      ok: false,
      message: "1 of 3 listed real-tier tests didn't run (skipped, or left out by a filter or a stray .only): |real| b > c > nmax_real",
    });
  });

  it("judgeRealRun must name every one that didn't run, in listing order, with no project bar when there is no project", () => {
    expect(judgeRealRun(realTests([listedReal("a > nmax_real"), listedReal("b > nmax_real")]), [])).toStrictEqual({
      ok: false,
      message: "2 of 2 listed real-tier tests didn't run (skipped, or left out by a filter or a stray .only): a > nmax_real, b > nmax_real",
    });
  });

  it("judgeRealRun must not let a test that ran in one project stand for its skipped twin in another", () => {
    expect(judgeRealRun(listed, [result("a > nmax_real", "passed"), result("b > c > nmax_real", "passed"), result("a > nmax_real", "skipped", "fast")])).toStrictEqual({
      ok: false,
      message: "1 of 3 listed real-tier tests didn't run (skipped, or left out by a filter or a stray .only): |fast| a > nmax_real",
    });
  });
});

describe("readResults", () => {
  it("readResults must read the guard reporter's records", () => {
    expect(readResults('[{"file":"/p/a.test.ts","fullName":"c > nmax_real","project":"","state":"passed"}]')).toStrictEqual({
      ok: true,
      value: [result("c > nmax_real", "passed", "")],
    });
  });

  it.each([
    { text: "nope", why: "isn't JSON" },
    { text: "{}", why: "isn't a list" },
    { text: "[1]", why: "has a record that isn't an object" },
    { text: '[{"file":"/a","fullName":"t","project":"","state":1}]', why: "has a record with no state" },
    { text: '[{"file":"/a","fullName":"t","state":"passed"}]', why: "has a record with no project" },
    { text: '[{"fullName":"t","project":"","state":"passed"}]', why: "has a record with no file" },
    { text: '[{"file":"/a","project":"","state":"passed"}]', why: "has a record with no fullName" },
  ])("readResults must refuse records that $why", ({ text, why }) => {
    expect(readResults(text)).toStrictEqual({ ok: false, message: `the guard reporter's results ${why}` });
  });
});

describe("shardGiven", () => {
  it.each([
    { args: ["--project", "real"], given: false },
    { args: ["--shard=1/2"], given: true },
    { args: ["--project", "real", "--shard", "2/2"], given: true },
    { args: ["-t", "--shard"], given: true },
  ])("shardGiven must answer $given for $args", ({ args, given }) => {
    expect(shardGiven(args)).toBe(given);
  });
});

describe("parseArgs", () => {
  it.each([
    { argv: [], file: true, want: { file: undefined, vitest: [] } },
    { argv: ["--file", "count"], file: true, want: { file: "count", vitest: [] } },
    { argv: ["--file=c/n"], file: true, want: { file: "c/n", vitest: [] } },
    { argv: ["--", "--project", "fast", "--file", "x"], file: true, want: { file: undefined, vitest: ["--project", "fast", "--file", "x"] } },
    { argv: ["--file", "n", "--", "-t", "q"], file: true, want: { file: "n", vitest: ["-t", "q"] } },
    { argv: ["--", "--project", "real"], file: false, want: { file: undefined, vitest: ["--project", "real"] } },
    // `--` is optional (bun drops one right after the script): the guard has no options of its own, and the
    // ratchet's own `--file` comes first, so the first argument that isn't its own starts vitest's.
    { argv: ["--project", "real"], file: false, want: { file: undefined, vitest: ["--project", "real"] } },
    { argv: ["--file", "n"], file: false, want: { file: undefined, vitest: ["--file", "n"] } },
    { argv: ["--project", "fast"], file: true, want: { file: undefined, vitest: ["--project", "fast"] } },
    { argv: ["--file", "n", "--project", "fast", "--file", "x"], file: true, want: { file: "n", vitest: ["--project", "fast", "--file", "x"] } },
  ])("parseArgs must read $argv", ({ argv, file, want }) => {
    expect(parseArgs(argv, file)).toStrictEqual({ ok: true, value: want });
  });

  it.each([
    { argv: ["--file"], file: true, message: "--file needs a path" },
    { argv: ["--file="], file: true, message: "--file needs a path" },
  ])("parseArgs must refuse $argv", ({ argv, file, message }) => {
    expect(parseArgs(argv, file)).toStrictEqual({ ok: false, message });
  });
});
