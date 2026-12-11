// A declared claim as the binding's plain data (writer's calls 4 and 6):
// every declaration and subject by its integer key, so two sharing an ID
// stay two; the declaration's texts beside it for the report's header.
import type * as Binding from "../native/binding.js";
import type { AssumptionRecord, ClaimRecord, SubjectRecord, VersionData, WorldRecord } from "./records.js";
import { recordOf } from "./records.js";
import type { Claim } from "./types.js";

/** A claim's plain data: what `validate`, `plan` and `judge` take, and its texts. */
export type ClaimData = {
  readonly claim: Binding.Claim;
  readonly statement: string | undefined;
  readonly clauses: readonly { readonly name: string; readonly text: string }[];
  readonly scope: string;
  readonly version: VersionData;
  readonly dependsOn: readonly Binding.Dependency[];
};

const iface = (s: SubjectRecord): Binding.Interface => ({ key: s.key, about: s.about });

const dependency = (a: AssumptionRecord): Binding.Dependency => ({ id: a.id, statement: a.statement });

const worldData = (w: WorldRecord): Binding.World => ({
  key: w.key,
  id: w.id,
  interface: iface(w.subject),
  dependsOn: w.kind === "standIn" ? w.dependsOn.map(dependency) : [],
});

const wrongWorld = (w: WorldRecord): Binding.WrongWorld =>
  w.kind === "standIn" ? { kind: "standIn", world: worldData(w) } : { kind: "perturbation", world: worldData(w) };

const form = (c: ClaimRecord): Binding.Form =>
  c.form.kind === "statement"
    ? { kind: "statement", failsIf: c.form.failsIf.map(wrongWorld) }
    : {
        kind: "named",
        clauses: c.form.clauses.map((k) => ({ name: k.name, needs: [...k.needs], failsIf: k.failsIf.map(wrongWorld) })),
      };

const bindingClaim = (c: ClaimRecord): Binding.Claim => ({
  key: c.key,
  id: c.id,
  interface: iface(c.subject),
  control: c.control === undefined ? { kind: "none" } : { kind: "claim", key: c.control.key, id: c.control.id },
  faithful: c.faithful.map(worldData),
  form: form(c),
});

/** The record of a claim nmax declared. */
export const claimRecord = <T>(c: Claim<T>): ClaimRecord => {
  const record = recordOf(c);
  if (record?.kind !== "claim") throw new Error("nmax: not a claim declared by nmax");
  return record;
};

export const claimData = <T>(c: Claim<T>): ClaimData => {
  const r = claimRecord(c);
  return {
    claim: bindingClaim(r),
    statement: r.form.kind === "statement" ? r.form.statement : undefined,
    clauses: r.form.kind === "named" ? r.form.clauses.map(({ name, text }) => ({ name, text })) : [],
    scope: r.scope,
    version: r.version,
    dependsOn: r.dependsOn.map(dependency),
  };
};

/** The claim and its control's declaration, as `validate` and `judge` take them. */
export const neighbourhoodOf = <T>(c: Claim<T>): Binding.Neighbourhood => {
  const r = claimRecord(c);
  return r.control === undefined
    ? { claim: bindingClaim(r) }
    : { claim: bindingClaim(r), control: bindingClaim(r.control) };
};
