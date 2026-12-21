// The load-time refusals (the archive's ts-wrapper plan, "Negative
// cases"): types are erased, so plain JS (here, `as never` casts) reaches
// every rule, and each declaration is refused when it runs, with the Rust
// macro's message worded for TypeScript. Declared through the runner
// entry, which registers nothing, so the declarations can run inside tests.
import { describe, expect, it } from "vitest";

import { assumption, claim, exact, standIn, perturbation, subject } from "../../src/runner.js";

type Geo = { readonly answer: string };
const geo = (answer: string): Geo => ({ answer });

const GEO = subject<Geo>({ about: "toy:geocoder", real: () => geo("OK"), unreachable: () => geo("down") });
const faithfulGeo = standIn(GEO, "faithful_geo", () => geo("OK"));
const alwaysZero = standIn(GEO, "always_zero", () => geo("ZERO_RESULTS"));
const alwaysOk = standIn(GEO, "always_ok", () => geo("OK"));
const answersOk = perturbation(GEO, "answers_ok", () => geo("OK"));
const stateless = assumption("stateless", { about: "toy:geocoder", statement: "answers don't change", context: "a toy" });
const body = (): void => {};

const STATEMENT = {
  statement: "a known address returns OK",
  scope: "a toy subject in this test process",
  version: "any",
  control: "none",
  faithful: [faithfulGeo],
  failsIf: [alwaysZero],
};

const CLAUSES = {
  clauses: { A: "a known address returns OK", B: "an impossible one returns ZERO_RESULTS" },
  scope: "a toy subject in this test process",
  version: "any",
  control: "none",
  failsIf: { A: [alwaysZero], B: [alwaysOk] },
};

/** A claim with one implicit clause, every key valid, `over` replacing or adding keys. */
const statementClaim = (over: Record<string, unknown> = {}): unknown =>
  claim(GEO, "known_address", { ...STATEMENT, ...over } as never, body);

/** A claim with clauses A and B, every key valid, `over` replacing or adding keys. */
const clausesClaim = (over: Record<string, unknown> = {}): unknown =>
  claim(GEO, "both", { ...CLAUSES, ...over } as never, body);

const without = (o: Record<string, unknown>, ...keys: string[]): Record<string, unknown> =>
  Object.fromEntries(Object.entries(o).filter(([k]) => !keys.includes(k)));

const SCOPE_HINT = "`scope: \"…\"`: where the test's setup differs from real use, or that it doesn't";
const VERSION_HINT =
  "`version: \">=1.2, <2\"`, `\"any\"` for a subject with no version, or `exact(\"…\")` for an opaque one";

describe("valid declarations", () => {
  it("each declaration must be accepted when every rule holds (the control)", () => {
    expect(() => statementClaim()).not.toThrow();
    expect(() => clausesClaim({ needs: { B: ["A"] } })).not.toThrow();
    expect(() => statementClaim({ version: ">=1.2, <2", dependsOn: [stateless] })).not.toThrow();
    expect(() => statementClaim({ version: exact("sha256:0a1b2c3d"), failsIf: [answersOk] })).not.toThrow();
    expect(() => statementClaim({ control: statementClaim() })).not.toThrow();
    expect(() => statementClaim({ timeout: 30_000 })).not.toThrow();
    expect(() => statementClaim({ timeout: 0.5 })).not.toThrow();
    expect(() => standIn(GEO, "s", () => geo("OK"), { dependsOn: [stateless] })).not.toThrow();
  });
});

const CLAIM_CASES: readonly { name: string; make: () => unknown; message: string }[] = [
  { name: "an empty statement", make: () => statementClaim({ statement: " " }), message: "nmax.claim: `statement` is empty" },
  {
    name: "an empty scope",
    make: () => statementClaim({ scope: "" }),
    message: "nmax.claim: `scope` is empty: say where the test's setup differs from real use, or that it doesn't",
  },
  {
    name: "statement and clauses both",
    make: () => clausesClaim({ statement: "s" }),
    message: "nmax.claim: `statement` and `clauses` are exclusive: one implicit clause, or named clauses",
  },
  {
    name: "neither statement nor clauses",
    make: () => claim(GEO, "c", without(STATEMENT, "statement") as never, body),
    message:
      "nmax.claim: `statement` is required (`statement: \"…\"`, or named clauses: `clauses: { K: \"…\", … }`)",
  },
  {
    name: "scope omitted",
    make: () => claim(GEO, "c", without(STATEMENT, "scope") as never, body),
    message: `nmax.claim: \`scope\` is required (${SCOPE_HINT})`,
  },
  {
    name: "version omitted",
    make: () => claim(GEO, "c", without(STATEMENT, "version") as never, body),
    message: `nmax.claim: \`version\` is required (${VERSION_HINT})`,
  },
  {
    name: "scope and version omitted",
    make: () => claim(GEO, "c", without(STATEMENT, "scope", "version") as never, body),
    message: `nmax.claim: \`scope\` and \`version\` are required: ${SCOPE_HINT}; ${VERSION_HINT}`,
  },
  {
    name: "control omitted",
    make: () => claim(GEO, "c", without(STATEMENT, "control") as never, body),
    message: "nmax.claim: `control` is required (`control: \"none\"` or a claim)",
  },
  {
    name: "failsIf omitted",
    make: () => claim(GEO, "c", without(STATEMENT, "failsIf") as never, body),
    message: "nmax.claim: `failsIf` is required (`failsIf: [wrong worlds]`, each a stand-in or a perturbation)",
  },
  {
    name: "needs with statement",
    make: () => statementClaim({ needs: { A: [] } }),
    message: "nmax.claim: `needs` names clauses: declare them with `clauses: { K: \"…\", … }`",
  },
  {
    name: "a keyed failsIf with statement",
    make: () => statementClaim({ failsIf: { A: [alwaysZero] } }),
    message:
      "nmax.claim: `failsIf` keyed by clause needs `clauses`; with `statement`, `failsIf: [wrong worlds]` (stand-ins or perturbations)",
  },
  {
    name: "a flat failsIf with clauses",
    make: () => clausesClaim({ failsIf: [alwaysZero] }),
    message:
      "nmax.claim: with `clauses`, `failsIf` lists each clause's wrong worlds: `failsIf: { K: [wrong worlds], … }` (stand-ins or perturbations)",
  },
  { name: "empty clauses", make: () => clausesClaim({ clauses: {}, failsIf: {} }), message: "nmax.claim: `clauses` is empty" },
  {
    name: "a reserved clause name",
    make: () => clausesClaim({ clauses: { CLAIM: "c" }, failsIf: { CLAIM: [alwaysZero] } }),
    message: "nmax.claim: `CLAIM` is reserved; name the clause otherwise",
  },
  {
    name: "a lowercase clause name",
    make: () => clausesClaim({ clauses: { known: "k" }, failsIf: { known: [alwaysZero] } }),
    message: "nmax.claim: clause name `known` isn't an uppercase identifier (e.g. `RETURNS_OK`)",
  },
  {
    name: "an empty clause text",
    make: () => clausesClaim({ clauses: { A: "a", B: "" } }),
    message: "nmax.claim: clause `B`'s text is empty",
  },
  {
    name: "a failsIf key not declared",
    make: () => clausesClaim({ failsIf: { A: [alwaysZero], B: [alwaysOk], X: [answersOk] } }),
    message: "nmax.claim: no clause `X` in `clauses`",
  },
  {
    name: "a wrong world under two clauses",
    make: () => clausesClaim({ failsIf: { A: [alwaysZero], B: [alwaysOk, alwaysZero] } }),
    message: "nmax.claim: `always_zero` is listed under clauses A and B: a wrong world serves one clause",
  },
  {
    name: "a needs key not declared",
    make: () => clausesClaim({ needs: { X: ["A"] } }),
    message: "nmax.claim: no clause `X` in `clauses`",
  },
  {
    name: "a needed clause not declared",
    make: () => clausesClaim({ needs: { B: ["X"] } }),
    message: "nmax.claim: no clause `X` in `clauses`",
  },
  {
    name: "a self-need",
    make: () => clausesClaim({ needs: { A: ["A"] } }),
    message: "nmax.claim: clause A needs itself: `needs` is acyclic",
  },
  {
    name: "a cycle",
    make: () => clausesClaim({ needs: { A: ["B"], B: ["A"] } }),
    message: "nmax.claim: clause A needs B, which needs A (directly or through other clauses): `needs` is acyclic",
  },
  {
    name: "a clause with no wrong world",
    make: () => clausesClaim({ failsIf: { A: [alwaysZero], B: [] } }),
    message:
      "nmax.claim: clause `B` has no wrong world: list a stand-in or a perturbation under it in `failsIf: { B: [wrong worlds], … }`",
  },
  {
    name: "a clause missing from a keyed failsIf",
    make: () => clausesClaim({ failsIf: { A: [alwaysZero] } }),
    message:
      "nmax.claim: clause `B` has no wrong world: list a stand-in or a perturbation under it in `failsIf: { B: [wrong worlds], … }`",
  },
  {
    name: "a version neither a range, any, nor exact",
    make: () => statementClaim({ version: 1.2 }),
    message: "nmax.claim: `version` is a range (`\">=1.2, <2\"`), `\"any\"`, or `exact(\"…\", …)`, not a number",
  },
  {
    name: "exact with a value that isn't a string",
    make: () => statementClaim({ version: (exact as (...v: unknown[]) => unknown)("a", 2) }),
    message: "nmax.claim: `version` is a range (`\">=1.2, <2\"`), `\"any\"`, or `exact(\"…\", …)`, not exact(…) with a number",
  },
  // The type-level cases with their types bypassed.
  {
    name: "control a stand-in",
    make: () => statementClaim({ control: alwaysZero }),
    message: "nmax.claim: `control` is \"none\" or a claim, not the stand-in `always_zero`",
  },
  {
    name: "control a perturbation",
    make: () => statementClaim({ control: answersOk }),
    message: "nmax.claim: `control` is \"none\" or a claim, not the perturbation `answers_ok`",
  },
  {
    name: "control an assumption",
    make: () => statementClaim({ control: stateless }),
    message: "nmax.claim: `control` is \"none\" or a claim, not the assumption `stateless`",
  },
  {
    name: "control misspelt",
    make: () => statementClaim({ control: "nnoe" }),
    message: "nmax.claim: `control` is \"none\" or a claim, not the string \"nnoe\"",
  },
  {
    name: "faithful a claim",
    make: () => statementClaim({ faithful: [statementClaim()] }),
    message: "nmax.claim: `faithful` lists stand-ins (made by `standIn`), not the claim `known_address`",
  },
  {
    name: "faithful a perturbation",
    make: () => statementClaim({ faithful: [answersOk] }),
    message: "nmax.claim: `faithful` lists stand-ins (made by `standIn`), not the perturbation `answers_ok`",
  },
  {
    name: "failsIf a claim",
    make: () => statementClaim({ failsIf: [statementClaim()] }),
    message: "nmax.claim: `failsIf` lists wrong worlds, each a stand-in or a perturbation, not the claim `known_address`",
  },
  {
    name: "failsIf an assumption",
    make: () => clausesClaim({ failsIf: { A: [alwaysZero], B: [stateless] } }),
    message: "nmax.claim: `failsIf` lists wrong worlds, each a stand-in or a perturbation, not the assumption `stateless`",
  },
  {
    name: "dependsOn a claim",
    make: () => statementClaim({ dependsOn: [statementClaim()] }),
    message: "nmax.claim: `dependsOn` lists assumptions, not the claim `known_address`",
  },
  {
    name: "dependsOn a stand-in",
    make: () => statementClaim({ dependsOn: [alwaysOk] }),
    message: "nmax.claim: `dependsOn` lists assumptions, not the stand-in `always_ok`",
  },
  {
    name: "dependsOn a perturbation",
    make: () => statementClaim({ dependsOn: [answersOk] }),
    message: "nmax.claim: `dependsOn` lists assumptions, not the perturbation `answers_ok`",
  },
  {
    name: "an unknown key",
    make: () => statementClaim({ fails_if: [alwaysZero] }),
    message:
      "nmax.claim: unknown key `fails_if`; expected statement, clauses, scope, version, dependsOn, needs, control, faithful, failsIf or timeout",
  },
  {
    name: "a timeout that isn't a number",
    make: () => statementClaim({ timeout: "30s" }),
    message: "nmax.claim: `timeout` is a positive number of milliseconds, not the string \"30s\"",
  },
  {
    name: "a timeout of zero",
    make: () => statementClaim({ timeout: 0 }),
    message: "nmax.claim: `timeout` is a positive number of milliseconds, not 0",
  },
  {
    name: "a negative timeout",
    make: () => statementClaim({ timeout: -1 }),
    message: "nmax.claim: `timeout` is a positive number of milliseconds, not -1",
  },
  {
    name: "a timeout that isn't finite",
    make: () => statementClaim({ timeout: Number.POSITIVE_INFINITY }),
    message: "nmax.claim: `timeout` is a positive number of milliseconds, not Infinity",
  },
  {
    name: "a timeout that is NaN",
    make: () => statementClaim({ timeout: Number.NaN }),
    message: "nmax.claim: `timeout` is a positive number of milliseconds, not NaN",
  },
  {
    name: "a subject that isn't one",
    make: () => claim(alwaysZero as never, "c", STATEMENT as never, body),
    message: "nmax.claim: the first argument is a subject (made by `subject`), not the stand-in `always_zero`",
  },
  {
    name: "an empty name",
    make: () => claim(GEO, "", STATEMENT as never, body),
    message: "nmax.claim: the name is empty",
  },
  {
    name: "a name that isn't a string",
    make: () => claim(GEO, 7 as never, STATEMENT as never, body),
    message: "nmax.claim: the name is a string, not a number",
  },
  {
    name: "options that aren't an object",
    make: () => claim(GEO, "c", "none" as never, body),
    message: "nmax.claim: the options are an object, not the string \"none\"",
  },
  {
    name: "a statement that isn't a string",
    make: () => statementClaim({ statement: 3 }),
    message: "nmax.claim: `statement` is a string, not a number",
  },
  {
    name: "a clause text that isn't a string",
    make: () => clausesClaim({ clauses: { A: "a", B: null } }),
    message: "nmax.claim: clause `B`'s text is a string, not null",
  },
  {
    name: "needs of another shape",
    make: () => clausesClaim({ needs: { B: "A" } }),
    message:
      "nmax.claim: `needs` is an object of clause names to lists of clause names, not an object whose `B` is the string \"A\"",
  },
  {
    name: "failsIf of another shape",
    make: () => clausesClaim({ failsIf: { A: alwaysZero, B: [alwaysOk] } }),
    message:
      "nmax.claim: `failsIf` is a list of wrong worlds or an object of clause names to lists of them, not an object whose `A` is an object",
  },
  {
    name: "faithful that isn't a list",
    make: () => statementClaim({ faithful: faithfulGeo }),
    message: "nmax.claim: `faithful` is a list, not an object",
  },
  {
    name: "a body that isn't a function",
    make: () => claim(GEO, "c", STATEMENT as never, undefined as never),
    message: "nmax.claim: the body is a function, not undefined",
  },
];

describe("claim", () => {
  it.each(CLAIM_CASES)("claim must refuse $name", ({ make, message }) => {
    expect(make).toThrow(new Error(message));
  });
});

// The version grammar's messages, one per refusal (crates/nmax-negative's cf_version_*).
const VERSION_CASES: readonly { version: unknown; message: string }[] = [
  { version: "", message: "the range is empty" },
  { version: ">=1,", message: "comparison 2 is blank" },
  { version: ">=1 ,<2", message: "`>=1 `: a space where none is allowed" },
  { version: "1.2", message: "`1.2` has no operator" },
  { version: "~1.2", message: "`~` isn't supported" },
  { version: "=1.*", message: "`*` isn't supported" },
  { version: ">=1 || <0.5", message: "`||` isn't supported" },
  { version: "!=1", message: "`!=1` doesn't start with an operator" },
  { version: ">=", message: "`>=` has no version after its operator" },
  { version: "=1..2", message: "`1..2` has an empty part" },
  { version: "=1.2.", message: "`1.2.` ends with `.`" },
  { version: "=V1.2", message: "`V1.2`: the only prefix a version may have is one lowercase `v`" },
  { version: "=1.2.0-rc1", message: "`1.2.0-rc1`: pre-releases and build suffixes aren't supported" },
  { version: "=1.2.x", message: "`1.2.x`: each part of a version is digits only" },
  { version: ">=2, <1", message: "no version meets every comparison of `>=2, <1`" },
  { version: [], message: "`exact()` lists no value" },
  { version: ["sha256:0a1b2c3d", ""], message: "`exact` has an empty value" },
  { version: ["sha256:0a1b2c3d", "1.2.0"], message: "`1.2.0` is a version: write `=1.2.0`" },
];

/** A list stands for `exact(…)` of its values. */
const versionOf = (v: unknown): unknown =>
  Array.isArray(v) ? (exact as (...values: unknown[]) => unknown)(...v) : v;

describe("version", () => {
  it.each(VERSION_CASES)("claim must refuse the version $version", ({ version, message }) => {
    expect(() => statementClaim({ version: versionOf(version) })).toThrow(`nmax.claim: \`version\`: ${message}`);
  });
});

const OTHER_CASES: readonly { name: string; make: () => unknown; message: string }[] = [
  {
    name: "a stand-in with an unknown key",
    make: () => standIn(GEO, "f", () => geo("OK"), { depends_on: [] } as never),
    message: "nmax.standIn: unknown key `depends_on`; expected dependsOn",
  },
  {
    name: "a stand-in whose factory isn't a function",
    make: () => standIn(GEO, "f", geo("OK") as never),
    message: "nmax.standIn: the factory is a function, not an object",
  },
  {
    name: "a stand-in depending on a claim",
    make: () => standIn(GEO, "f", () => geo("OK"), { dependsOn: [statementClaim()] } as never),
    message: "nmax.standIn: `dependsOn` lists assumptions, not the claim `known_address`",
  },
  {
    name: "a stand-in of something that isn't a subject",
    make: () => standIn(stateless as never, "f", () => geo("OK")),
    message: "nmax.standIn: the first argument is a subject (made by `subject`), not the assumption `stateless`",
  },
  {
    name: "a stand-in with an empty name",
    make: () => standIn(GEO, " ", () => geo("OK")),
    message: "nmax.standIn: the name is empty",
  },
  {
    name: "a perturbation with dependsOn",
    make: () => (perturbation as (...a: unknown[]) => unknown)(GEO, "p", () => geo("OK"), { dependsOn: [stateless] }),
    message:
      "nmax.perturbation: a perturbation has no `dependsOn`: it is the real subject set up differently; the claims listing it can declare their own",
  },
  {
    name: "a perturbation with other options",
    make: () => (perturbation as (...a: unknown[]) => unknown)(GEO, "p", () => geo("OK"), { scope: "s" }),
    message: "nmax.perturbation: a perturbation takes no options",
  },
  {
    name: "a perturbation whose factory isn't a function",
    make: () => perturbation(GEO, "p", "x" as never),
    message: "nmax.perturbation: the factory is a function, not the string \"x\"",
  },
  {
    name: "a subject without about",
    make: () => subject({ real: () => geo("OK"), unreachable: () => geo("down") } as never),
    message: "nmax.subject: `about` is required",
  },
  {
    name: "a subject whose real isn't a function",
    make: () => subject({ about: "a", real: geo("OK"), unreachable: () => geo("down") } as never),
    message: "nmax.subject: `real` is a function, not an object",
  },
  {
    name: "a subject with an unknown key",
    make: () => subject({ about: "a", real: () => 1, unreachable: () => 1, blockOn: () => 1 } as never),
    message: "nmax.subject: unknown key `blockOn`; expected about, real, unreachable or versionProbe",
  },
  {
    name: "a subject whose versionProbe isn't a function",
    make: () => subject({ about: "a", real: () => 1, unreachable: () => 1, versionProbe: "x" } as never),
    message: "nmax.subject: `versionProbe` is a function, not the string \"x\"",
  },
  {
    name: "an assumption with an empty about",
    make: () => assumption("a", { about: "", statement: "s", context: "c" }),
    message: "nmax.assumption: an assumption's `about` is empty",
  },
  {
    name: "an assumption with an empty statement",
    make: () => assumption("a", { about: "x", statement: "\n", context: "c" }),
    message: "nmax.assumption: an assumption's `statement` is empty",
  },
  {
    name: "an assumption with an empty context",
    make: () => assumption("a", { about: "x", statement: "s", context: " " }),
    message:
      "nmax.assumption: an assumption's `context` is empty: say how the belief was formed (where it was seen, the date and version)",
  },
  {
    name: "an assumption with context omitted",
    make: () => assumption("a", { about: "x", statement: "s" } as never),
    message: "nmax.assumption: `context` is required (`context: \"…\"`)",
  },
  {
    name: "an assumption with an unknown key",
    make: () => assumption("a", { about: "x", statement: "s", context: "c", scope: "y" } as never),
    message: "nmax.assumption: unknown key `scope`; expected about, statement or context",
  },
  {
    name: "an assumption whose statement isn't a string",
    make: () => assumption("a", { about: "x", statement: ["s"], context: "c" } as never),
    message: "nmax.assumption: `statement` is a string, not an array",
  },
];

describe("stand-ins, perturbations, subjects, assumptions", () => {
  it.each(OTHER_CASES)("the declaration must refuse $name", ({ make, message }) => {
    expect(make).toThrow(new Error(message));
  });

  it("subject must accept a versionProbe function, sync or async", () => {
    const sync = subject({ about: "a", real: () => 1, unreachable: () => 1, versionProbe: () => "1.2.3" });
    const async = subject({ about: "b", real: () => 1, unreachable: () => 1, versionProbe: async () => "1.2.3" });
    expect([sync.about, async.about]).toStrictEqual(["a", "b"]);
  });
});

/** The message `make` throws, or "returned". */
const thrown = (make: () => unknown): string => {
  try {
    make();
  } catch (e) {
    return e instanceof Error ? e.message : String(e);
  }
  return "returned";
};

// Rust's key names and `key = value` syntax; an unknown key echoed back is
// the user's own spelling, so it is left out.
const RUST_SPELLINGS = ["fails_if", "depends_on", " = [", " = \"", " = none"];

describe("TypeScript's words", () => {
  const all = [
    ...CLAIM_CASES.map((c) => c.make),
    ...VERSION_CASES.map((c) => () => statementClaim({ version: versionOf(c.version) })),
    ...OTHER_CASES.map((c) => c.make),
  ];
  it.each(all.map((make, i) => ({ i, make })))("refusal $i must write no key in Rust's spelling", ({ make }) => {
    const message = thrown(make);
    expect(message).toMatch(/^nmax\./);
    const own = message.replace(/unknown key `[^`]*`/g, "unknown key");
    for (const spelling of RUST_SPELLINGS) expect(own).not.toContain(spelling);
  });
});
