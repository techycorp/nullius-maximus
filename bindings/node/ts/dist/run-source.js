import { binding } from "./native.js";
import { recordOf } from "./records.js";
/** The record of a source claim nmax declared. */
export const sourceRecord = (s) => {
    const record = recordOf(s);
    if (record?.kind !== "source")
        throw new Error("nmax: not a source claim declared by nmax");
    return record;
};
/** A source claim as the binding's plain data. */
export const sourceData = (r) => ({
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
const report = (j) => ({
    green: j.green,
    message: j.failure ?? undefined,
    block: j.block ?? undefined,
});
/** Runs a source claim's `tier`: the fast tier network-free, the real tier against the web. */
export const runSource = async (s, tier, { dir }) => {
    const data = sourceData(sourceRecord(s));
    return report(tier === "fast" ? binding.sourceFast(data, dir) : await binding.sourceReal(data, dir));
};
