import { type Assumption, type AssumptionOptions, type Awaitable, type Claim, type ClausesBody, type ClausesOptions, type Exact, type Perturbation, type SourceClaim, type SourceOptions, type StandIn, type StandInOptions, type StatementBody, type StatementOptions, type Subject, type SubjectOptions } from "./types.js";
export declare function subject<T>(options: SubjectOptions<T>): Subject<T>;
export declare function standIn<T>(subject: Subject<T>, name: string, factory: () => Awaitable<T>, options?: StandInOptions): StandIn<T>;
export declare function perturbation<T>(subject: Subject<T>, name: string, factory: (real: T) => Awaitable<T>): Perturbation<T>;
export declare function exact(...values: readonly [string, ...string[]]): Exact;
/** A claim with one implicit clause, `statement`. */
export declare function claim<T>(subject: Subject<T>, name: string, options: StatementOptions<T>, body: StatementBody<T>): Claim<T>;
/** A claim with named clauses. */
export declare function claim<T, const C extends string>(subject: Subject<T>, name: string, options: ClausesOptions<T, C>, body: ClausesBody<T, C>): Claim<T>;
export declare function assumption(name: string, options: AssumptionOptions): Assumption;
/** A source claim: its evidence is each source's exact quote, found once on its page. */
export declare function source(name: string, options: SourceOptions): SourceClaim;
