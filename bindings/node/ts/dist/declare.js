import { binding } from "./native.js";
import { nextKey, recordOf, recorded, } from "./records.js";
import * as shape from "./shape.js";
import { KIND, } from "./types.js";
/** Throws the refusals a check returned, if any. */
const refuse = (refusals) => {
    if (refusals.length > 0)
        throw new Error(refusals.join("\n"));
};
const fields = (value) => typeof value === "object" && value !== null ? value : {};
/** The record nmax made for `value`, of the kind a passed check guarantees. */
function checked(value, kind) {
    const record = recordOf(value);
    if (record?.kind !== kind)
        throw new Error(`nmax: internal: a checked ${kind} has no record`);
    return record;
}
const world = (value) => {
    const record = recordOf(value);
    if (record?.kind !== "standIn" && record?.kind !== "perturbation")
        throw new Error("nmax: internal: a checked wrong world has no record");
    return record;
};
const list = (value) => (Array.isArray(value) ? value : []);
export function subject(options) {
    const o = fields(options);
    refuse(binding.checkSubject({
        options: shape.options(options),
        about: shape.text(o.about),
        real: shape.callable(o.real),
        unreachable: shape.callable(o.unreachable),
        versionProbe: shape.callable(o.versionProbe),
    }));
    const record = {
        kind: "subject",
        key: nextKey(),
        about: o.about,
        real: o.real,
        unreachable: o.unreachable,
        versionProbe: o.versionProbe,
    };
    return recorded(Object.freeze({ [KIND]: "subject", about: record.about }), record);
}
export function standIn(subject, name, factory, options) {
    const o = fields(options);
    refuse(binding.checkStandIn({
        subject: shape.ref(subject),
        name: shape.text(name),
        factory: shape.callable(factory),
        options: shape.options(options),
        dependsOn: shape.refs(o.dependsOn),
    }));
    const record = {
        kind: "standIn",
        key: nextKey(),
        id: name,
        subject: checked(subject, "subject"),
        make: factory,
        dependsOn: list(o.dependsOn).map((a) => checked(a, "assumption")),
    };
    return recorded(Object.freeze({ [KIND]: "standIn", name: record.id }), record);
}
export function perturbation(subject, name, factory, options) {
    refuse(binding.checkPerturbation({
        subject: shape.ref(subject),
        name: shape.text(name),
        factory: shape.callable(factory),
        options: shape.options(options),
    }));
    return recorded(Object.freeze({ [KIND]: "perturbation", name: name }), {
        kind: "perturbation",
        key: nextKey(),
        id: name,
        subject: checked(subject, "subject"),
        make: factory,
    });
}
export function exact(...values) {
    return recorded(Object.freeze({ [KIND]: "exact", values: Object.freeze([...values]) }), {
        kind: "exact",
        values: [...values],
    });
}
const versionData = (v) => {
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
const unique = (names) => [...new Set(names)];
/** The clauses as declared, each with what it needs and its wrong worlds. */
const formOf = (o) => {
    if (o.clauses === undefined)
        return { kind: "statement", statement: o.statement, failsIf: list(o.failsIf).map(world) };
    const needs = fields(o.needs);
    const failsIf = fields(o.failsIf);
    const clauses = Object.entries(fields(o.clauses)).map(([name, text]) => ({
        name,
        text: text,
        needs: unique(list(needs[name])),
        failsIf: list(failsIf[name]).map(world),
    }));
    return { kind: "named", clauses };
};
export function claim(subject, name, options, body) {
    const o = fields(options);
    const version = shape.version(o.version);
    refuse(binding.checkClaim({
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
    }));
    const record = {
        kind: "claim",
        key: nextKey(),
        id: name,
        subject: checked(subject, "subject"),
        form: formOf(o),
        scope: o.scope,
        version: versionData(version),
        dependsOn: list(o.dependsOn).map((a) => checked(a, "assumption")),
        control: o.control === "none" ? undefined : checked(o.control, "claim"),
        faithful: list(o.faithful).map((f) => checked(f, "standIn")),
        timeout: o.timeout,
        body: body,
    };
    return recorded(Object.freeze({ [KIND]: "claim", name: record.id }), record);
}
export function assumption(name, options) {
    const o = fields(options);
    refuse(binding.checkAssumption({
        name: shape.text(name),
        options: shape.options(options),
        about: shape.text(o.about),
        statement: shape.text(o.statement),
        context: shape.text(o.context),
    }));
    const record = {
        kind: "assumption",
        key: nextKey(),
        id: name,
        about: o.about,
        statement: o.statement,
        context: o.context,
    };
    const { id, about, statement, context } = record;
    return recorded(Object.freeze({ [KIND]: "assumption", name: id, about, statement, context }), record);
}
export function source(name, options) {
    const o = fields(options);
    const version = shape.version(o.version);
    refuse(binding.checkSource({
        name: shape.text(name),
        options: shape.options(options),
        about: shape.text(o.about),
        statement: shape.text(o.statement),
        scope: shape.text(o.scope),
        version,
        dependsOn: shape.refs(o.dependsOn),
        sources: shape.sources(o.sources),
        timeout: shape.millis(o.timeout),
    }));
    const record = {
        kind: "source",
        key: nextKey(),
        id: name,
        about: o.about,
        statement: o.statement,
        scope: o.scope,
        version: versionData(version),
        dependsOn: list(o.dependsOn).map((a) => checked(a, "assumption")),
        sources: list(o.sources).map((p) => {
            const { url, quote } = fields(p);
            return { url: url, quote: quote };
        }),
        timeout: o.timeout,
    };
    return recorded(Object.freeze({ [KIND]: "source", name: record.id }), record);
}
