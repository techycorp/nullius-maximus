// crates/nmax-negative/src/red.rs in TypeScript: claims whose evidence
// doesn't hold. scripts/ts-red-check.mjs runs each test named below alone
// and requires it to fail with output containing these lines
// (`expect: <test> | <line>`) and none of the `never:` lines, and the
// green one to pass. The lines are red.rs's, with TS's IDs (a claim's name,
// no module path), places in ts/red, and TS's own words where its
// vocabulary differs: a thrown Error's cause is "threw: <name>: <message>"
// (Rust: "panicked: <message>"); real()'s failure and a version probe's
// are the thrown Error's cause ("Error: no credentials"), the probe's at
// its place (Rust's `Err` has none); and an assertion failure's cause, one
// line in JS (vitest's expect), shows in parentheses before the place,
// where Rust's assert_eq! message, several lines, follows it.
//
// expect: wrong_passes > nmax_fast | an impossible address returns ZERO_RESULTS
// expect: wrong_passes > nmax_fast | wrong-world stand-in faithful_too: needs an assertion failure, got a pass
// expect: control_fails > nmax_real | a claim whose control fails on the real system
// expect: control_fails > nmax_real | control bad_control: needs a pass, got an assertion failure
// expect: control_fails > nmax_real | the real system: needs a pass, didn't run (skipped: the control failed)
// expect: bad_control > nmax_fast | a control that fails on the real system
// expect: bad_control > nmax_fast | faithful stand-in faithful: needs a pass, got an assertion failure (AssertionError: expected 'ZERO_RESULTS' to be 'OK' // Object.is equality) at ts/red/red.test.ts:
// expect: bad_control > nmax_fast | wrong-world stand-in always_ok: needs an assertion failure, got a pass
// expect: bad_control > nmax_real | a control that fails on the real system
// expect: bad_control > nmax_real | the real system: needs a pass, got an assertion failure (AssertionError: expected 'ZERO_RESULTS' to be 'OK' // Object.is equality) at ts/red/red.test.ts:
// expect: real_errs > nmax_real | a claim whose real system can't be reached
// expect: real_errs > nmax_real | the real system: needs a pass, didn't run (real() failed: Error: no credentials)
// expect: version_outside > nmax_real | a claim whose subject's version moved on
// expect: version_outside > nmax_real |   version: =2.1.339 (toy:probed is 2.1.340)
// expect: version_outside > nmax_real | the version check failed:
// expect: version_outside > nmax_real |   toy:probed is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version
// never: version_outside > nmax_real | the claim's evidence doesn't hold
// expect: version_probe_fails > nmax_real | a claim whose subject's version probe fails
// expect: version_probe_fails > nmax_real |   version: >=1 (its version probe failed)
// expect: version_probe_fails > nmax_real | the version check failed:
// expect: version_probe_fails > nmax_real |   toy:probe-fails's version probe failed (Error: no such file) at ts/red/red.test.ts:
// never: version_probe_fails > nmax_real | the claim's evidence doesn't hold
// expect: cross > nmax_fast | a claim naming a stand-in of another interface
// expect: cross > nmax_fast | about_via_faithful: stand-in faithful_unreached in claim cross's faithful has another about
// expect: noisy > nmax_fast | faithful stand-in down: needs a pass, got an error (threw: Error: connection refused) at ts/red/toy.ts:
// expect: noisy > nmax_fast |   faithful stand-in down: an error at ts/red/toy.ts:
// never: noisy > nmax_fast | caught inside the body
// expect: careless > nmax_fast | ZERO: an impossible address returns ZERO_RESULTS
// expect: careless > nmax_fast | KNOWN: a known address returns OK
// expect: careless > nmax_fast | wrong-world stand-in denied (for clause ZERO), clause KNOWN: needs a pass, got an assertion failure (AssertionError: expected 'REQUEST_DENIED' to be 'OK' // Object.is equality) at ts/red/red.test.ts:
// expect: careless > nmax_fast |   wrong-world stand-in denied: an assertion failure
// expect: careless > nmax_fast |     clause ZERO: failed at ts/red/red.test.ts:
// expect: careless > nmax_fast |     clause KNOWN: failed at ts/red/red.test.ts:
// expect: unreached > nmax_fast | faithful stand-in faithful, clause KNOWN: needs a pass, got not reached
// expect: unreached > nmax_fast |     clause ZERO: passed
// expect: unreached > nmax_fast |     clause KNOWN: not reached
// expect: unreached > nmax_fast |   faithful stand-in faithful: a clause not reached
// never: unreached > nmax_fast | got an error
// expect: lively_unreachable > nmax_fast | unreachable stand-in of toy:lively: needs an assertion failure or an error, got a pass
// expect: cross_perturbed > nmax_fast | a claim naming a perturbation of another interface
// expect: cross_perturbed > nmax_fast | about_via_perturb: perturbation other_about in claim cross_perturbed's perturbs has another about
// expect: depends > nmax_fast | a red claim that depends on an assumption
// expect: depends > nmax_fast |   scope: the toy geocoder in this process: no real subject
// expect: depends > nmax_fast |   version: >=1.2, <2
// expect: depends > nmax_fast |   depends on assumption quota_error: quota exhaustion returns OVER_QUERY_LIMIT
// expect: depends > nmax_fast |   wrong-world stand-in faithful_too: needs an assertion failure, got a pass
// expect: depends > nmax_fast |     depends on assumption retry_after: a 429 carries Retry-After in seconds
// never: depends > nmax_fast | verified by
// never: depends > nmax_fast | proven by
// green: green > nmax_fast
import { expect } from "vitest";

import { type ClausesRun, type StatementRun, claim, standIn, perturbation, subject } from "../src/index.js";
import { QUOTA_ERROR, RETRY_AFTER } from "./assumptions.test.js";
import { GEO, type Geo, geo } from "./toy.js";

const SCOPE = "a toy subject in this test process: no real subject";

const faithful = standIn(GEO, "faithful", () => geo("faithful"));
/** Answers like the real one: as a wrong-world stand-in it passes. */
const faithfulToo = standIn(GEO, "faithful_too", () => geo("faithful"));
const denied = standIn(GEO, "denied", () => geo("denied"));
const alwaysOk = standIn(GEO, "always_ok", () => geo("alwaysOk"));
const alwaysZero = standIn(GEO, "always_zero", () => geo("alwaysZero"));
/** A stand-in that depends on an assumption: every claim using it prints the dependency on its runs. */
const deniedAssumed = standIn(GEO, "denied_assumed", () => geo("denied"), { dependsOn: [RETRY_AFTER] });
/** Unreachable: the probe throws, an error inside the run. */
const down = standIn(GEO, "down", () => geo("down"));

const zeroResults = (g: Geo, t: StatementRun): void => {
  const status = g.geocode("nowhere");
  t.asserting(() => expect(status).toBe("ZERO_RESULTS"));
};

claim(
  GEO,
  "wrong_passes",
  {
    statement: "an impossible address returns ZERO_RESULTS",
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [faithful],
    failsIf: [denied, faithfulToo],
  },
  zeroResults,
);

/** The green control: `dependsOn` on a claim and on a stand-in changes no verdict. */
claim(
  GEO,
  "green",
  {
    statement: "the same claim, with honest stand-ins",
    scope: SCOPE,
    version: "any",
    dependsOn: [QUOTA_ERROR],
    control: "none",
    faithful: [faithful],
    failsIf: [deniedAssumed, alwaysOk],
  },
  zeroResults,
);

/** Red: a wrong-world stand-in passes. Its report shows its scope, version and dependency under the statement. */
claim(
  GEO,
  "depends",
  {
    statement: "a red claim that depends on an assumption",
    scope: "the toy geocoder in this process: no real subject",
    version: ">=1.2, <2",
    dependsOn: [QUOTA_ERROR],
    control: "none",
    faithful: [faithful],
    failsIf: [deniedAssumed, faithfulToo],
  },
  zeroResults,
);

/** Each run throws twice: once caught by the body itself, then the faithful stand-in's error. */
claim(
  GEO,
  "noisy",
  {
    statement: "a claim whose faithful stand-in errors",
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [down],
    failsIf: [denied],
  },
  (g, t) => {
    try {
      throw new Error("caught inside the body");
    } catch {
      // the body's own error, handled: no part of the run's outcome
    }
    zeroResults(g, t);
  },
);

const badControl = claim(
  GEO,
  "bad_control",
  {
    statement: "a control that fails on the real system",
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [faithful],
    failsIf: [alwaysOk],
  },
  (g, t) => {
    const status = g.geocode("nowhere");
    t.asserting(() => expect(status).toBe("OK"));
  },
);

claim(
  GEO,
  "control_fails",
  {
    statement: "a claim whose control fails on the real system",
    scope: SCOPE,
    version: "any",
    control: badControl,
    faithful: [faithful],
    failsIf: [alwaysOk],
  },
  zeroResults,
);

const NO_CREDS = subject<Geo>({
  about: "toy:no-credentials",
  real: () => {
    throw new Error("no credentials");
  },
  unreachable: () => geo("down"),
});

const faithfulUnreached = standIn(NO_CREDS, "faithful_unreached", () => geo("faithful"));
const alwaysOkUnreached = standIn(NO_CREDS, "always_ok_unreached", () => geo("alwaysOk"));

claim(
  NO_CREDS,
  "real_errs",
  {
    statement: "a claim whose real system can't be reached",
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [faithfulUnreached],
    failsIf: [alwaysOkUnreached],
  },
  zeroResults,
);

const PROBED = subject<Geo>({
  about: "toy:probed",
  real: () => geo("faithful"),
  unreachable: () => geo("down"),
  versionProbe: () => "2.1.340",
});

/** The evidence holds; the probe answers a version outside the claim's. */
claim(
  PROBED,
  "version_outside",
  {
    statement: "a claim whose subject's version moved on",
    scope: SCOPE,
    version: "=2.1.339",
    control: "none",
    faithful: [standIn(PROBED, "probed_faithful", () => geo("faithful"))],
    failsIf: [standIn(PROBED, "probed_always_ok", () => geo("alwaysOk"))],
  },
  zeroResults,
);

const PROBE_FAILS = subject<Geo>({
  about: "toy:probe-fails",
  real: () => geo("faithful"),
  unreachable: () => geo("down"),
  versionProbe: () => {
    throw new Error("no such file");
  },
});

/** The evidence holds; the probe fails. */
claim(
  PROBE_FAILS,
  "version_probe_fails",
  {
    statement: "a claim whose subject's version probe fails",
    scope: SCOPE,
    version: ">=1",
    control: "none",
    faithful: [standIn(PROBE_FAILS, "probe_fails_faithful", () => geo("faithful"))],
    failsIf: [standIn(PROBE_FAILS, "probe_fails_always_ok", () => geo("alwaysOk"))],
  },
  zeroResults,
);

claim(
  GEO,
  "cross",
  {
    statement: "a claim naming a stand-in of another interface",
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [faithfulUnreached],
    failsIf: [alwaysOk],
  },
  zeroResults,
);

/** Of the same type as GEO's values, but another subject's `about`. */
const otherAbout = perturbation(NO_CREDS, "other_about", () => geo("alwaysOk"));

claim(
  GEO,
  "cross_perturbed",
  {
    statement: "a claim naming a perturbation of another interface",
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [faithful],
    failsIf: [denied, otherAbout],
  },
  zeroResults,
);

type Both = "ZERO" | "KNOWN";

const BOTH = { ZERO: "an impossible address returns ZERO_RESULTS", KNOWN: "a known address returns OK" } as const;

/** ZERO: the impossible address; KNOWN: a known one. */
const both = (g: Geo, t: ClausesRun<Both>): void => {
  const [nowhere, known] = [g.geocode("nowhere"), g.geocode("1600 Amphitheatre Parkway")];
  t.clause("ZERO", () => expect(nowhere).toBe("ZERO_RESULTS"));
  t.clause("KNOWN", () => expect(known).toBe("OK"));
};

/** `denied` breaks both clauses, filed under ZERO: isolation names KNOWN. */
claim(
  GEO,
  "careless",
  {
    clauses: BOTH,
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [faithful],
    failsIf: { ZERO: [denied], KNOWN: [alwaysZero] },
  },
  both,
);

/** KNOWN is never asserted. */
claim(
  GEO,
  "unreached",
  {
    clauses: BOTH,
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [faithful],
    failsIf: { ZERO: [alwaysOk], KNOWN: [alwaysZero] },
  },
  (g, t) => {
    const nowhere = g.geocode("nowhere");
    t.clause("ZERO", () => expect(nowhere).toBe("ZERO_RESULTS"));
  },
);

const LIVELY = subject<Geo>({ about: "toy:lively", real: () => geo("faithful"), unreachable: () => geo("faithful") });

/** The unreachable stand-in passes every clause. */
claim(
  LIVELY,
  "lively_unreachable",
  {
    clauses: BOTH,
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [standIn(LIVELY, "lively_faithful", () => geo("faithful"))],
    failsIf: {
      ZERO: [standIn(LIVELY, "lively_always_ok", () => geo("alwaysOk"))],
      KNOWN: [standIn(LIVELY, "lively_always_zero", () => geo("alwaysZero"))],
    },
  },
  both,
);
