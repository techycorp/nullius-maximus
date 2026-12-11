import { recordOf } from "./records.js";
const iface = (s) => ({ key: s.key, about: s.about });
const dependency = (a) => ({ id: a.id, statement: a.statement });
const worldData = (w) => ({
    key: w.key,
    id: w.id,
    interface: iface(w.subject),
    dependsOn: w.kind === "standIn" ? w.dependsOn.map(dependency) : [],
});
const wrongWorld = (w) => w.kind === "standIn" ? { kind: "standIn", world: worldData(w) } : { kind: "perturbation", world: worldData(w) };
const form = (c) => c.form.kind === "statement"
    ? { kind: "statement", failsIf: c.form.failsIf.map(wrongWorld) }
    : {
        kind: "named",
        clauses: c.form.clauses.map((k) => ({ name: k.name, needs: [...k.needs], failsIf: k.failsIf.map(wrongWorld) })),
    };
const bindingClaim = (c) => ({
    key: c.key,
    id: c.id,
    interface: iface(c.subject),
    control: c.control === undefined ? { kind: "none" } : { kind: "claim", key: c.control.key, id: c.control.id },
    faithful: c.faithful.map(worldData),
    form: form(c),
});
/** The record of a claim nmax declared. */
export const claimRecord = (c) => {
    const record = recordOf(c);
    if (record?.kind !== "claim")
        throw new Error("nmax: not a claim declared by nmax");
    return record;
};
export const claimData = (c) => {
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
export const neighbourhoodOf = (c) => {
    const r = claimRecord(c);
    return r.control === undefined
        ? { claim: bindingClaim(r) }
        : { claim: bindingClaim(r), control: bindingClaim(r.control) };
};
