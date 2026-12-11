// The Lean fixtures (spec/lean/fixtures, format v5) as the binding's plain
// data. Each tested claim a declaration can say goes through the declaration
// shape (`Claim`, the one `judge`'s neighbourhoods use); a source claim, and
// a tested claim listing a wrong world or a need under a clause it doesn't
// declare, go in the model's own shape (`RawClaim`) and are counted.
import { readFileSync } from "node:fs";

import type { Binding } from "../../src/native.js";

type Shape = { readonly id: string; readonly about: string };

type TestedEvidence = {
  readonly kind: "verified.test";
  readonly control: string | null;
  readonly faithful: readonly string[];
  readonly fails_if: readonly { readonly clause: string; readonly stand_in: string }[];
  readonly perturbs: readonly { readonly clause: string; readonly perturbation: string }[];
};

export type FixtureClaim = {
  readonly id: string;
  readonly about: string;
  readonly clauses: readonly string[];
  readonly needs: readonly Binding.Need[];
  readonly evidence: TestedEvidence | { readonly kind: "unverified.source" };
};

export type FixtureModel = {
  readonly claims: readonly FixtureClaim[];
  readonly stand_ins: readonly Shape[];
  readonly perturbations: readonly Shape[];
  readonly unreachable: readonly string[];
};

export type ValidateCase = {
  readonly name: string;
  readonly has_duplicate_ids: boolean;
  readonly model: FixtureModel;
  readonly errors: readonly Record<string, string>[];
};

export type VerdictCase = {
  readonly name: string;
  readonly run: FixtureRunTable;
  readonly verdicts: readonly { readonly claim: string; readonly fast: boolean; readonly real_tier: boolean }[];
};

/** Lean's run table: the binding's, with snake_case table names. */
export type FixtureRunTable = {
  readonly stand_in: Binding.ClauseRow[];
  readonly unreachable: Binding.UnreachableRow[];
  readonly real: Binding.RealRow[];
  readonly ctl: Binding.ControlRow[];
  readonly proc: Binding.ClauseRow[];
};

/** Lean's run table as the binding's. */
export const toRunTable = (t: FixtureRunTable): Binding.RunTable => ({
  standIn: t.stand_in,
  unreachable: t.unreachable,
  real: t.real,
  ctl: t.ctl,
  proc: t.proc,
});

export type ValidateFile = { readonly format: "v5"; readonly cases: readonly ValidateCase[] };
export type VerdictFile = {
  readonly format: "v5";
  readonly model: FixtureModel;
  readonly cases: readonly VerdictCase[];
};

/** A fixture file's text, refused unless its format is v5, like the Rust reader. */
export const parseFixture = <T>(name: string, text: string): T => {
  const v = JSON.parse(text) as { readonly format?: unknown };
  if (v.format !== "v5") {
    throw new Error(`${name}.format: ${JSON.stringify(v.format)}, expected "v5"`);
  }
  return v as T;
};

export const readFixture = <T>(name: string): T =>
  parseFixture<T>(name, readFileSync(new URL(`../../../../../spec/lean/fixtures/${name}`, import.meta.url), "utf8"));

/** Why a claim is passed in the model's own shape. */
export type Raw = "source claim" | "under an undeclared clause";

/** Why no declaration made of JS objects can say a claim: a reference to nothing. */
export type Dangling = "control" | "world";

export const rawReason = (c: FixtureClaim): Raw | undefined => {
  const ev = c.evidence;
  if (ev.kind === "unverified.source") return "source claim";
  const undeclared = (k: string): boolean => !c.clauses.includes(k);
  const under = [...ev.fails_if.map((e) => e.clause), ...ev.perturbs.map((e) => e.clause), ...c.needs.map((n) => n.clause)];
  return under.some(undeclared) ? "under an undeclared clause" : undefined;
};

/** The references in `c` to nothing in `m` (a control must be another claim). */
export const dangling = (m: FixtureModel, c: FixtureClaim): readonly Dangling[] => {
  const ev = c.evidence;
  if (ev.kind === "unverified.source") return [];
  const has = (among: readonly Shape[], id: string): boolean => among.some((w) => w.id === id);
  const control = ev.control !== null && !m.claims.some((d) => d !== c && d.id === ev.control);
  const worlds = [
    ...ev.faithful.filter((g) => !has(m.stand_ins, g)),
    ...ev.fails_if.filter((e) => !has(m.stand_ins, e.stand_in)),
    ...ev.perturbs.filter((e) => !has(m.perturbations, e.perturbation)),
  ];
  return [...(control ? ["control" as const] : []), ...worlds.map(() => "world" as const)];
};

/** Keys for the declarations of one model: an interface per `about`, a claim per position, a key per other object. */
const keys = (m: FixtureModel) => {
  const abouts = [...new Set([...m.claims, ...m.stand_ins, ...m.perturbations].map((x) => x.about).concat(m.unreachable))];
  const iface = (about: string): Binding.Interface => ({ key: abouts.indexOf(about), about });
  const claimKey = (c: FixtureClaim): number => abouts.length + m.claims.indexOf(c);
  let next = abouts.length + m.claims.length;
  return { iface, claimKey, key: (): number => next++ };
};

/** The fixture model as the binding's model, its claims in order. */
export const toModel = (m: FixtureModel): Binding.Model => {
  const { iface, claimKey, key } = keys(m);
  // The control's key: the first other claim with its ID; a dangling one gets a fresh key.
  const control = (c: FixtureClaim, id: string | null): Binding.ControlRef => {
    if (id === null) return { kind: "none" };
    const target = m.claims.find((d) => d !== c && d.id === id);
    return { kind: "claim", key: target === undefined ? key() : claimKey(target), id };
  };
  const world = (id: string, fallback: string, among: readonly Shape[]): Binding.World => ({
    key: key(),
    id,
    interface: iface(among.find((w) => w.id === id)?.about ?? fallback),
    dependsOn: [],
  });
  const declared = (c: FixtureClaim, ev: TestedEvidence): Binding.Claim => ({
    key: claimKey(c),
    id: c.id,
    interface: iface(c.about),
    control: control(c, ev.control),
    faithful: ev.faithful.map((g) => world(g, c.about, m.stand_ins)),
    form: {
      kind: "named",
      clauses: c.clauses.map((name, i): Binding.NamedClause => {
        // A clause declared twice: its needs and wrong worlds go under the first.
        if (c.clauses.indexOf(name) !== i) return { name, needs: [], failsIf: [] };
        return {
          name,
          needs: c.needs.filter((n) => n.clause === name).map((n) => n.needs),
          failsIf: [
            ...ev.fails_if
              .filter((e) => e.clause === name)
              .map((e): Binding.WrongWorld => ({ kind: "standIn", world: world(e.stand_in, c.about, m.stand_ins) })),
            ...ev.perturbs
              .filter((e) => e.clause === name)
              .map((e): Binding.WrongWorld => ({
                kind: "perturbation",
                world: world(e.perturbation, c.about, m.perturbations),
              })),
          ],
        };
      }),
    },
  });
  const shape = (w: Shape): Binding.World => ({ key: key(), id: w.id, interface: iface(w.about), dependsOn: [] });
  return {
    claims: m.claims.map((c): Binding.ModelClaim => {
      const ev = c.evidence;
      return rawReason(c) === undefined && ev.kind === "verified.test"
        ? { kind: "declared", claim: declared(c, ev) }
        : { kind: "raw", claim: rawClaim(c, control) };
    }),
    standIns: m.stand_ins.map(shape),
    perturbations: m.perturbations.map(shape),
    unreachable: m.unreachable.map(iface),
  };
};

const rawClaim = (c: FixtureClaim, control: (c: FixtureClaim, id: string | null) => Binding.ControlRef): Binding.RawClaim => {
  const ev = c.evidence;
  return {
    id: c.id,
    about: c.about,
    clauses: [...c.clauses],
    needs: [...c.needs],
    evidence:
      ev.kind === "unverified.source"
        ? { kind: "source" }
        : {
            kind: "tested",
            control: control(c, ev.control),
            faithful: [...ev.faithful],
            failsIf: ev.fails_if.map((e) => ({ clause: e.clause, world: e.stand_in })),
            perturbs: ev.perturbs.map((e) => ({ clause: e.clause, world: e.perturbation })),
          },
  };
};

/** An error as a comparable key: its rule and IDs, not its text. */
export const errorKey = (e: object): string =>
  JSON.stringify(
    Object.fromEntries(
      Object.entries(e)
        .filter(([k, v]) => k !== "text" && v !== undefined && v !== null)
        // Lean's snake_case `stand_in` is the binding's `standIn`.
        .map(([k, v]) => [k === "stand_in" ? "standIn" : k, v])
        .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)),
    ),
  );
