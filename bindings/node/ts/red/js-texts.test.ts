// The texts made in JS (the archive's ts-wrapper plan, "Texts made in
// JS"): one red claim per text that reaches a claim's output, run alone by
// scripts/ts-red-check.mjs like red.test.ts's. Places are this file's own
// lines: moving a body moves its expected place.
//
// A thrown value's cause: `<name>: <message>`, the name alone for an empty
// message, `String(value)` otherwise, "a thrown value that can't be shown"
// when that throws.
// expect: threw_error > nmax_fast | faithful stand-in answers: needs a pass, got an error (threw: TypeError: not a number: x) at ts/red/js-texts.test.ts:81:9
// expect: threw_no_message > nmax_fast | faithful stand-in answers: needs a pass, got an error (threw: RangeError) at ts/red/js-texts.test.ts:
// expect: threw_string > nmax_fast | faithful stand-in answers: needs a pass, got an error (threw: a string)
// expect: threw_unshowable > nmax_fast | faithful stand-in answers: needs a pass, got an error (threw: a thrown value that can't be shown)
// never: threw_string > nmax_fast | faithful stand-in answers: needs a pass, got an error (threw: a string) at
//
// A run's place (`<file>:<line>:<column>`), its backtrace's frames
// (`at <fn> (<file>:<line>:<column>)`), and a site (`<file>:<line>`).
// expect: threw_error > nmax_fast |   faithful stand-in answers: an error at ts/red/js-texts.test.ts:81:9
// expect: threw_error > nmax_fast |       at probe (ts/red/js-texts.test.ts:81:9)
// expect: sites > nmax_fast | nmax: sites: clause KNOWN: the assertion at ts/red/js-texts.test.ts:143 failed in no wrong world of this tier
// expect: sites > nmax_fast |     clause KNOWN: failed at ts/red/js-texts.test.ts:142:43
//
// The causes only JS detects: a clause callback returning a promise, and a
// throw inside an assertion that isn't an AssertionError (Q79 b).
// expect: clause_promise > nmax_fast | clause KNOWN's assertion returned a promise: await the probe before the clause
// expect: asserting_promise > nmax_fast | t.asserting's assertion returned a promise: await the probe before t.asserting
// expect: clause_not_assertion > nmax_fast | clause KNOWN: the assertion threw TypeError: probe crashed, not an AssertionError
// expect: asserting_not_assertion > nmax_fast | t.asserting: the assertion threw SyntaxError: garbled output, not an AssertionError
//
// A perturbation's value that isn't its own (T5's refusals), and the hint
// a timed-out claim prints after its run names.
// expect: returns_real > nmax_real | perturbation returns_real in the claim's process: needs an assertion failure, didn't run (factory failed: perturbation returns_real returned the real value itself; a perturbation must return a new value)
// expect: copies_dispose > nmax_real | perturbation spread_copy in the claim's process: needs an assertion failure, didn't run (factory failed: perturbation spread_copy's value has the real value's own Symbol.dispose (a spread or copy of the real value?); give the new value its own dispose, or none)
// expect: times_out > nmax_fast | nmax: times_out: faithful stand-in slow
// expect: times_out > nmax_fast | nmax: times_out: the test ended before the claim's runs did; a claim that needs longer sets its `timeout` option (milliseconds), not a test argument
import { expect } from "vitest";

import { type ClausesBody, type StatementBody, claim, standIn, perturbation, subject } from "../src/index.js";
import { GEO, type Geo, geo } from "./toy.js";

const SCOPE = "a toy subject in this test process: no real subject";

const answers = standIn(GEO, "answers", () => geo("faithful"));
const alwaysOk = standIn(GEO, "always_ok", () => geo("alwaysOk"));
const alwaysZero = standIn(GEO, "always_zero", () => geo("alwaysZero"));

/** A claim with `statement`, the faithful `answers` and the wrong world `always_ok`. */
const statementClaim = (name: string, body: StatementBody<Geo>): void => {
  claim(
    GEO,
    name,
    {
      statement: "an impossible address returns ZERO_RESULTS",
      scope: SCOPE,
      version: "any",
      control: "none",
      faithful: [answers],
      failsIf: [alwaysOk],
    },
    body,
  );
};

/** A claim with clauses ZERO and KNOWN: `always_ok` breaks ZERO, `always_zero` KNOWN. */
const clausesClaim = (name: string, body: ClausesBody<Geo, "ZERO" | "KNOWN">): void => {
  claim(
    GEO,
    name,
    {
      clauses: { ZERO: "an impossible address returns ZERO_RESULTS", KNOWN: "a known address returns OK" },
      scope: SCOPE,
      version: "any",
      control: "none",
      faithful: [answers],
      failsIf: { ZERO: [alwaysOk], KNOWN: [alwaysZero] },
    },
    body,
  );
};

const probe = (): never => {
  throw new TypeError("not a number: x");
};

statementClaim("threw_error", () => probe());

statementClaim("threw_no_message", () => {
  throw new RangeError();
});

statementClaim("threw_string", () => {
  throw "a string";
});

statementClaim("threw_unshowable", () => {
  throw Object.create(null);
});

clausesClaim("clause_promise", (g, t) => {
  const [nowhere, known] = [g.geocode("nowhere"), g.geocode("1600 Amphitheatre Parkway")];
  t.clause("ZERO", () => expect(nowhere).toBe("ZERO_RESULTS"));
  // A promise result is refused by the clause's type too; cast, as plain JS would pass it.
  t.clause("KNOWN", (async () => expect(known).toBe("OK")) as unknown as () => void);
});

statementClaim("asserting_promise", (g, t) => {
  const status = g.geocode("nowhere");
  t.asserting((async () => expect(status).toBe("ZERO_RESULTS")) as unknown as () => void);
});

clausesClaim("clause_not_assertion", (g, t) => {
  const nowhere = g.geocode("nowhere");
  t.clause("ZERO", () => expect(nowhere).toBe("ZERO_RESULTS"));
  t.clause("KNOWN", () => {
    throw new TypeError("probe crashed");
  });
});

statementClaim("asserting_not_assertion", (_g, t) => {
  t.asserting(() => {
    throw new SyntaxError("garbled output");
  });
});

/**
 * KNOWN's second site fails in no wrong world (the site note); ZERO's
 * wrong world answers like the real one, so the claim is red.
 */
claim(
  GEO,
  "sites",
  {
    clauses: { ZERO: "an impossible address returns ZERO_RESULTS", KNOWN: "a known address returns OK" },
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [answers],
    failsIf: { ZERO: [standIn(GEO, "answers_too", () => geo("faithful"))], KNOWN: [alwaysZero] },
  },
  (g, t) => {
    const [nowhere, known] = [g.geocode("nowhere"), g.geocode("1600 Amphitheatre Parkway")];
    t.clause("ZERO", () => expect(nowhere).toBe("ZERO_RESULTS"));
    t.clause("KNOWN", () => expect(known).toBe("OK"));
    t.clause("KNOWN", () => expect(typeof known).toBe("string"));
  },
);

type Closable = Geo & { readonly [Symbol.dispose]: () => void };

const closable = (kind: "faithful" | "alwaysOk"): Closable => ({ ...geo(kind), [Symbol.dispose]: () => undefined });

const CLOSABLE = subject<Closable>({ about: "toy:closable", real: () => closable("faithful"), unreachable: () => closable("alwaysOk") });

const realTierClaim = (name: string, wrong: ReturnType<typeof perturbation<Closable>>): void => {
  claim(
    CLOSABLE,
    name,
    {
      statement: "an impossible address returns ZERO_RESULTS",
      scope: SCOPE,
      version: "any",
      control: "none",
      faithful: [standIn(CLOSABLE, `${name}_faithful`, () => closable("faithful"))],
      failsIf: [standIn(CLOSABLE, `${name}_always_ok`, () => closable("alwaysOk")), wrong],
    },
    (g, t) => {
      const status = g.geocode("nowhere");
      t.asserting(() => expect(status).toBe("ZERO_RESULTS"));
    },
  );
};

realTierClaim(
  "returns_real",
  perturbation(CLOSABLE, "returns_real", (real) => real),
);
realTierClaim(
  "copies_dispose",
  perturbation(CLOSABLE, "spread_copy", (real) => ({ ...real, geocode: () => "OK" })),
);

const slow = standIn(GEO, "slow", () => geo("faithful"));

claim(
  GEO,
  "times_out",
  {
    statement: "an impossible address returns ZERO_RESULTS",
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [slow],
    failsIf: [alwaysOk],
    timeout: 1000,
  },
  // The faithful run never settles, so the claim's timeout always ends the test.
  async () => new Promise<void>(() => undefined),
);
