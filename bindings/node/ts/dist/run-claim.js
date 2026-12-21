import { binding } from "./native.js";
import { claimData, claimRecord, neighbourhoodOf } from "./plain.js";
import { runBody } from "./run.js";
import { found } from "./shape.js";
import { backtraceOf, causeOf, placeOf } from "./thrown.js";
const declaredOf = (d) => d.version.kind === "exact" ? { kind: "exact", values: [...d.version.values] } : d.version;
const headerOf = (d) => ({
    stated: d.statement === undefined
        ? { kind: "clauses", clauses: d.clauses.map(({ name, text }) => ({ name, text })) }
        : { kind: "statement", statement: d.statement },
    scope: d.scope,
    version: declaredOf(d),
    dependsOn: [...d.dependsOn],
});
const stopIfAborted = (claim, signal) => {
    if (signal?.aborted === true)
        throw new Error(`nmax: ${claim}: stopped, no further run started: the test was aborted (${causeOf(signal.reason)})`);
};
const OK = { kind: "ok" };
const dispose = async (value) => {
    try {
        if ((typeof value === "object" && value !== null) || typeof value === "function") {
            const v = value;
            const end = typeof v[Symbol.asyncDispose] === "function" ? v[Symbol.asyncDispose] : v[Symbol.dispose];
            if (typeof end === "function")
                await end.call(value);
        }
        return { dispose: OK, at: undefined, backtrace: undefined };
    }
    catch (e) {
        return { dispose: { kind: "threw", message: causeOf(e) }, at: placeOf(e), backtrace: backtraceOf(e) };
    }
};
/** The wrong worlds a claim names (unique by ID once `validate` passed). */
const wrongWorlds = (claim) => claim.form.kind === "statement" ? claim.form.failsIf : claim.form.clauses.flatMap((k) => k.failsIf);
/** The stand-in `id` among those `claim` names. */
const standIn = (claim, id) => {
    const s = [...claim.faithful, ...wrongWorlds(claim)].find((w) => w.kind === "standIn" && w.id === id);
    if (s === undefined)
        throw new Error(`nmax: internal: no stand-in ${id} for a planned run of ${claim.id}`);
    return s;
};
/** The perturbation `id` among those `claim` names. */
const perturbationOf = (claim, id) => {
    const p = wrongWorlds(claim).find((w) => w.kind === "perturbation" && w.id === id);
    if (p === undefined)
        throw new Error(`nmax: internal: no perturbation ${id} for a planned run of ${claim.id}`);
    return p;
};
/** The factory of a fast-tier run's value. */
const factoryOf = (claim, run) => {
    switch (run.kind) {
        case "faithful":
        case "wrongWorld":
            return standIn(claim, run.world).make;
        case "unreachable":
            return claim.subject.unreachable;
        default:
            throw new Error(`nmax: internal: a ${run.kind} run in the fast tier of ${claim.id}`);
    }
};
/** A run's place and backtrace, each when known. */
const where = (at, backtrace) => ({
    ...(at === undefined ? {} : { at }),
    ...(backtrace === undefined ? {} : { backtrace }),
});
const factoryFailed = (run, message, at, backtrace) => ({
    kind: "noRow",
    run: { run, result: { kind: "noRow", reason: { kind: "factoryFailed", message } }, dispose: OK, ...where(at, backtrace) },
});
/** Calls `make` and awaits it; `refused` names what's wrong with its value, if anything (not disposed then). */
const madeBy = async (run, make, refused) => {
    try {
        const value = await make();
        const refusal = refused(value);
        return refusal === undefined ? { kind: "made", value } : factoryFailed(run, refusal);
    }
    catch (e) {
        return factoryFailed(run, causeOf(e), placeOf(e), backtraceOf(e));
    }
};
/**
 * One run on a fresh value `make` makes: the factory, the body, the
 * dispose; a factory failure, or a value `refused` names, leaves no row.
 */
const runOn = async (claim, run, make, signal, refused = () => undefined) => {
    const made = await madeBy(run, make, refused);
    if (made.kind === "noRow")
        return made.run;
    const { value } = made;
    if (signal?.aborted === true) {
        await dispose(value);
        stopIfAborted(claim.id, signal);
    }
    const body = await runBody(claim, value);
    const ended = await dispose(value);
    const last = ended.at === undefined ? body : ended;
    return {
        run,
        result: { kind: "rows", events: [...body.events], errors: [...body.errors] },
        dispose: ended.dispose,
        ...where(last.at, last.backtrace),
    };
};
/** A run of `claim`'s body (or its control's) on the real value itself, which it doesn't dispose. */
const onRealValue = async (claim, run, value) => {
    const body = await runBody(claim, value);
    return {
        run,
        result: { kind: "rows", events: [...body.events], errors: [...body.errors] },
        dispose: OK,
        ...where(body.at, body.backtrace),
    };
};
/** The fast tier: each run on a fresh value. */
const fastTier = async (claim, neighbourhood, planned, options) => {
    const runs = [];
    for (const { run } of planned) {
        stopIfAborted(claim.id, options.signal);
        options.announce?.(binding.announce(claim.id, run));
        runs.push(await runOn(claim, run, factoryOf(claim, run), options.signal));
        stopIfAborted(claim.id, options.signal);
    }
    return { runs, judged: binding.judge(neighbourhood, "fast", runs) };
};
const isObject = (v) => (typeof v === "object" && v !== null) || typeof v === "function";
/**
 * Why a perturbation's value can't be its own (Decision 37: a value made
 * from the real one, ended before the next run): it is the real value
 * itself, so its dispose would end the real value (a mutation its factory
 * made has already reached the real value, and carries into later runs);
 * or it resolves the real value's own dispose function
 * (a spread, `Object.assign`, `Object.create(real)`, a Proxy), so ending it
 * ends the real value under the later runs. A fresh class instance's
 * dispose is on its prototype, not the real value's own, so it passes.
 * Mutating the real value and returning a copy isn't detected (no `&T`).
 */
const notOwnValue = (id, real, value) => {
    if (!isObject(real) || !isObject(value))
        return undefined;
    if (value === real)
        return `perturbation ${id} returned the real value itself; a perturbation must return a new value`;
    const shared = [Symbol.dispose, Symbol.asyncDispose].find((key) => {
        const end = Object.hasOwn(real, key) ? real[key] : undefined;
        return typeof end === "function" && value[key] === end;
    });
    return shared === undefined
        ? undefined
        : `perturbation ${id}'s value has the real value's own ${shared.description} (a spread or copy of the real value?); give the new value its own dispose, or none`;
};
/**
 * The subject's version probe on the real value (Decision 43): its answer
 * exactly as returned, or why it failed (a throw, a rejection, an answer
 * that isn't a string), never thrown on. No probe: `noProbe`.
 */
const probeVersion = async (subject, real) => {
    if (subject.versionProbe === undefined)
        return { kind: "noProbe" };
    try {
        const answer = await subject.versionProbe(real);
        return typeof answer === "string"
            ? { kind: "answered", answer }
            : { kind: "failed", message: `answered ${found(answer)}, not a string` };
    }
    catch (e) {
        const at = placeOf(e);
        return { kind: "failed", message: causeOf(e), ...(at === undefined ? {} : { at }) };
    }
};
/** One real-tier run while the real value lives. */
const realRun = (claim, run, real, signal) => {
    switch (run.kind) {
        case "control":
            if (claim.control === undefined)
                throw new Error(`nmax: internal: a control run of ${claim.id}, which names no control`);
            return onRealValue(claim.control, run, real);
        case "real":
            return onRealValue(claim, run, real);
        case "perturbation": {
            const p = perturbationOf(claim, run.perturbation);
            return runOn(claim, run, () => p.make(real), signal, (value) => notOwnValue(p.id, real, value));
        }
        case "inProcess":
            return runOn(claim, run, standIn(claim, run.world).make, signal);
        default:
            throw new Error(`nmax: internal: a ${run.kind} run in the real tier of ${claim.id}`);
    }
};
/**
 * The real tier (Decisions 33, 37 and 43, Rust's `run_real_tier`): one real
 * value; its version probe, once; each run in `plan`'s order (the control,
 * the real run, perturbations, in-process runs) while it lives; then its
 * dispose. The core decides what to skip (`realSkip`), what a failed
 * `real()` or a dispose that threw leaves, and the version check
 * (`judgeReal`). Stopping on abort disposes the real value first.
 */
const realTier = async (claim, neighbourhood, planned, declared, options) => {
    stopIfAborted(claim.id, options.signal);
    let real;
    try {
        real = await claim.subject.real();
    }
    catch (e) {
        const failed = { kind: "failed", message: causeOf(e), ...where(placeOf(e), backtraceOf(e)) };
        const probe = claim.subject.versionProbe === undefined ? { kind: "noProbe" } : { kind: "notRun" };
        return { runs: [], judged: binding.judgeReal(neighbourhood, failed, [], { declared, probe }) };
    }
    const runs = [];
    let probe;
    try {
        stopIfAborted(claim.id, options.signal);
        probe = await probeVersion(claim.subject, real);
        for (const { run } of planned) {
            stopIfAborted(claim.id, options.signal);
            const scheduled = binding.realSkip(neighbourhood, run, runs);
            if (scheduled.kind === "skip") {
                runs.push({ run, result: { kind: "noRow", reason: scheduled.reason }, dispose: OK });
                continue;
            }
            options.announce?.(binding.announce(claim.id, run));
            runs.push(await realRun(claim, run, real, options.signal));
            stopIfAborted(claim.id, options.signal);
        }
    }
    catch (e) {
        await dispose(real);
        throw e;
    }
    const ended = await dispose(real);
    const made = { kind: "made", dispose: ended.dispose, ...where(ended.at, ended.backtrace) };
    return { runs, judged: binding.judgeReal(neighbourhood, made, runs, { declared, probe }) };
};
/** Runs `claim`'s test in `tier` and judges it. */
export const runClaim = async (claim, tier, options = {}) => {
    const record = claimRecord(claim);
    const data = claimData(claim);
    const header = headerOf(data);
    const neighbourhood = neighbourhoodOf(claim);
    const validated = binding.validate(neighbourhood);
    if (validated.failure !== undefined)
        return {
            green: false,
            message: binding.redText(header, { text: validated.failure, versionField: { kind: "declared" } }),
            block: undefined,
            siteNotes: [],
            fastTierNotes: [],
            versionNote: undefined,
            runs: [],
        };
    const planned = binding.plan(data.claim, tier);
    const { runs, judged } = tier === "fast"
        ? await fastTier(record, neighbourhood, planned, options)
        : await realTier(record, neighbourhood, planned, declaredOf(data), options);
    return {
        green: judged.green,
        message: judged.failure === undefined
            ? undefined
            : binding.redText(header, { text: judged.failure, versionField: judged.versionField }, judged.block),
        block: judged.block,
        siteNotes: judged.siteNotes,
        fastTierNotes: judged.fastTierNotes,
        versionNote: judged.versionNote ?? undefined,
        runs,
    };
};
