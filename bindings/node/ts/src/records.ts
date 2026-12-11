// What each declaration holds, kept beside its public object: the public
// object is what users pass around (identity is the object, writer's call
// 4); the record is what the runner and the plain data read.

/** A declaration's integer key, given when it is declared (writer's call 4). */
let lastKey = 0;
export const nextKey = (): number => ++lastKey;

export type SubjectRecord = {
  readonly kind: "subject";
  readonly key: number;
  readonly about: string;
  readonly real: () => unknown;
  readonly unreachable: () => unknown;
  /** The subject's version probe, when it has one (Decision 43). */
  readonly versionProbe: ((real: unknown) => unknown) | undefined;
};

export type AssumptionRecord = {
  readonly kind: "assumption";
  readonly key: number;
  readonly id: string;
  readonly about: string;
  readonly statement: string;
  readonly context: string;
};

export type StandInRecord = {
  readonly kind: "standIn";
  readonly key: number;
  readonly id: string;
  readonly subject: SubjectRecord;
  readonly make: () => unknown;
  readonly dependsOn: readonly AssumptionRecord[];
};

export type PerturbationRecord = {
  readonly kind: "perturbation";
  readonly key: number;
  readonly id: string;
  readonly subject: SubjectRecord;
  readonly make: (real: unknown) => unknown;
};

export type WorldRecord = StandInRecord | PerturbationRecord;

/** A version as declared: the plain data T4's header words. */
export type VersionData =
  | { readonly kind: "any" }
  | { readonly kind: "range"; readonly text: string }
  | { readonly kind: "exact"; readonly values: readonly string[] };

export type ClauseRecord = {
  readonly name: string;
  readonly text: string;
  readonly needs: readonly string[];
  readonly failsIf: readonly WorldRecord[];
};

export type FormRecord =
  | { readonly kind: "statement"; readonly statement: string; readonly failsIf: readonly WorldRecord[] }
  | { readonly kind: "named"; readonly clauses: readonly ClauseRecord[] };

export type ClaimRecord = {
  readonly kind: "claim";
  readonly key: number;
  readonly id: string;
  readonly subject: SubjectRecord;
  readonly form: FormRecord;
  readonly scope: string;
  readonly version: VersionData;
  readonly dependsOn: readonly AssumptionRecord[];
  readonly control: ClaimRecord | undefined;
  readonly faithful: readonly StandInRecord[];
  /** The generated test's timeout in milliseconds; vitest's when undefined. */
  readonly timeout: number | undefined;
  readonly body: (value: unknown, t: unknown) => unknown;
};

export type SourceRecord = {
  readonly kind: "source";
  readonly key: number;
  readonly id: string;
  readonly about: string;
  readonly statement: string;
  readonly scope: string;
  readonly version: VersionData;
  readonly dependsOn: readonly AssumptionRecord[];
  readonly sources: readonly { readonly url: string; readonly quote: string }[];
  /** The generated tests' timeout in milliseconds; vitest's when undefined. */
  readonly timeout: number | undefined;
};

export type ExactRecord = { readonly kind: "exact"; readonly values: readonly unknown[] };

export type DeclarationRecord =
  | SubjectRecord
  | AssumptionRecord
  | StandInRecord
  | PerturbationRecord
  | ClaimRecord
  | SourceRecord
  | ExactRecord;

const records = new WeakMap<object, DeclarationRecord>();

/** Keeps `record` as the record of the public object `made`, and returns `made`. */
export const recorded = <O extends object>(made: O, record: DeclarationRecord): O => {
  records.set(made, record);
  return made;
};

/** The record of a value nmax made; undefined for anything else. */
export const recordOf = (value: unknown): DeclarationRecord | undefined =>
  typeof value === "object" && value !== null ? records.get(value) : undefined;
