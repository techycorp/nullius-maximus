// The runner in process (`runClaim`, the counterpart of run_claim.rs,
// clauses.rs and async_bodies.rs): the run handle, its events and sealing,
// assertion failure vs. error (Q79 b), dispose, factories and the abort
// signal, judged by the core. Reds were staged under named stubs in
// ts/src/handle.ts (then part of run.ts), ts/src/run.ts and
// ts/src/run-claim.ts (the archive's ts-wrapper plan,
// "As built: T4"): R, the handle records nothing; S, the record never
// seals; C, every throw inside a clause is an assertion failure; B, no
// branding; H, one handle shared across runs. Tests whose verdict R can't
// tell apart (not reached and errored both project to an error) assert the
// recorded errors, not only the verdict.
import assert from "node:assert";

import { describe, expect, it } from "vitest";

import type { Binding } from "../../src/native.js";
import { type Claim, type StandIn, claim, standIn, runClaim, subject } from "../../src/runner.js";
import { onRuntime } from "../support/runtime.js";
import { strictNumber } from "../support/toy-lib.js";

type Geo = { readonly answer: (q: string) => string };

const toy = (known: string, nowhere: string): Geo => ({ answer: (q) => (q === "nowhere" ? nowhere : known) });
const down = (): Geo => ({
  answer: () => {
    throw new Error("connection refused");
  },
});

const GEO = subject<Geo>({ about: "toy:geo", real: () => toy("OK", "ZERO_RESULTS"), unreachable: down });
const FAITHFUL = standIn(GEO, "faithful_geo", () => toy("OK", "ZERO_RESULTS"));
const ALWAYS_ZERO = standIn(GEO, "always_zero", () => toy("ZERO_RESULTS", "ZERO_RESULTS"));
const ALWAYS_OK = standIn(GEO, "always_ok", () => toy("OK", "OK"));
const SWAPPED = standIn(GEO, "swapped", () => toy("ZERO_RESULTS", "OK"));

const COMMON = { scope: "a toy geocoder in this process: no network", version: "any", control: "none" } as const;
const BOTH = { KNOWN: "a known address returns OK", IMPOSSIBLE: "an impossible address returns ZERO_RESULTS" };

/** The claim with both clauses, its wrong worlds as given. */
const bothAddresses = (failsIf: { readonly KNOWN: readonly StandIn<Geo>[]; readonly IMPOSSIBLE: readonly StandIn<Geo>[] }): Claim<Geo> =>
  claim(GEO, "both_addresses", { ...COMMON, clauses: BOTH, faithful: [FAITHFUL], failsIf }, (g, t) => {
    t.clause("KNOWN", () => expect(g.answer("1600 Amphitheatre Parkway")).toBe("OK"));
    t.clause("IMPOSSIBLE", () => expect(g.answer("nowhere")).toBe("ZERO_RESULTS"));
  });

/** The run of `report` named `kind` (and its stand-in or subject). */
const runOf = (report: { readonly runs: readonly Binding.Run[] }, id: Binding.RunId): Binding.Run => {
  const r = report.runs.find((x) => JSON.stringify(x.run) === JSON.stringify(id));
  if (r === undefined) throw new Error(`no run ${JSON.stringify(id)} among ${JSON.stringify(report.runs.map((x) => x.run))}`);
  return r;
};

const rowsOf = (run: Binding.Run): { readonly events: readonly Binding.Event[]; readonly errors: readonly Binding.Errored[] } => {
  if (run.result.kind !== "rows") throw new Error(`run ${JSON.stringify(run.run)} left no row: ${JSON.stringify(run.result)}`);
  return { events: run.result.events, errors: run.result.errors };
};

const faithfulRun: Binding.RunId = { kind: "faithful", world: "faithful_geo" };
const unreachableRun: Binding.RunId = { kind: "unreachable", about: "toy:geo" };
const wrong = (world: string): Binding.RunId => ({ kind: "wrongWorld", world });
const SITE = /^ts\/tests\/integration\/runner\.test\.ts:\d+$/;
const PLACE = /^ts\/tests\/integration\/runner\.test\.ts:\d+:\d+$/;

describe("clauses", () => {
  it("two clauses each broken only by its own stand-in must be green", async () => {
    const r = await runClaim(bothAddresses({ KNOWN: [ALWAYS_ZERO], IMPOSSIBLE: [ALWAYS_OK] }), "fast");
    expect(r.message).toBeUndefined();
    expect(r.green).toBe(true);
    expect(rowsOf(runOf(r, faithfulRun)).events.map((e) => [e.clause, e.outcome.kind])).toStrictEqual([
      ["KNOWN", "passed"],
      ["IMPOSSIBLE", "passed"],
    ]);
  });

  it("a careless stand-in breaking both clauses must be red, naming the other clause", async () => {
    const r = await runClaim(bothAddresses({ KNOWN: [SWAPPED], IMPOSSIBLE: [ALWAYS_OK] }), "fast");
    expect(r.green).toBe(false);
    expect(r.message).toContain("wrong-world stand-in swapped (for clause KNOWN), clause IMPOSSIBLE: needs a pass, got an assertion failure");
  });

  it("a clause failing then passing must stay failed with its first failure's cause and place, and keep both failing sites", async () => {
    const c = claim(GEO, "twice", { ...COMMON, clauses: { K: "k", J: "j" }, faithful: [FAITHFUL], failsIf: { K: [ALWAYS_ZERO], J: [ALWAYS_OK] } }, (_g, t) => {
      t.clause("K", () => expect("first").toBe("the first assertion of K"));
      t.clause("K", () => expect(1).toBe(1));
      t.clause("K", () => expect("second").toBe("the second failing assertion of K"));
      t.clause("J", () => expect(1).toBe(1));
    });
    const r = await runClaim(c, "fast");
    const events = rowsOf(runOf(r, faithfulRun)).events;
    expect(events.map((e) => [e.clause, e.outcome.kind])).toStrictEqual([
      ["K", "failed"],
      ["K", "passed"],
      ["K", "failed"],
      ["J", "passed"],
    ]);
    const [first, , second] = events;
    expect(first?.site).toMatch(SITE);
    expect(second?.site).toMatch(SITE);
    expect(first?.site).not.toBe(second?.site);
    const at = first?.outcome.kind === "failed" ? first.outcome.at : undefined;
    expect(at).toMatch(PLACE);
    expect(r.block).toContain(
      `  faithful stand-in faithful_geo: an assertion failure\n    clause K: failed at ${at}\n      AssertionError: expected 'first' to be 'the first assertion of K' // Object.is equality\n    clause J: passed`,
    );
    expect(r.block).not.toContain("the second failing assertion of K");
  });
});

describe("needs and the dependent pattern", () => {
  const SHAPE = standIn(GEO, "no_value", () => ({ answer: () => "" }));
  const WRONG_X = standIn(GEO, "wrong_x", () => ({ answer: () => "y" }));
  const dependent = (needs: boolean): Claim<Geo> =>
    claim(
      GEO,
      "dependent",
      {
        ...COMMON,
        clauses: { A: "an answer comes back", B: "the answer is x" },
        ...(needs ? { needs: { B: ["A"] } } : {}),
        faithful: [standIn(GEO, "x", () => ({ answer: () => "x" }))],
        failsIf: { A: [SHAPE], B: [WRONG_X] },
      },
      (g, t) => {
        const answer = g.answer("q");
        const r = t.clause("A", () => {
          expect(answer).not.toBe("");
          return { x: answer };
        });
        if (!r.passed) return;
        t.clause("B", () => expect(r.value.x).toBe("x"));
      },
    );

  it("needs must exempt the dependent clause in its premise's world", async () => {
    const r = await runClaim(dependent(true), "fast");
    expect(r.message).toBeUndefined();
    expect(r.green).toBe(true);
  });

  it("without needs the dependent clause not reached in the premise's world must be red", async () => {
    const r = await runClaim(dependent(false), "fast");
    expect(r.green).toBe(false);
    expect(r.message).toContain("wrong-world stand-in no_value (for clause A), clause B: needs a pass, got not reached");
  });

  it("a probe crashing inside clause B's callback after A failed must error the run, naming B", async () => {
    const c = claim(
      GEO,
      "probe_in_b",
      { ...COMMON, clauses: { A: "a", B: "b" }, faithful: [FAITHFUL], failsIf: { A: [ALWAYS_ZERO], B: [ALWAYS_OK] } },
      (g, t) => {
        const r = t.clause("A", () => {
          expect(g.answer("q")).toBe("OK");
          return { x: 1 };
        });
        t.clause("B", () => expect((r as { value?: { x: number } }).value!.x).toBe(1));
      },
    );
    const r = await runClaim(c, "fast");
    expect(rowsOf(runOf(r, wrong("always_zero"))).errors).toStrictEqual([
      {
        kind: "cause",
        text: `clause B: the assertion threw TypeError: ${onRuntime({
          node: "Cannot read properties of undefined (reading 'x')",
          bun: "undefined is not an object (evaluating 'r.value.x')",
        })}, not an AssertionError`,
      },
    ]);
    expect(rowsOf(runOf(r, wrong("always_zero"))).events.map((e) => e.clause)).toStrictEqual(["A"]);
  });
});

describe("not reached", () => {
  it("a clause never asserted must be not reached, and so must a statement never asserted", async () => {
    const named = claim(GEO, "only_known", { ...COMMON, clauses: BOTH, faithful: [FAITHFUL], failsIf: { KNOWN: [ALWAYS_ZERO], IMPOSSIBLE: [ALWAYS_OK] } }, (g, t) => {
      t.clause("KNOWN", () => expect(g.answer("a")).toBe("OK"));
    });
    const r = await runClaim(named, "fast");
    expect(r.green).toBe(false);
    expect(r.block).toContain("  faithful stand-in faithful_geo: a clause not reached\n    clause KNOWN: passed\n    clause IMPOSSIBLE: not reached");
    const statement = claim(GEO, "never_asserts", { ...COMMON, statement: "s", faithful: [FAITHFUL], failsIf: [ALWAYS_ZERO] }, () => undefined);
    const s = await runClaim(statement, "fast");
    expect(s.green).toBe(false);
    expect(s.block).toContain("  faithful stand-in faithful_geo: not reached");
    expect(rowsOf(runOf(s, faithfulRun))).toStrictEqual({ events: [], errors: [] });
  });
});

describe("refused calls", () => {
  const named = (body: (g: Geo, t: { readonly clause: (k: "K" | "J", fn: () => unknown) => unknown; readonly asserting?: unknown }) => unknown) =>
    claim(GEO, "refusals", { ...COMMON, clauses: { K: "k", J: "j" }, faithful: [FAITHFUL], failsIf: { K: [ALWAYS_ZERO], J: [ALWAYS_OK] } }, body as never);
  const errorsOfFaithful = async (c: Claim<Geo>): Promise<readonly Binding.Errored[]> => rowsOf(runOf(await runClaim(c, "fast"), faithfulRun)).errors;

  it("a clause inside a clause must error the run", async () => {
    const c = named((_g, t) => t.clause("K", () => t.clause("J", () => expect(1).toBe(1))));
    expect(await errorsOfFaithful(c)).toStrictEqual([{ kind: "nestedClause", clause: "J" }]);
  });

  it("t.asserting in a claim with clauses must error the run", async () => {
    const c = named((_g, t) => (t as unknown as { asserting: (f: () => void) => void }).asserting(() => expect(1).toBe(1)));
    expect(await errorsOfFaithful(c)).toStrictEqual([{ kind: "unnamedAsserting" }]);
  });

  it("an undeclared clause name from plain JS must error the run", async () => {
    const c = named((_g, t) => (t.clause as (k: string, f: () => void) => void)("TYPO", () => expect(1).toBe(1)));
    expect(await errorsOfFaithful(c)).toStrictEqual([{ kind: "undeclaredClause", claim: "refusals", clause: "TYPO" }]);
  });

  it("a refused call must throw an Error saying the run is errored, its cause recorded once", async () => {
    const caught: unknown[] = [];
    const c = named((_g, t) => {
      try {
        (t.clause as (k: string, f: () => void) => void)("TYPO", () => expect(1).toBe(1));
      } catch (e) {
        caught.push(e);
      }
    });
    expect(await errorsOfFaithful(c)).toStrictEqual([{ kind: "undeclaredClause", claim: "refusals", clause: "TYPO" }]);
    expect(caught.length).toBeGreaterThan(0);
    for (const e of caught) {
      expect(e).toBeInstanceOf(Error);
      expect((e as Error).message).toBe("nmax: t.clause(TYPO): the run is errored (its cause is in the claim's report)");
    }
  });

  it("a primitive thrown inside a clause must error the run and reach the body in a carrier Error holding it", async () => {
    const caught: unknown[] = [];
    const c = named((_g, t) => {
      try {
        t.clause("K", () => {
          throw "x";
        });
      } catch (e) {
        caught.push(e);
        throw e;
      }
    });
    expect(await errorsOfFaithful(c)).toStrictEqual([{ kind: "cause", text: "clause K: the assertion threw x, not an AssertionError" }]);
    expect(caught.length).toBeGreaterThan(0);
    for (const e of caught) {
      expect(e).toBeInstanceOf(Error);
      expect((e as Error).message).toBe("x");
      expect((e as { thrown?: unknown }).thrown).toBe("x");
    }
  });

  it("t.clause in a claim declared with statement must error the run", async () => {
    const c = claim(GEO, "statement_clause", { ...COMMON, statement: "s", faithful: [FAITHFUL], failsIf: [ALWAYS_ZERO] }, (_g, t) =>
      (t as unknown as { clause: (k: string, f: () => void) => void }).clause("K", () => expect(1).toBe(1)),
    );
    expect(await errorsOfFaithful(c)).toStrictEqual([{ kind: "undeclaredClause", claim: "statement_clause", clause: "K" }]);
  });

  it("a clause callback or t.asserting's callback returning a promise must error the run", async () => {
    const c = named((_g, t) => t.clause("K", () => Promise.reject(new Error("never seen"))));
    expect(await errorsOfFaithful(c)).toStrictEqual([
      { kind: "cause", text: "clause K's assertion returned a promise: await the probe before the clause" },
    ]);
    const s = claim(GEO, "asserting_promise", { ...COMMON, statement: "s", faithful: [FAITHFUL], failsIf: [ALWAYS_ZERO] }, (_g, t) => {
      (t.asserting as (f: () => unknown) => unknown)(async () => undefined);
    });
    expect(await errorsOfFaithful(s)).toStrictEqual([
      { kind: "cause", text: "t.asserting's assertion returned a promise: await the probe before t.asserting" },
    ]);
  });
});

describe("t.asserting", () => {
  const statement = (body: (g: Geo, t: { readonly asserting: <R>(fn: () => R) => R }) => unknown) =>
    claim(GEO, "asserts", { ...COMMON, statement: "s", faithful: [FAITHFUL], failsIf: [ALWAYS_ZERO] }, body as never);

  it("t.asserting's failure caught and rethrown must leave the implicit clause failed, not an error", async () => {
    const r = await runClaim(
      statement((_g, t) => {
        try {
          t.asserting(() => expect(1).toBe(2));
        } catch (e) {
          throw e;
        }
      }),
      "fast",
    );
    const run = rowsOf(runOf(r, faithfulRun));
    expect(run.errors).toStrictEqual([]);
    expect(run.events.map((e) => [e.clause, e.outcome.kind])).toStrictEqual([["statement", "failed"]]);
  });

  it("t.asserting's failure caught and swallowed must leave the implicit clause failed, not a pass", async () => {
    const r = await runClaim(
      statement((_g, t) => {
        try {
          t.asserting(() => expect(1).toBe(2));
        } catch {
          // swallowed
        }
      }),
      "fast",
    );
    expect(r.block).toContain("  faithful stand-in faithful_geo: an assertion failure at ");
    expect(rowsOf(runOf(r, faithfulRun)).errors).toStrictEqual([]);
  });
});

describe("Q79 b inside a clause", () => {
  it.each([
    { what: "vitest's expect", assertion: () => expect(1).toBe(2), cause: "AssertionError: expected 1 to be 2 // Object.is equality" },
    { what: "node:assert", assertion: () => assert.strictEqual(1, 2), cause: "AssertionError: Expected values to be strictly equal:\n\n1 !== 2\n" },
  ])("an AssertionError from $what must fail the clause", async ({ assertion, cause }) => {
    const c = claim(GEO, "q79", { ...COMMON, clauses: { K: "k", J: "j" }, faithful: [FAITHFUL], failsIf: { K: [ALWAYS_ZERO], J: [ALWAYS_OK] } }, (_g, t) => {
      t.clause("K", assertion);
      t.clause("J", () => expect(1).toBe(1));
    });
    const run = rowsOf(runOf(await runClaim(c, "fast"), faithfulRun));
    expect(run.errors).toStrictEqual([]);
    const [k] = run.events;
    expect(k?.outcome.kind === "failed" ? k.outcome.cause : undefined).toBe(cause);
  });

  it("a SyntaxError inside t.asserting must error the run, so a wrong world garbling the output is red", async () => {
    const json = standIn(GEO, "json", () => toy('{"ok":true}', ""));
    const garbled = standIn(GEO, "garbled", () => toy("garbled", ""));
    const c = claim(GEO, "parses", { ...COMMON, statement: "s", faithful: [json], failsIf: [garbled] }, (g, t) => {
      t.asserting(() => expect((JSON.parse(g.answer("a")) as { ok: boolean }).ok).toBe(true));
    });
    const r = await runClaim(c, "fast");
    expect(rowsOf(runOf(r, wrong("garbled")))).toStrictEqual({
      events: [],
      errors: [
        {
          kind: "cause",
          text: `t.asserting: the assertion threw SyntaxError: ${onRuntime({
            node: `Unexpected token 'g', "garbled" is not valid JSON`,
            bun: `JSON Parse error: Unexpected identifier "garbled"`,
          })}, not an AssertionError`,
        },
      ],
    });
    expect(r.green).toBe(false);
    expect(r.message).toContain("wrong-world stand-in garbled: needs an assertion failure, got an error");
  });

  it("a TypeError inside a clause must error the run", async () => {
    const c = claim(GEO, "q79_type", { ...COMMON, clauses: { K: "k", J: "j" }, faithful: [FAITHFUL], failsIf: { K: [ALWAYS_ZERO], J: [ALWAYS_OK] } }, (_g, t) => {
      t.clause("K", () => (undefined as unknown as { f: () => void }).f());
      t.clause("J", () => expect(1).toBe(1));
    });
    const run = rowsOf(runOf(await runClaim(c, "fast"), faithfulRun));
    expect(run.events).toStrictEqual([]);
    expect(run.errors).toStrictEqual([
      {
        kind: "cause",
        text: `clause K: the assertion threw TypeError: ${onRuntime({
          node: "Cannot read properties of undefined (reading 'f')",
          bun: "undefined is not an object (evaluating 'undefined.f')",
        })}, not an AssertionError`,
      },
    ]);
  });
});

describe("thrown outside a clause", () => {
  it.each([
    { what: "a string", body: () => { throw "x"; }, message: "x" },
    { what: "undefined, rejected", body: () => Promise.reject(undefined), message: "undefined" },
    { what: "null", body: () => { throw null; }, message: "null" },
    { what: "an object that can't be shown", body: () => { throw Object.create(null); }, message: "a thrown value that can't be shown" },
    { what: "a TypeError, rejected", body: async () => { throw new TypeError("boom"); }, message: "TypeError: boom" },
  ])("$what thrown outside a clause must error the run with its cause", async ({ body, message }) => {
    const c = claim(GEO, "throws", { ...COMMON, statement: "s", faithful: [FAITHFUL], failsIf: [ALWAYS_ZERO] }, body as never);
    const r = await runClaim(c, "fast");
    expect(rowsOf(runOf(r, faithfulRun))).toStrictEqual({ events: [], errors: [{ kind: "threw", message }] });
    expect(r.block).toContain(`    threw: ${message.split("\n")[0]}`);
  });
});

describe("sealing", () => {
  it("a continuation asserting after its body settled must record nothing and throw in its own continuation", async () => {
    const strays: Promise<string>[] = [];
    const gated = (): Geo & { gate: Promise<void> } & AsyncDisposable => {
      let release = (): void => undefined;
      const gate = new Promise<void>((resolve) => {
        release = resolve;
      });
      return {
        ...toy("OK", "ZERO_RESULTS"),
        gate,
        [Symbol.asyncDispose]: async () => {
          release();
          await strays.at(-1);
        },
      };
    };
    const SEALED = standIn(GEO, "sealed", gated);
    const c = claim(GEO, "stray", { ...COMMON, statement: "s", faithful: [SEALED], failsIf: [ALWAYS_ZERO] }, (g, t) => {
      const v = g as ReturnType<typeof gated>;
      if (v.gate === undefined) return;
      strays.push(
        (async () => {
          await v.gate;
          t.asserting(() => expect(1).toBe(1));
          return "asserted";
        })().then(
          (x) => x,
          (e: unknown) => (e as Error).message,
        ),
      );
    });
    const r = await runClaim(c, "fast");
    expect(strays).toHaveLength(1);
    expect(await strays[0]).toBe("nmax: t.asserting asserted after its run ended");
    expect(rowsOf(runOf(r, { kind: "faithful", world: "sealed" }))).toStrictEqual({ events: [], errors: [] });
    expect(r.block).toContain("  faithful stand-in sealed: not reached");
  });

  it("a handle from one run used during the next must write nothing into the next run", async () => {
    let kept: { readonly clause: (k: "K", fn: () => unknown) => unknown } | undefined;
    const misuse: string[] = [];
    const c = claim(GEO, "kept_handle", { ...COMMON, clauses: { K: "k", J: "j" }, faithful: [FAITHFUL], failsIf: { K: [ALWAYS_ZERO], J: [ALWAYS_OK] } }, (g, t) => {
      if (kept === undefined) kept = t;
      else
        try {
          kept.clause("K", () => expect(1).toBe(1));
        } catch (e) {
          misuse.push((e as Error).message);
        }
      t.clause("K", () => expect(g.answer("a")).toBe("OK"));
      t.clause("J", () => expect(g.answer("nowhere")).toBe("ZERO_RESULTS"));
    });
    const r = await runClaim(c, "fast");
    expect(misuse).toHaveLength(3);
    expect(new Set(misuse)).toStrictEqual(new Set(["nmax: clause K asserted after its run ended"]));
    expect(rowsOf(runOf(r, wrong("always_zero"))).events.map((e) => [e.clause, e.outcome.kind])).toStrictEqual([
      ["K", "failed"],
      ["J", "passed"],
    ]);
  });
});

describe("backtraces", () => {
  it("a red run that crashed inside a library must show the consumer's frames under its cause, and none of nmax's", async () => {
    const c = claim(GEO, "crashes_in_lib", { ...COMMON, statement: "s", faithful: [FAITHFUL], failsIf: [ALWAYS_ZERO] }, (g, t) => {
      const answer = g.answer("a");
      t.asserting(() => expect(strictNumber(answer)).toBe(1));
    });
    const r = await runClaim(c, "fast");
    expect(r.green).toBe(false);
    const lines = (r.block ?? "").split("\n");
    const start = lines.findIndex((l) => l.startsWith("  faithful stand-in faithful_geo: an error at ts/tests/support/toy-lib.ts:"));
    expect(start, r.block).toBeGreaterThan(-1);
    expect(lines[start + 1]).toBe("    t.asserting: the assertion threw TypeError: not a number: OK, not an AssertionError");
    const rest = lines.slice(start + 2);
    const trace = rest.slice(0, rest.findIndex((l) => !l.startsWith("      at ")));
    // the library's two frames, the assertion's callback, the body; the handle's and the runner's skipped.
    // Under Bun (JSC's proper tail calls) strictNumber, which returns refuse(…), leaves no frame, and
    // the body's frame is unnamed (trusted/tail-calls.claim.test.ts).
    expect(trace.map((l) => l.replace(/:\d+:\d+\)?$/, ""))).toStrictEqual(
      onRuntime({
        node: [
          "      at refuse (ts/tests/support/toy-lib.ts",
          "      at strictNumber (ts/tests/support/toy-lib.ts",
          "      at ts/tests/integration/runner.test.ts",
          "      at Object.body (ts/tests/integration/runner.test.ts",
        ],
        bun: [
          "      at refuse (ts/tests/support/toy-lib.ts",
          "      at ts/tests/integration/runner.test.ts",
          "      at ts/tests/integration/runner.test.ts",
        ],
      }),
    );
  });

  it("a red run ended by t.asserting's assertion failure must show no backtrace", async () => {
    const c = claim(GEO, "fails_faithfully", { ...COMMON, statement: "s", faithful: [FAITHFUL], failsIf: [ALWAYS_ZERO] }, (g, t) => {
      t.asserting(() => expect(g.answer("a")).toBe("NOPE"));
    });
    const r = await runClaim(c, "fast");
    expect(r.green).toBe(false);
    expect(runOf(r, faithfulRun).backtrace).toBeDefined();
    expect(r.block).toContain("  faithful stand-in faithful_geo: an assertion failure at ts/tests/integration/runner.test.ts:");
    expect(r.block).not.toMatch(/^ {6}at /m);
  });
});

describe("branding is per run", () => {
  it("one error object thrown in two runs and two claims must have its cause recorded in each", async () => {
    const shared = new TypeError("cached");
    const throwsShared = (id: string): Claim<Geo> =>
      claim(
        GEO,
        id,
        { ...COMMON, clauses: { K: "k", J: "j" }, needs: { J: ["K"] }, faithful: [FAITHFUL], failsIf: { K: [ALWAYS_ZERO], J: [ALWAYS_OK] } },
        (g, t) => {
          if (!t.clause("K", () => expect(g.answer("a")).toBe("OK")).passed) return;
          try {
            t.clause("J", () => {
              throw shared;
            });
          } catch {
            // the body goes on past the error it caught
          }
        },
      );
    const cause: Binding.Errored = { kind: "cause", text: "clause J: the assertion threw TypeError: cached, not an AssertionError" };
    for (const id of ["shared_first", "shared_second"]) {
      const r = await runClaim(throwsShared(id), "fast");
      expect(r.green).toBe(false);
      expect(rowsOf(runOf(r, faithfulRun)).errors).toStrictEqual([cause]);
      expect(rowsOf(runOf(r, wrong("always_ok"))).errors).toStrictEqual([cause]);
    }
  });
});

describe("the unreachable stand-in, factories and dispose", () => {
  const withUnreachable = (unreachable: () => unknown): Claim<Geo> => {
    const s = subject<Geo>({ about: "toy:geo", real: () => toy("OK", "ZERO_RESULTS"), unreachable: unreachable as () => Geo });
    const f = standIn(s, "faithful_geo", () => toy("OK", "ZERO_RESULTS"));
    const z = standIn(s, "always_zero", () => toy("ZERO_RESULTS", "ZERO_RESULTS"));
    return claim(s, "unreachable_stand_in", { ...COMMON, statement: "s", faithful: [f], failsIf: [z] }, (g, t) => {
      const answer = g.answer("a");
      t.asserting(() => expect(answer).toBe("OK"));
    });
  };

  it("an unreachable stand-in that errors or fails the assertion must be green, and one that passes must be red", async () => {
    expect((await runClaim(withUnreachable(down), "fast")).green).toBe(true);
    expect((await runClaim(withUnreachable(() => toy("ZERO_RESULTS", "ZERO_RESULTS")), "fast")).green).toBe(true);
    const passes = await runClaim(withUnreachable(() => toy("OK", "ZERO_RESULTS")), "fast");
    expect(passes.green).toBe(false);
    expect(passes.message).toContain("unreachable stand-in of toy:geo: needs an assertion failure or an error, got a pass");
  });

  it("an unreachable stand-in's factory rejecting must leave no row", async () => {
    const r = await runClaim(withUnreachable(() => Promise.reject(new RangeError("no stub today"))), "fast");
    expect(runOf(r, unreachableRun).result).toStrictEqual({ kind: "noRow", reason: { kind: "factoryFailed", message: "RangeError: no stub today" } });
    expect(r.green).toBe(false);
    expect(r.block).toContain("  unreachable stand-in of toy:geo: didn't run at ts/tests/integration/runner.test.ts:");
    expect(r.block).toContain("    factory failed: RangeError: no stub today");
  });

  it("an unreachable value whose dispose throws must leave no row", async () => {
    const r = await runClaim(withUnreachable(() => ({ ...down(), [Symbol.dispose]: () => { throw new Error("stuck"); } })), "fast");
    expect(runOf(r, unreachableRun).dispose).toStrictEqual({ kind: "threw", message: "Error: stuck" });
    expect(r.green).toBe(false);
    expect(r.block).toContain("    threw: Error: connection refused; then dispose threw: Error: stuck");
  });

  it("each run's value must be disposed, awaiting Symbol.asyncDispose before Symbol.dispose", async () => {
    const ended: string[] = [];
    const s = subject<Geo>({ about: "toy:geo", real: () => toy("OK", "ZERO_RESULTS"), unreachable: down });
    const f = standIn(s, "faithful_geo", async () => ({
      ...toy("OK", "ZERO_RESULTS"),
      [Symbol.asyncDispose]: async () => {
        await Promise.resolve();
        ended.push("async");
      },
      [Symbol.dispose]: () => ended.push("sync"),
    }));
    const z = standIn(s, "always_zero", () => ({ ...toy("ZERO_RESULTS", "ZERO_RESULTS"), [Symbol.dispose]: () => ended.push("zero") }));
    const c = claim(s, "disposed", { ...COMMON, statement: "s", faithful: [f], failsIf: [z] }, (g, t) => {
      t.asserting(() => expect(g.answer("a")).toBe("OK"));
    });
    expect((await runClaim(c, "fast")).green).toBe(true);
    expect(ended).toStrictEqual(["async", "zero"]);
  });
});

describe("the abort signal", () => {
  it("once the test's signal aborts no further run must start", async () => {
    const started: string[] = [];
    const controller = new AbortController();
    const s = subject<Geo>({ about: "toy:geo", real: () => toy("OK", "ZERO_RESULTS"), unreachable: down });
    const f = standIn(s, "faithful_geo", () => toy("OK", "ZERO_RESULTS"));
    const z = standIn(s, "always_zero", () => toy("ZERO_RESULTS", "ZERO_RESULTS"));
    const c = claim(s, "aborted", { ...COMMON, statement: "s", faithful: [f], failsIf: [z] }, (g, t) => {
      started.push(g.answer("a"));
      controller.abort(new Error("Test timed out in 5000ms."));
      t.asserting(() => expect(g.answer("a")).toBe("OK"));
    });
    const announced: string[] = [];
    await expect(runClaim(c, "fast", { signal: controller.signal, announce: (l) => announced.push(l) })).rejects.toThrow(
      "nmax: aborted: stopped, no further run started: the test was aborted (Error: Test timed out in 5000ms.)",
    );
    expect(started).toStrictEqual(["OK"]);
    expect(announced).toStrictEqual(["nmax: aborted: faithful stand-in faithful_geo"]);
  });
});
