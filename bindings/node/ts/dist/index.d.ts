import { NmaxRed } from "./tier-test.js";
import type { Assumption, AssumptionOptions, Claim, ClausesBody, ClausesOptions, SourceClaim, SourceOptions, StatementBody, StatementOptions, Subject } from "./types.js";
export { exact, standIn, perturbation, subject } from "./declare.js";
export { NmaxRed };
export type * from "./types.js";
/** A claim with one implicit clause, `statement`; registers `<name> > nmax_fast`, and `<name> > nmax_real` under `NMAX_REAL=1`. */
export declare function claim<T>(subject: Subject<T>, name: string, options: StatementOptions<T>, body: StatementBody<T>): Claim<T>;
/** A claim with named clauses; registers `<name> > nmax_fast`, and `<name> > nmax_real` under `NMAX_REAL=1`. */
export declare function claim<T, const C extends string>(subject: Subject<T>, name: string, options: ClausesOptions<T, C>, body: ClausesBody<T, C>): Claim<T>;
/** An assumption; registers `<name> > nmax_assumption`. */
export declare function assumption(name: string, options: AssumptionOptions): Assumption;
/** A source claim; registers `<name> > nmax_fast`, and `<name> > nmax_real` under `NMAX_REAL=1`. */
export declare function source(name: string, options: SourceOptions): SourceClaim;
