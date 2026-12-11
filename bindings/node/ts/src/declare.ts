// The declarations without registration (writer's call 17's runner entry
// builds on these; the vitest entry adds registration, writer's call 19).
// Each runs the binding's check on its arguments as found (shape.ts) and
// throws the refusals, worded by the core, before it makes anything.
import type * as Binding from "../native/binding.js";
import { binding } from "./native.js";
import {
  type AssumptionRecord,
  type ClaimRecord,
  type ClauseRecord,
  type FormRecord,
  type SourceRecord,
  type StandInRecord,
  type SubjectRecord,
  type VersionData,
  type WorldRecord,
  nextKey,
  recordOf,
  recorded,
} from "./records.js";
import * as shape from "./shape.js";
import {
  type Assumption,
  type AssumptionOptions,
  type Awaitable,
  type Claim,
  type ClausesBody,
  type ClausesOptions,
  type Exact,
  KIND,
  type Perturbation,
  type SourceClaim,
  type SourceOptions,
  type StandIn,
  type StandInOptions,
  type StatementBody,
  type StatementOptions,
  type Subject,
  type SubjectOptions,
} from "./types.js";

/** Throws the refusals a check returned, if any. */
const refuse = (refusals: readonly string[]): void => {
  if (refusals.length > 0) throw new Error(refusals.join("\n"));
};

const fields = (value: unknown): Readonly<Record<string, unknown>> =>
  typeof value === "object" && value !== null ? (value as Record<string, unknown>) : {};

/** The record nmax made for `value`, of the kind a passed check guarantees. */
function checked<K extends ClaimRecord["kind"] | SubjectRecord["kind"] | StandInRecord["kind"] | AssumptionRecord["kind"]>(
  value: unknown,
  kind: K,
): Extract<ClaimRecord | SubjectRecord | StandInRecord | AssumptionRecord, { kind: K }> {
  const record = recordOf(value);
  if (record?.kind !== kind) throw new Error(`nmax: internal: a checked ${kind} has no record`);
  return record as Extract<ClaimRecord | SubjectRecord | StandInRecord | AssumptionRecord, { kind: K }>;
}

const world = (value: unknown): WorldRecord => {
  const record = recordOf(value);
  if (record?.kind !== "standIn" && record?.kind !== "perturbation")
    throw new Error("nmax: internal: a checked wrong world has no record");
  return record;
};

const list = (value: unknown): readonly unknown[] => (Array.isArray(value) ? value : []);

export function subject<T>(options: SubjectOptions<T>): Subject<T>;
export function subject(options: unknown): unknown {
  const o = fields(options);
  refuse(
    binding.checkSubject({
      options: shape.options(options),
      about: shape.text(o.about),
      real: shape.callable(o.real),
      unreachable: shape.callable(o.unreachable),
      versionProbe: shape.callable(o.versionProbe),
    }),
  );
  const record: SubjectRecord = {
    kind: "subject",
    key: nextKey(),
    about: o.about as string,
    real: o.real as () => unknown,
    unreachable: o.unreachable as () => unknown,
    versionProbe: o.versionProbe as ((real: unknown) => unknown) | undefined,
  };
  return recorded(Object.freeze({ [KIND]: "subject", about: record.about }), record);
}

export function standIn<T>(subject: Subject<T>, name: string, factory: () => Awaitable<T>, options?: StandInOptions): StandIn<T>;
export function standIn(subject: unknown, name: unknown, factory: unknown, options?: unknown): unknown {
  const o = fields(options);
  refuse(
    binding.checkStandIn({
      subject: shape.ref(subject),
      name: shape.text(name),
      factory: shape.callable(factory),
      options: shape.options(options),
      dependsOn: shape.refs(o.dependsOn),
    }),
  );
  const record: StandInRecord = {
    kind: "standIn",
    key: nextKey(),
    id: name as string,
    subject: checked(subject, "subject"),
    make: factory as () => unknown,
    dependsOn: list(o.dependsOn).map((a) => checked(a, "assumption")),
  };
  return recorded(Object.freeze({ [KIND]: "standIn", name: record.id }), record);
}

export function perturbation<T>(subject: Subject<T>, name: string, factory: (real: T) => Awaitable<T>): Perturbation<T>;
export function perturbation(subject: unknown, name: unknown, factory: unknown, options?: unknown): unknown {
  refuse(
    binding.checkPerturbation({
      subject: shape.ref(subject),
      name: shape.text(name),
      factory: shape.callable(factory),
      options: shape.options(options),
    }),
  );
  return recorded(Object.freeze({ [KIND]: "perturbation", name: name as string }), {
    kind: "perturbation",
    key: nextKey(),
    id: name as string,
    subject: checked(subject, "subject"),
    make: factory as (real: unknown) => unknown,
  });
}

export function exact(...values: readonly [string, ...string[]]): Exact;
export function exact(...values: readonly unknown[]): unknown {
  return recorded(Object.freeze({ [KIND]: "exact", values: Object.freeze([...values]) }), {
    kind: "exact",
    values: [...values],
  });
}

const versionData = (v: Binding.VersionValue): VersionData => {
  switch (v.kind) {
    case "any":
      return { kind: "any" };
    case "range":
      return { kind: "range", text: v.text };
    case "exact":
      return { kind: "exact", values: v.values };
    default:
      throw new Error(`nmax: internal: a checked version is ${v.kind}`);
  }
};

const unique = (names: readonly string[]): readonly string[] => [...new Set(names)];

/** The clauses as declared, each with what it needs and its wrong worlds. */
const formOf = (o: Readonly<Record<string, unknown>>): FormRecord => {
  if (o.clauses === undefined)
    return { kind: "statement", statement: o.statement as string, failsIf: list(o.failsIf).map(world) };
  const needs = fields(o.needs);
  const failsIf = fields(o.failsIf);
  const clauses: readonly ClauseRecord[] = Object.entries(fields(o.clauses)).map(([name, text]) => ({
    name,
    text: text as string,
    needs: unique(list(needs[name]) as string[]),
    failsIf: list(failsIf[name]).map(world),
  }));
  return { kind: "named", clauses };
};

/** A claim with one implicit clause, `statement`. */
export function claim<T>(subject: Subject<T>, name: string, options: StatementOptions<T>, body: StatementBody<T>): Claim<T>;
/** A claim with named clauses. */
export function claim<T, const C extends string>(
  subject: Subject<T>,
  name: string,
  options: ClausesOptions<T, C>,
  body: ClausesBody<T, C>,
): Claim<T>;
export function claim(subject: unknown, name: unknown, options: unknown, body: unknown): unknown {
  const o = fields(options);
  const version = shape.version(o.version);
  refuse(
    binding.checkClaim({
      subject: shape.ref(subject),
      name: shape.text(name),
      options: shape.options(options),
      statement: shape.text(o.statement),
      clauses: shape.clauses(o.clauses),
      needs: shape.needs(o.needs),
      scope: shape.text(o.scope),
      version,
      dependsOn: shape.refs(o.dependsOn),
      control: shape.control(o.control),
      faithful: shape.refs(o.faithful),
      failsIf: shape.failsIf(o.failsIf),
      timeout: shape.millis(o.timeout),
      body: shape.callable(body),
    }),
  );
  const record: ClaimRecord = {
    kind: "claim",
    key: nextKey(),
    id: name as string,
    subject: checked(subject, "subject"),
    form: formOf(o),
    scope: o.scope as string,
    version: versionData(version),
    dependsOn: list(o.dependsOn).map((a) => checked(a, "assumption")),
    control: o.control === "none" ? undefined : checked(o.control, "claim"),
    faithful: list(o.faithful).map((f) => checked(f, "standIn")),
    timeout: o.timeout as number | undefined,
    body: body as ClaimRecord["body"],
  };
  return recorded(Object.freeze({ [KIND]: "claim", name: record.id }), record);
}

export function assumption(name: string, options: AssumptionOptions): Assumption;
export function assumption(name: unknown, options: unknown): unknown {
  const o = fields(options);
  refuse(
    binding.checkAssumption({
      name: shape.text(name),
      options: shape.options(options),
      about: shape.text(o.about),
      statement: shape.text(o.statement),
      context: shape.text(o.context),
    }),
  );
  const record: AssumptionRecord = {
    kind: "assumption",
    key: nextKey(),
    id: name as string,
    about: o.about as string,
    statement: o.statement as string,
    context: o.context as string,
  };
  const { id, about, statement, context } = record;
  return recorded(Object.freeze({ [KIND]: "assumption", name: id, about, statement, context }), record);
}

/** A source claim: its evidence is each source's exact quote, found once on its page. */
export function source(name: string, options: SourceOptions): SourceClaim;
export function source(name: unknown, options: unknown): unknown {
  const o = fields(options);
  const version = shape.version(o.version);
  refuse(
    binding.checkSource({
      name: shape.text(name),
      options: shape.options(options),
      about: shape.text(o.about),
      statement: shape.text(o.statement),
      scope: shape.text(o.scope),
      version,
      dependsOn: shape.refs(o.dependsOn),
      sources: shape.sources(o.sources),
      timeout: shape.millis(o.timeout),
    }),
  );
  const record: SourceRecord = {
    kind: "source",
    key: nextKey(),
    id: name as string,
    about: o.about as string,
    statement: o.statement as string,
    scope: o.scope as string,
    version: versionData(version),
    dependsOn: list(o.dependsOn).map((a) => checked(a, "assumption")),
    sources: list(o.sources).map((p) => {
      const { url, quote } = fields(p);
      return { url: url as string, quote: quote as string };
    }),
    timeout: o.timeout as number | undefined,
  };
  return recorded(Object.freeze({ [KIND]: "source", name: record.id }), record);
}
