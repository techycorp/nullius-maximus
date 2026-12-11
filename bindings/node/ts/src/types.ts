// The declarations' public types (the archive's ts-wrapper plan, "The
// API"). Each kind is branded, so a position takes only what Rust's paths
// allow there; clause names are typed by the claim's `clauses`. Types are
// erased: every rule is checked again when a declaration runs (declare.ts).

/** The brand every declaration carries, set at run time too. */
export const KIND: unique symbol = Symbol("nmax.kind");

/** Type-only: ties a declaration to its subject's value type, invariantly. */
declare const VALUE: unique symbol;

type Typed<T> = { readonly [VALUE]?: (value: T) => T };

export type Awaitable<T> = T | Promise<T>;

/** A subject: the outside system a claim is about, with its real and unreachable values. */
export type Subject<T> = Typed<T> & { readonly [KIND]: "subject"; readonly about: string };

/** A stand-in (`standIn`): a value made without the real subject. */
export type StandIn<T> = Typed<T> & { readonly [KIND]: "standIn"; readonly name: string };

/** A perturbation: the real subject set up differently, a wrong world of the real tier. */
export type Perturbation<T> = Typed<T> & { readonly [KIND]: "perturbation"; readonly name: string };

/** A claim, as another claim's `control` names it. */
export type Claim<T> = Typed<T> & { readonly [KIND]: "claim"; readonly name: string };

/** An assumption: a belief nothing checks, recorded so it stays visible. */
export type Assumption = {
  readonly [KIND]: "assumption";
  readonly name: string;
  readonly about: string;
  readonly statement: string;
  readonly context: string;
};

/** A source claim: a claim whose evidence is exact quotes from the subject's own pages. */
export type SourceClaim = { readonly [KIND]: "source"; readonly name: string };

/** `exact("…", …)`: a version given as opaque values. */
export type Exact = { readonly [KIND]: "exact"; readonly values: readonly string[] };

/** A range (`">=1.2, <2"`), `"any"`, or `exact(…)`. */
export type Version = string | Exact;

export type WrongWorld<T> = StandIn<T> | Perturbation<T>;

/** Refuses a callback whose result is a promise: await the probe before the clause. */
type Sync<R> = R extends PromiseLike<unknown> ? never : unknown;

/** `t.clause`'s result: Rust's `Option<R>`. */
export type ClauseResult<R> = { readonly passed: true; readonly value: R } | { readonly passed: false };

/** The run handle of a claim declared with `statement`. */
export type StatementRun = {
  readonly asserting: <R>(fn: () => R & Sync<R>) => R;
};

/** The run handle of a claim declared with `clauses`, typed by its clause names. */
export type ClausesRun<C extends string> = {
  readonly clause: <R>(name: C, fn: () => R & Sync<R>) => ClauseResult<R>;
};

type Common<T> = {
  readonly scope: string;
  readonly version: Version;
  readonly dependsOn?: readonly Assumption[];
  readonly control: "none" | Claim<T>;
  readonly faithful?: readonly StandIn<T>[];
  /**
   * The generated test's timeout in milliseconds, for a claim whose runs
   * need longer than the config's `testTimeout` (writer's call 9).
   */
  readonly timeout?: number;
};

/** A claim with one implicit clause. */
export type StatementOptions<T> = Common<T> & {
  readonly statement: string;
  readonly clauses?: never;
  readonly needs?: never;
  readonly failsIf: readonly WrongWorld<T>[];
};

/** A claim with named clauses, each with its wrong worlds. */
export type ClausesOptions<T, C extends string> = Common<T> & {
  readonly clauses: { readonly [K in C]: string };
  readonly statement?: never;
  readonly needs?: { readonly [K in NoInfer<C>]?: readonly Exclude<NoInfer<C>, K>[] };
  readonly failsIf: { readonly [K in NoInfer<C>]: readonly WrongWorld<T>[] };
};

export type StatementBody<T> = (value: T, t: StatementRun) => Awaitable<void>;
export type ClausesBody<T, C extends string> = (value: T, t: ClausesRun<C>) => Awaitable<void>;

export type SubjectOptions<T> = {
  readonly about: string;
  readonly real: () => Awaitable<T>;
  readonly unreachable: () => Awaitable<T>;
  /** The subject's version on the real value, read once per real tier (Decision 43). */
  readonly versionProbe?: (real: T) => string | Promise<string>;
};

export type StandInOptions = { readonly dependsOn?: readonly Assumption[] };

export type AssumptionOptions = {
  readonly about: string;
  readonly statement: string;
  readonly context: string;
};

/** One source: a page and an exact quote from it. */
export type SourcePair = { readonly url: string; readonly quote: string };

export type SourceOptions = {
  readonly about: string;
  readonly statement: string;
  /** Where the quoted pages may differ from the subject our code uses, or that they don't. */
  readonly scope: string;
  /** The versions the quoted pages describe: a range, `"any"`, or `exact("<sha>")` for code at a commit. */
  readonly version: Version;
  readonly dependsOn?: readonly Assumption[];
  readonly sources: readonly SourcePair[];
  /** The generated tests' timeout in milliseconds, as a claim's (writer's call 9). */
  readonly timeout?: number;
  readonly clauses?: never;
};
