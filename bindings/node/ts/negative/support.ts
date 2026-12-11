// The declarations the type-level cases (cf_*.ts) name; compiles clean.
import { assumption, claim, standIn, perturbation, subject } from "../src/index.js";

export type Geo = { readonly geocode: (address: string) => string };
export type Clock = { readonly now: () => number };

const geo = (answer: string): Geo => ({ geocode: () => answer });

export const GEO = subject<Geo>({ about: "toy:geocoder", real: () => geo("OK"), unreachable: () => geo("down") });
export const CLOCK = subject<Clock>({ about: "toy:clock", real: () => ({ now: () => 0 }), unreachable: () => ({ now: () => 0 }) });
export const stateless = assumption("stateless", { about: "toy:geocoder", statement: "s", context: "c" });
export const faithful = standIn(GEO, "faithful", () => geo("OK"), { dependsOn: [stateless] });
export const zero = standIn(GEO, "zero", () => geo("ZERO_RESULTS"));
export const ok = standIn(GEO, "ok", () => geo("OK"));
export const answersOk = perturbation(GEO, "answers_ok", (real) => real);
export const frozen = standIn(CLOCK, "frozen", () => ({ now: () => 0 }));
export const known = claim(
  GEO,
  "known",
  { statement: "s", scope: "a toy", version: "any", control: "none", faithful: [faithful], failsIf: [zero] },
  (g, t) => {
    t.asserting(() => g.geocode("a") === "OK");
  },
);
export const both = claim(
  GEO,
  "both",
  {
    clauses: { KNOWN: "k", IMPOSSIBLE: "i" },
    scope: "a toy",
    version: "any",
    needs: { IMPOSSIBLE: ["KNOWN"] },
    control: known,
    failsIf: { KNOWN: [zero], IMPOSSIBLE: [ok, answersOk] },
  },
  (g, t) => {
    const r = t.clause("KNOWN", () => g.geocode("a"));
    if (!r.passed) return;
    t.clause("IMPOSSIBLE", () => r.value === "OK");
  },
);
