import type * as Binding from "../native/binding.js";
import type { ClaimRecord, VersionData } from "./records.js";
import type { Claim } from "./types.js";
/** A claim's plain data: what `validate`, `plan` and `judge` take, and its texts. */
export type ClaimData = {
    readonly claim: Binding.Claim;
    readonly statement: string | undefined;
    readonly clauses: readonly {
        readonly name: string;
        readonly text: string;
    }[];
    readonly scope: string;
    readonly version: VersionData;
    readonly dependsOn: readonly Binding.Dependency[];
};
/** The record of a claim nmax declared. */
export declare const claimRecord: <T>(c: Claim<T>) => ClaimRecord;
export declare const claimData: <T>(c: Claim<T>) => ClaimData;
/** The claim and its control's declaration, as `validate` and `judge` take them. */
export declare const neighbourhoodOf: <T>(c: Claim<T>) => Binding.Neighbourhood;
