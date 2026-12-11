// `runSource`: a source claim's tier through the binding, which runs the
// Rust claim's sequencing (writer's call 11): the URL rules and the
// own-repo rule asked of git in `dir`; in the real tier, every page fetched
// once per process and each quote matched. No vitest import.
import type * as Binding from "../native/binding.js";
import { binding } from "./native.js";
import { type SourceRecord, recordOf } from "./records.js";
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
export const sourceRecord = (s: SourceClaim): SourceRecord => {
  const record = recordOf(s);
  if (record?.kind !== "source") throw new Error("nmax: not a source claim declared by nmax");
  return record;
};

/** A source claim as the binding's plain data. */
export const sourceData = (r: SourceRecord): Binding.SourceClaim => ({
  id: r.id,
  about: r.about,
  header: {
    stated: { kind: "statement", statement: r.statement },
    scope: r.scope,
    version: r.version.kind === "exact" ? { kind: "exact", values: [...r.version.values] } : r.version,
    dependsOn: r.dependsOn.map((a) => ({ id: a.id, statement: a.statement })),
  },
  sources: r.sources.map(({ url, quote }) => ({ url, quote })),
});

const report = (j: Binding.SourceJudged): SourceReport => ({
  green: j.green,
  message: j.failure ?? undefined,
  block: j.block ?? undefined,
});

/** Runs a source claim's `tier`: the fast tier network-free, the real tier against the web. */
export const runSource = async (s: SourceClaim, tier: Tier, { dir }: RunSourceOptions): Promise<SourceReport> => {
  const data = sourceData(sourceRecord(s));
  return report(tier === "fast" ? binding.sourceFast(data, dir) : await binding.sourceReal(data, dir));
};
