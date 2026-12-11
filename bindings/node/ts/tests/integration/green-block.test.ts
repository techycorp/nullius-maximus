// The generated test's block of runs in process (Q82 a, Decision 43; the
// plan the archive's green-block-and-version-probe plan, V1): a green
// `nmax_real` writes the core's block to stderr once; a red one doesn't
// (its `NmaxRed` carries it); the fast tier never does. vitest's JSON
// reporter records no console output, so `console.error` is spied on
// around the generated test's body, given this test's own context.
import { afterEach, describe, expect, it, vi } from "vitest";

import { type Claim, claim, standIn, perturbation, runClaim, subject } from "../../src/runner.js";
import { NmaxRed, tierTest } from "../../src/tier-test.js";

type Svc = { readonly status: number };

const SVC = subject<Svc>({ about: "toy:svc", real: () => ({ status: 200 }), unreachable: () => ({ status: 503 }) });
const OK = standIn(SVC, "ok", () => ({ status: 200 }));

/** A one-clause claim whose wrong world is `world`: a perturbation to 500 (real-green) or a no-op one (real-red). */
const statusClaim = (name: string, red: boolean): Claim<Svc> =>
  claim(
    SVC,
    name,
    {
      statement: "the status is 200",
      scope: "a toy service in this test process",
      version: "any",
      control: "none",
      faithful: [OK],
      failsIf: [red ? perturbation(SVC, "same", (r) => ({ status: r.status })) : perturbation(SVC, "status_500", () => ({ status: 500 }))],
    },
    (v, t) => {
      t.asserting(() => expect(v.status).toBe(200));
    },
  );

/** What the generated test wrote with `console.error`, each call's arguments joined, and what it threw. */
const generated = async (c: Claim<Svc>, tier: "fast" | "real", ctx: Parameters<ReturnType<typeof tierTest>>[0]) => {
  const spy = vi.spyOn(console, "error").mockImplementation(() => undefined);
  let thrown: unknown;
  try {
    await tierTest(c as Claim<unknown>, tier)(ctx);
  } catch (e) {
    thrown = e;
  }
  const written = spy.mock.calls.map((args) => args.join(" "));
  spy.mockRestore();
  return { written, thrown };
};

afterEach(() => {
  vi.restoreAllMocks();
});

describe("the generated test's block of runs", () => {
  it("a green nmax_real must write the core's block once", async (ctx) => {
    const c = statusClaim("green_block", false);
    const report = await runClaim(c, "real");
    expect(report.green).toBe(true);
    expect(report.block).toMatch(/^nmax: green_block: runs\n {2}the real system: a pass\n/);
    const { written, thrown } = await generated(c, "real", ctx);
    expect(thrown).toBeUndefined();
    expect(written.filter((w) => w === report.block)).toHaveLength(1);
  });

  it("a red nmax_real must not write the block, and its NmaxRed must hold it", async (ctx) => {
    const c = statusClaim("red_block", true);
    const report = await runClaim(c, "real");
    expect(report.green).toBe(false);
    expect(report.block).toMatch(/^nmax: red_block: runs\n/);
    const { written, thrown } = await generated(c, "real", ctx);
    expect(thrown).toBeInstanceOf(NmaxRed);
    expect((thrown as NmaxRed).message).toContain(report.block);
    expect(written.filter((w) => w.includes("nmax: red_block: runs"))).toStrictEqual([]);
  });

  it("a green nmax_fast must write its fast-tier note and no block", async (ctx) => {
    const c = statusClaim("fast_block", false);
    const report = await runClaim(c, "fast");
    expect(report.green).toBe(true);
    expect(report.block).toMatch(/^nmax: fast_block: runs\n/);
    const { written, thrown } = await generated(c, "fast", ctx);
    expect(thrown).toBeUndefined();
    expect(written).toContain("nmax: fast_block: wrong world only in the real tier");
    expect(written.filter((w) => w.includes("nmax: fast_block: runs"))).toStrictEqual([]);
  });
});
