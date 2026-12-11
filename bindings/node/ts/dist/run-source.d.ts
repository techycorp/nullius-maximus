import type * as Binding from "../native/binding.js";
import { type SourceRecord } from "./records.js";
import type { Tier } from "./run-claim.js";
import type { SourceClaim } from "./types.js";
export type RunSourceOptions = {
    /** The directory git asks about for the claim's own repo: the declaring file's. */
    readonly dir: string;
};
/** A source claim's tier: green, or the red text; and the printed block once the sources were fetched. */
export type SourceReport = {
    readonly green: boolean;
    /** The red text, when red: the header, then the failure. */
    readonly message: string | undefined;
    /** The real tier's block: each source's URL, quote and result; undefined in the fast tier and when no page was fetched. */
    readonly block: string | undefined;
};
/** The record of a source claim nmax declared. */
export declare const sourceRecord: (s: SourceClaim) => SourceRecord;
/** A source claim as the binding's plain data. */
export declare const sourceData: (r: SourceRecord) => Binding.SourceClaim;
/** Runs a source claim's `tier`: the fast tier network-free, the real tier against the web. */
export declare const runSource: (s: SourceClaim, tier: Tier, { dir }: RunSourceOptions) => Promise<SourceReport>;
