// The real tier in process (`runClaim(c, "real")`, the counterpart of
// perturbations.rs and run_claim.rs's real-tier tests): one real value; the
// control, the real run, each perturbation (its factory on the real value,
// the body, its own dispose), the in-process stand-ins; `real()` failing;
// the real value's dispose spoiling only the runs that used it. Reds were
// staged in ts/src/run-claim.ts (the archive's ts-wrapper plan,
// "As built: T5"): P, perturbation runs skipped (the M5 staging); O,
// in-process runs before perturbations; E, the real value's dispose spoiling
// every row. The review's two false greens (a spread copying the real
// value's own dispose; a perturbation returning the real value itself) were
// seen green on the code before their refusals, failing their tests.
import { describe, expect, it } from "vitest";

import { type Claim, type Perturbation, type StandIn, type StatementRun, claim, standIn, perturbation, runClaim, subject } from "../../src/runner.js";

type Svc = { readonly status: number; readonly reply: string; readonly name: string };

const svc = (status: number, reply: string, name = "svc"): Svc => ({ status, reply, name });

/** A value whose dispose logs, or throws when `boom`. */
const disposable = (v: Svc, log: string[], boom = false): Svc & Disposable => ({
  ...v,
  [Symbol.dispose]: () => {
    log.push(`dispose ${v.name}`);
    if (boom) throw new Error(`boom on dispose of ${v.name}`);
  },
});

const COMMON = { scope: "a toy service in this test process", version: "any" } as const;
const CLAUSES = { A: "the status is 200", B: "the reply is hi" };

const SVC = subject<Svc>({ about: "toy:svc", real: () => svc(200, "hi"), unreachable: () => svc(503, "") });
const OK = standIn(SVC, "ok", () => svc(200, "hi"));
const REPLY_NO = standIn(SVC, "reply_no", () => svc(200, "no"));

/** A claim of two clauses over `s`: A's wrong worlds as given, B's `REPLY_NO`. */
const twoClauses = (
  name: string,
  a: readonly (StandIn<Svc> | Perturbation<Svc>)[],
  s = SVC,
  b: readonly StandIn<Svc>[] = [REPLY_NO],
): Claim<Svc> =>
  claim(s, name, { ...COMMON, clauses: CLAUSES, control: "none", faithful: [OK], failsIf: { A: a, B: b } }, (v, t) => {
    t.clause("A", () => expect(v.status).toBe(200));
    t.clause("B", () => expect(v.reply).toBe("hi"));
  });

/** The reasons of a red claim's message: the lines after "the claim's evidence doesn't hold:", up to the block. */
const reasons = (message: string | undefined): string[] => {
  const lines = (message ?? "").split("\n");
  const after = lines.slice(lines.indexOf("the claim's evidence doesn't hold:") + 1);
  const end = after.findIndex((l) => !l.startsWith("  "));
  return lines.includes("the claim's evidence doesn't hold:") ? after.slice(0, end < 0 ? undefined : end) : [];
};

describe("perturbations", () => {
  it("a perturbation breaking only its clause must be real-green, and the fast tier green without it", async () => {
    const c = twoClauses("isolated", [perturbation(SVC, "status_500", async (real) => ({ ...real, status: 500 }))]);
    const fast = await runClaim(c, "fast");
    expect(fast.green).toBe(true);
    const real = await runClaim(c, "real");
    expect(real.message).toBeUndefined();
    expect(real.green).toBe(true);
    expect(real.runs.map((r) => r.run)).toStrictEqual([{ kind: "real" }, { kind: "perturbation", perturbation: "status_500" }]);
  });

  it("a perturbation that changes nothing must be red, naming it, and leave the real value to be disposed once", async () => {
    const log: string[] = [];
    const s = subject<Svc>({ about: "toy:svc", real: () => disposable(svc(200, "hi", "real"), log), unreachable: () => svc(503, "") });
    const ok = standIn(s, "ok", () => svc(200, "hi"));
    const no = standIn(s, "reply_no", () => svc(200, "no"));
    const c = claim(s, "no_op", { ...COMMON, clauses: CLAUSES, control: "none", faithful: [ok], failsIf: { A: [perturbation(s, "same", (real) => svc(real.status, real.reply, "same"))], B: [no] } }, (v, t) => {
      t.clause("A", () => expect(v.status).toBe(200));
      t.clause("B", () => expect(v.reply).toBe("hi"));
    });
    const r = await runClaim(c, "real");
    expect(r.green).toBe(false);
    expect(reasons(r.message)).toStrictEqual(["  perturbation same in the claim's process, clause A: needs an assertion failure, got a pass"]);
    expect(log).toStrictEqual(["dispose real"]);
  });

  /**
   * A real value that ends when disposed: `ask` answers its status while
   * open, 0 after. Its dispose is its own property, so a spread copies it.
   */
  const closable = (log: string[]): Svc & Disposable & { readonly ask: () => number } => {
    let open = true;
    return {
      ...svc(200, "hi", "real"),
      ask(this: Svc) {
        return open ? this.status : 0;
      },
      [Symbol.dispose]: () => {
        log.push("dispose real");
        open = false;
      },
    };
  };

  it("perturbations that copy the real value's own dispose must be refused, not made green by the first copy ending it", async () => {
    const log: string[] = [];
    const s = subject({ about: "toy:svc", real: () => closable(log), unreachable: () => ({ ...svc(503, ""), ask: () => 503 }) });
    const ok = standIn(s, "ok", () => ({ ...svc(200, "hi"), ask: () => 200 }));
    const c = claim(
      s,
      "spread",
      {
        ...COMMON,
        statement: "a request is answered 200",
        control: "none",
        faithful: [ok],
        failsIf: [perturbation(s, "status_500", (r) => ({ ...r, status: 500 })), perturbation(s, "noop_copy", (r) => ({ ...r }))],
      },
      (v, t) => {
        t.asserting(() => expect(v.ask()).toBe(200));
      },
    );
    const r = await runClaim(c, "real");
    expect(r.green).toBe(false);
    expect(reasons(r.message)).toStrictEqual(
      ["status_500", "noop_copy"].map(
        (p) =>
          `  perturbation ${p} in the claim's process: needs an assertion failure, didn't run (factory failed: perturbation ${p}'s value has the real value's own Symbol.dispose (a spread or copy of the real value?); give the new value its own dispose, or none)`,
      ),
    );
    expect(log).toStrictEqual(["dispose real"]);
  });

  it.each([
    { how: "Object.assign", make: (r: object) => Object.assign({}, r) },
    { how: "Object.create", make: (r: object) => Object.create(r) as object },
    { how: "a Proxy", make: (r: object) => new Proxy(r, {}) },
  ])("a perturbed value made with $how that resolves the real value's own Symbol.asyncDispose must be refused", async ({ how, make }) => {
    const real = { ...svc(200, "hi", "real"), [Symbol.asyncDispose]: async () => {} };
    const s = subject<Svc>({ about: "toy:svc", real: () => real, unreachable: () => svc(503, "") });
    const c = claim(s, "copied", { ...COMMON, statement: "the status is 200", control: "none", faithful: [standIn(s, "ok", () => svc(200, "hi"))], failsIf: [perturbation(s, "copy", (r) => make(r) as Svc)] }, (v, t) => {
      t.asserting(() => expect(v.status).toBe(200));
    });
    const r = await runClaim(c, "real");
    expect(reasons(r.message), how).toStrictEqual([
      "  perturbation copy in the claim's process: needs an assertion failure, didn't run (factory failed: perturbation copy's value has the real value's own Symbol.asyncDispose (a spread or copy of the real value?); give the new value its own dispose, or none)",
    ]);
  });

  it("a perturbed value that is a fresh class instance, its dispose on the prototype, must not be refused", async () => {
    const ends: string[] = [];
    class Conn {
      constructor(readonly status: number, readonly reply: string, readonly name: string) {}
      [Symbol.dispose](): void {
        ends.push(this.name);
      }
    }
    const s = subject<Svc>({ about: "toy:svc", real: () => new Conn(200, "hi", "real"), unreachable: () => svc(503, "") });
    const c = claim(s, "classes", { ...COMMON, statement: "the status is 200", control: "none", faithful: [standIn(s, "ok", () => svc(200, "hi"))], failsIf: [perturbation(s, "status_500", (r) => new Conn(500, r.reply, "status_500"))] }, (v, t) => {
      t.asserting(() => expect(v.status).toBe(200));
    });
    const r = await runClaim(c, "real");
    expect(r.message).toBeUndefined();
    expect(r.green).toBe(true);
    expect(ends).toStrictEqual(["status_500", "real"]);
  });

  it("a perturbation that returns the real value itself must be refused, its mutation still reaching the next perturbation", async () => {
    type Session = { token: string };
    const s = subject<Session>({ about: "toy:session", real: () => ({ token: "valid" }), unreachable: () => ({ token: "" }) });
    const c = claim(
      s,
      "token",
      {
        ...COMMON,
        statement: "the token is valid",
        control: "none",
        faithful: [standIn(s, "ok", () => ({ token: "valid" }))],
        failsIf: [
          perturbation(s, "expired", (r) => {
            r.token = "expired";
            return r;
          }),
          perturbation(s, "noop_copy", (r) => ({ ...r })),
        ],
      },
      (v, t) => {
        t.asserting(() => expect(v.token).toBe("valid"));
      },
    );
    const r = await runClaim(c, "real");
    expect(r.green).toBe(false);
    // The refusal comes after the factory has mutated the real value, so
    // noop_copy copies the expired token and fails, as a wrong world should:
    // `expired` is the only reason.
    expect(reasons(r.message)).toStrictEqual([
      "  perturbation expired in the claim's process: needs an assertion failure, didn't run (factory failed: perturbation expired returned the real value itself; a perturbation must return a new value)",
    ]);
  });

  it("a perturbation breaking both clauses must be red, naming the other clause", async () => {
    const r = await runClaim(twoClauses("careless", [perturbation(SVC, "all_down", () => svc(500, "no"))]), "real");
    expect(r.green).toBe(false);
    const got = reasons(r.message);
    expect(got).toHaveLength(1);
    expect(got[0]).toMatch(
      /^ {2}perturbation all_down in the claim's process \(for clause A\), clause B: needs a pass, got an assertion failure \(AssertionError: expected 'no' to be 'hi' \/\/ Object\.is equality\) at /,
    );
  });

  it("a perturbation's factory that throws or rejects must leave no row, red with its cause", async () => {
    const thrown = perturbation(SVC, "refused", (): Svc => {
      throw new Error("no second instance");
    });
    const rejected = perturbation(SVC, "rejected", () => Promise.reject(new Error("no third instance")));
    for (const [p, cause] of [
      [thrown, "Error: no second instance"],
      [rejected, "Error: no third instance"],
    ] as const) {
      const r = await runClaim(twoClauses(`factory_${p.name}`, [p]), "real");
      expect(r.green).toBe(false);
      expect(reasons(r.message)).toHaveLength(1);
      expect(reasons(r.message)[0]).toMatch(
        new RegExp(`^ {2}perturbation ${p.name} in the claim's process: needs an assertion failure, didn't run \\(factory failed: ${cause}\\) at ts/tests/integration/real-tier\\.test\\.ts:\\d+:\\d+$`),
      );
    }
  });

  it("a perturbed value whose dispose throws must leave no row, its cause after the run's", async () => {
    const log: string[] = [];
    const armed = perturbation(SVC, "armed", () => disposable(svc(500, "hi", "armed"), log, true));
    const c = claim(SVC, "perturbed_dispose", { ...COMMON, statement: "the status is 200", control: "none", faithful: [OK], failsIf: [armed] }, (v, t) => {
      t.asserting(() => expect(v.status).toBe(200));
    });
    const r = await runClaim(c, "real");
    expect(r.green).toBe(false);
    expect(reasons(r.message)).toHaveLength(1);
    expect(reasons(r.message)[0]).toContain(
      "  perturbation armed in the claim's process: needs an assertion failure, didn't run (AssertionError: expected 500 to be 200 // Object.is equality; then dispose threw: Error: boom on dispose of armed) at ",
    );
    expect(log).toStrictEqual(["dispose armed"]);
  });

  it("the real value's dispose throwing must spoil only the control and real rows", async () => {
    const log: string[] = [];
    const s = subject<Svc>({ about: "toy:svc", real: () => disposable(svc(200, "hi", "real"), log, true), unreachable: () => svc(503, "") });
    const ok = standIn(s, "ok", () => svc(200, "hi"));
    const body = (v: Svc, t: StatementRun): void => {
      t.asserting(() => expect(v.status).toBe(200));
    };
    const control = claim(s, "status_known", { ...COMMON, statement: "the status is 200", control: "none", faithful: [ok], failsIf: [standIn(s, "down", () => svc(500, "hi"))] }, body);
    // A fresh value: `{ ...real }` would copy the real value's own `Symbol.dispose`, so the perturbed value would dispose it too.
    const c = claim(s, "real_dispose", { ...COMMON, statement: "the status is 200", control, faithful: [ok], failsIf: [perturbation(s, "status_500", (real) => svc(500, real.reply, "status_500"))] }, body);
    const r = await runClaim(c, "real");
    expect(r.green).toBe(false);
    const got = reasons(r.message);
    expect(got).toHaveLength(2);
    expect(got[0]).toMatch(/^ {2}control status_known: needs a pass, didn't run \(dispose threw: Error: boom on dispose of real\) at ts\/tests\/integration\/real-tier\.test\.ts:\d+:\d+$/);
    expect(got[1]).toMatch(/^ {2}the real system: needs a pass, didn't run \(dispose threw: Error: boom on dispose of real\) at /);
    expect(r.block).toContain("  perturbation status_500 in the claim's process: an assertion failure");
    expect(log).toStrictEqual(["dispose real"]);
  });

  it("the fast tier must never make a perturbation's value, and the real tier must make it once", async () => {
    let made = 0;
    const counted = perturbation(SVC, "counted_500", (real) => {
      made += 1;
      return { ...real, status: 500 };
    });
    const c = twoClauses("count", [counted]);
    expect((await runClaim(c, "fast")).green).toBe(true);
    expect(made).toBe(0);
    expect((await runClaim(c, "real")).green).toBe(true);
    expect(made).toBe(1);
  });
});

describe("the real value", () => {
  it("real() failing must give the real run its cause and skip every perturbation and in-process run", async () => {
    let made = 0;
    const s = subject<Svc>({ about: "toy:svc", real: () => Promise.reject(new Error("offline")), unreachable: () => svc(503, "") });
    const p = perturbation(s, "status_500", (real) => {
      made += 1;
      return { ...real, status: 500 };
    });
    const proc = standIn(s, "down", () => {
      made += 1;
      return svc(500, "hi");
    });
    const c = claim(s, "no_real", { ...COMMON, statement: "the status is 200", control: "none", faithful: [], failsIf: [p, proc] }, (v, t) => {
      t.asserting(() => expect(v.status).toBe(200));
    });
    const announced: string[] = [];
    const r = await runClaim(c, "real", { announce: (l) => announced.push(l) });
    expect(r.green).toBe(false);
    const got = reasons(r.message);
    expect(got).toHaveLength(3);
    expect(got[0]).toMatch(/^ {2}the real system: needs a pass, didn't run \(real\(\) failed: Error: offline\) at ts\/tests\/integration\/real-tier\.test\.ts:\d+:\d+$/);
    expect(got.slice(1)).toStrictEqual([
      "  perturbation status_500 in the claim's process: needs an assertion failure, didn't run (skipped: real() made no value)",
      "  wrong-world stand-in down in the claim's process: needs an assertion failure, didn't run (skipped: real() made no value)",
    ]);
    expect(made).toBe(0);
    expect(announced).toStrictEqual([]);
  });

  it("the control, the real run, each perturbation, then each in-process run must run on one real value, each own value disposed before the next", async () => {
    const log: string[] = [];
    const s = subject<Svc>({
      about: "toy:svc",
      real: async () => {
        log.push("make real");
        return disposable(svc(200, "hi", "real"), log);
      },
      unreachable: () => svc(503, ""),
    });
    const made = (name: string, status: number) => (real?: Svc): Svc & Disposable => {
      log.push(real === undefined ? `make ${name}` : `make ${name} from ${real.name}`);
      return disposable(svc(status, "hi", name), log);
    };
    const control = claim(s, "k", { ...COMMON, statement: "the status is 200", control: "none", faithful: [standIn(s, "kok", () => svc(200, "hi"))], failsIf: [standIn(s, "kdown", () => svc(500, "hi"))] }, (v, t) => {
      log.push(`control on ${v.name}`);
      t.asserting(() => expect(v.status).toBe(200));
    });
    const first = perturbation(s, "first", made("first", 500));
    const second = perturbation(s, "second", made("second", 501));
    const wrong = standIn(s, "wrong", made("wrong", 502));
    const c = claim(s, "ordered", { ...COMMON, statement: "the status is 200", control, faithful: [], failsIf: [first, wrong, second, first] }, (v, t) => {
      log.push(`claim on ${v.name}`);
      t.asserting(() => expect(v.status).toBe(200));
    });
    const r = await runClaim(c, "real");
    expect(r.message).toBeUndefined();
    expect(r.green).toBe(true);
    expect(log).toStrictEqual([
      "make real",
      "control on real",
      "claim on real",
      "make first from real",
      "claim on first",
      "dispose first",
      "make second from real",
      "claim on second",
      "dispose second",
      "make wrong",
      "claim on wrong",
      "dispose wrong",
      "dispose real",
    ]);
  });

  it("a failing control must skip the real run and still run the perturbations and in-process runs", async () => {
    const log: string[] = [];
    const s = subject<Svc>({ about: "toy:svc", real: () => svc(500, "hi", "real"), unreachable: () => svc(503, "") });
    const control = claim(s, "k", { ...COMMON, statement: "the status is 200", control: "none", faithful: [standIn(s, "kok", () => svc(200, "hi"))], failsIf: [standIn(s, "kdown", () => svc(500, "hi"))] }, (v, t) => {
      t.asserting(() => expect(v.status).toBe(200));
    });
    const c = claim(
      s,
      "controlled",
      {
        ...COMMON,
        statement: "the reply is hi",
        control,
        faithful: [],
        failsIf: [perturbation(s, "reply_no", (real) => ({ ...real, reply: "no", name: "reply_no" })), standIn(s, "silent", () => svc(200, "", "silent"))],
      },
      (v, t) => {
        log.push(`claim on ${v.name}`);
        t.asserting(() => expect(v.reply).toBe("hi"));
      },
    );
    const r = await runClaim(c, "real");
    expect(r.green).toBe(false);
    const got = reasons(r.message);
    expect(got).toHaveLength(2);
    expect(got[0]).toMatch(/^ {2}control k: needs a pass, got an assertion failure \(AssertionError: expected 500 to be 200 \/\/ Object\.is equality\) at /);
    expect(got[1]).toBe("  the real system: needs a pass, didn't run (skipped: the control failed)");
    expect(log).toStrictEqual(["claim on reply_no", "claim on silent"]);
  });

  it("an already-aborted signal must call nothing, not even real()", async () => {
    let calls = 0;
    const abort = new AbortController();
    abort.abort(new Error("timed out"));
    const s = subject<Svc>({
      about: "toy:svc",
      real: () => {
        calls += 1;
        return svc(200, "hi");
      },
      unreachable: () => svc(503, ""),
    });
    const c = claim(s, "pre_aborted", { ...COMMON, statement: "the status is 200", control: "none", faithful: [standIn(s, "ok", () => svc(200, "hi"))], failsIf: [standIn(s, "down", () => svc(500, "hi"))] }, (_v, t) => {
      t.asserting(() => expect(1).toBe(1));
    });
    await expect(runClaim(c, "real", { signal: abort.signal })).rejects.toThrow(
      "nmax: pre_aborted: stopped, no further run started: the test was aborted (Error: timed out)",
    );
    expect(calls).toBe(0);
  });

  it("after the test's signal aborts, no further run must start and the real value must be disposed", async () => {
    const log: string[] = [];
    const abort = new AbortController();
    const s = subject<Svc>({ about: "toy:svc", real: () => disposable(svc(200, "hi", "real"), log), unreachable: () => svc(503, "") });
    const c = claim(
      s,
      "aborted",
      { ...COMMON, statement: "the status is 200", control: "none", faithful: [], failsIf: [perturbation(s, "p", (real) => svc(500, real.reply, "p"))] },
      (v, t) => {
        log.push(`claim on ${v.name}`);
        if (v.name === "real") abort.abort(new Error("timed out"));
        t.asserting(() => expect(v.status).toBe(200));
      },
    );
    await expect(runClaim(c, "real", { signal: abort.signal })).rejects.toThrow(
      "nmax: aborted: stopped, no further run started: the test was aborted (Error: timed out)",
    );
    expect(log).toStrictEqual(["claim on real", "dispose real"]);
  });
});
