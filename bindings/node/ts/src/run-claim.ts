// `runClaim` (writer's calls 7-10): validates a claim's neighbourhood, runs
// each run `plan` names (the fast tier on a fresh value each; the real tier
// on one real value), and judges them, all through the core. No vitest import: the
// vitest entry's generated test calls it with the test's `signal`.
import type * as Binding from "../native/binding.js";
import { binding } from "./native.js";
import { type ClaimData, claimData, claimRecord, neighbourhoodOf } from "./plain.js";
import type { ClaimRecord, PerturbationRecord, StandInRecord, SubjectRecord, WorldRecord } from "./records.js";
import { runBody } from "./run.js";
import { found } from "./shape.js";
import { backtraceOf, causeOf, placeOf } from "./thrown.js";
import type { Claim } from "./types.js";

export type Tier = "fast" | "real";

export type RunOptions = {
  /** Checked before each run and after each step: once aborted, no further run starts. */
  readonly signal?: AbortSignal;
  /** Called with each run's name before it starts. */
  readonly announce?: (line: string) => void;
};

/** A claim's judged runs: green, or the red text (header, failure, block). */
export type ClaimReport = {
  readonly green: boolean;
  /** The red text, when red: the header, the reasons, then the block of runs if any ran. */
  readonly message: string | undefined;
  /** The block of runs; undefined when nothing ran (an invalid neighbourhood). */
  readonly block: string | undefined;
  readonly siteNotes: readonly string[];
  readonly fastTierNotes: readonly string[];
  /** The real tier's version note (Decision 43), printed before the block; undefined in the fast tier and when there is none. */
  readonly versionNote: string | undefined;
  /** Each run as recorded and passed to `judge`. */
  readonly runs: readonly Binding.Run[];
};

const declaredOf = (d: ClaimData): Binding.DeclaredVersion =>
  d.version.kind === "exact" ? { kind: "exact", values: [...d.version.values] } : d.version;

const headerOf = (d: ClaimData): Binding.Header => ({
  stated:
    d.statement === undefined
      ? { kind: "clauses", clauses: d.clauses.map(({ name, text }) => ({ name, text })) }
      : { kind: "statement", statement: d.statement },
  scope: d.scope,
  version: declaredOf(d),
  dependsOn: [...d.dependsOn],
});

const stopIfAborted = (claim: string, signal: AbortSignal | undefined): void => {
  if (signal?.aborted === true)
    throw new Error(`nmax: ${claim}: stopped, no further run started: the test was aborted (${causeOf(signal.reason)})`);
};

const OK: Binding.Dispose = { kind: "ok" };

/** Ends `value` (writer's call 7): awaits its `Symbol.asyncDispose`, else calls its `Symbol.dispose`. */
type Ended = { readonly dispose: Binding.Dispose; readonly at: string | undefined; readonly backtrace: string | undefined };

const dispose = async (value: unknown): Promise<Ended> => {
  try {
    if ((typeof value === "object" && value !== null) || typeof value === "function") {
      const v = value as Record<symbol, unknown>;
      const end = typeof v[Symbol.asyncDispose] === "function" ? v[Symbol.asyncDispose] : v[Symbol.dispose];
      if (typeof end === "function") await (end as () => unknown).call(value);
    }
    return { dispose: OK, at: undefined, backtrace: undefined };
  } catch (e) {
    return { dispose: { kind: "threw", message: causeOf(e) }, at: placeOf(e), backtrace: backtraceOf(e) };
  }
};

/** The wrong worlds a claim names (unique by ID once `validate` passed). */
const wrongWorlds = (claim: ClaimRecord): readonly WorldRecord[] =>
  claim.form.kind === "statement" ? claim.form.failsIf : claim.form.clauses.flatMap((k) => k.failsIf);

/** The stand-in `id` among those `claim` names. */
const standIn = (claim: ClaimRecord, id: string): StandInRecord => {
  const s = [...claim.faithful, ...wrongWorlds(claim)].find((w): w is StandInRecord => w.kind === "standIn" && w.id === id);
  if (s === undefined) throw new Error(`nmax: internal: no stand-in ${id} for a planned run of ${claim.id}`);
  return s;
};

/** The perturbation `id` among those `claim` names. */
const perturbationOf = (claim: ClaimRecord, id: string): PerturbationRecord => {
  const p = wrongWorlds(claim).find((w): w is PerturbationRecord => w.kind === "perturbation" && w.id === id);
  if (p === undefined) throw new Error(`nmax: internal: no perturbation ${id} for a planned run of ${claim.id}`);
  return p;
};

/** The factory of a fast-tier run's value. */
const factoryOf = (claim: ClaimRecord, run: Binding.RunId): (() => unknown) => {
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
const where = (at: string | undefined, backtrace: string | undefined): { at?: string; backtrace?: string } => ({
  ...(at === undefined ? {} : { at }),
  ...(backtrace === undefined ? {} : { backtrace }),
});

/** A factory's value, or why it left no row: what it threw, or the refusal of what it made. */
type Made = { readonly kind: "made"; readonly value: unknown } | { readonly kind: "noRow"; readonly run: Binding.Run };

const factoryFailed = (run: Binding.RunId, message: string, at?: string, backtrace?: string): Made => ({
  kind: "noRow",
  run: { run, result: { kind: "noRow", reason: { kind: "factoryFailed", message } }, dispose: OK, ...where(at, backtrace) },
});

/** Calls `make` and awaits it; `refused` names what's wrong with its value, if anything (not disposed then). */
const madeBy = async (run: Binding.RunId, make: () => unknown, refused: (value: unknown) => string | undefined): Promise<Made> => {
  try {
    const value = await make();
    const refusal = refused(value);
    return refusal === undefined ? { kind: "made", value } : factoryFailed(run, refusal);
  } catch (e) {
    return factoryFailed(run, causeOf(e), placeOf(e), backtraceOf(e));
  }
};

/**
 * One run on a fresh value `make` makes: the factory, the body, the
 * dispose; a factory failure, or a value `refused` names, leaves no row.
 */
const runOn = async (
  claim: ClaimRecord,
  run: Binding.RunId,
  make: () => unknown,
  signal: AbortSignal | undefined,
  refused: (value: unknown) => string | undefined = () => undefined,
): Promise<Binding.Run> => {
  const made = await madeBy(run, make, refused);
  if (made.kind === "noRow") return made.run;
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
const onRealValue = async (claim: ClaimRecord, run: Binding.RunId, value: unknown): Promise<Binding.Run> => {
  const body = await runBody(claim, value);
  return {
    run,
    result: { kind: "rows", events: [...body.events], errors: [...body.errors] },
    dispose: OK,
    ...where(body.at, body.backtrace),
  };
};

/** What a tier's runs came to: the runs as passed to the core, and its judgement. */
type Tiered = { readonly runs: readonly Binding.Run[]; readonly judged: Binding.Judged };

/** The fast tier: each run on a fresh value. */
const fastTier = async (
  claim: ClaimRecord,
  neighbourhood: Binding.Neighbourhood,
  planned: readonly Binding.PlannedRun[],
  options: RunOptions,
): Promise<Tiered> => {
  const runs: Binding.Run[] = [];
  for (const { run } of planned) {
    stopIfAborted(claim.id, options.signal);
    options.announce?.(binding.announce(claim.id, run));
    runs.push(await runOn(claim, run, factoryOf(claim, run), options.signal));
    stopIfAborted(claim.id, options.signal);
  }
  return { runs, judged: binding.judge(neighbourhood, "fast", runs) };
};

const isObject = (v: unknown): v is object => (typeof v === "object" && v !== null) || typeof v === "function";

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
const notOwnValue = (id: string, real: unknown, value: unknown): string | undefined => {
  if (!isObject(real) || !isObject(value)) return undefined;
  if (value === real) return `perturbation ${id} returned the real value itself; a perturbation must return a new value`;
  const shared = [Symbol.dispose, Symbol.asyncDispose].find((key) => {
    const end = Object.hasOwn(real, key) ? (real as Record<symbol, unknown>)[key] : undefined;
    return typeof end === "function" && (value as Record<symbol, unknown>)[key] === end;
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
const probeVersion = async (subject: SubjectRecord, real: unknown): Promise<Binding.Probed> => {
  if (subject.versionProbe === undefined) return { kind: "noProbe" };
  try {
    const answer = await subject.versionProbe(real);
    return typeof answer === "string"
      ? { kind: "answered", answer }
      : { kind: "failed", message: `answered ${found(answer)}, not a string` };
  } catch (e) {
    const at = placeOf(e);
    return { kind: "failed", message: causeOf(e), ...(at === undefined ? {} : { at }) };
  }
};

/** One real-tier run while the real value lives. */
const realRun = (claim: ClaimRecord, run: Binding.RunId, real: unknown, signal: AbortSignal | undefined): Promise<Binding.Run> => {
  switch (run.kind) {
    case "control":
      if (claim.control === undefined) throw new Error(`nmax: internal: a control run of ${claim.id}, which names no control`);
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
const realTier = async (
  claim: ClaimRecord,
  neighbourhood: Binding.Neighbourhood,
  planned: readonly Binding.PlannedRun[],
  declared: Binding.DeclaredVersion,
  options: RunOptions,
): Promise<Tiered> => {
  stopIfAborted(claim.id, options.signal);
  let real: unknown;
  try {
    real = await claim.subject.real();
  } catch (e) {
    const failed: Binding.RealValue = { kind: "failed", message: causeOf(e), ...where(placeOf(e), backtraceOf(e)) };
    const probe: Binding.Probed = claim.subject.versionProbe === undefined ? { kind: "noProbe" } : { kind: "notRun" };
    return { runs: [], judged: binding.judgeReal(neighbourhood, failed, [], { declared, probe }) };
  }
  const runs: Binding.Run[] = [];
  let probe: Binding.Probed;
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
  } catch (e) {
    await dispose(real);
    throw e;
  }
  const ended = await dispose(real);
  const made: Binding.RealValue = { kind: "made", dispose: ended.dispose, ...where(ended.at, ended.backtrace) };
  return { runs, judged: binding.judgeReal(neighbourhood, made, runs, { declared, probe }) };
};

/** Runs `claim`'s test in `tier` and judges it. */
export const runClaim = async <T>(claim: Claim<T>, tier: Tier, options: RunOptions = {}): Promise<ClaimReport> => {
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
  const { runs, judged } =
    tier === "fast"
      ? await fastTier(record, neighbourhood, planned, options)
      : await realTier(record, neighbourhood, planned, declaredOf(data), options);
  return {
    green: judged.green,
    message:
      judged.failure === undefined
        ? undefined
        : binding.redText(header, { text: judged.failure, versionField: judged.versionField }, judged.block),
    block: judged.block,
    siteNotes: judged.siteNotes,
    fastTierNotes: judged.fastTierNotes,
    versionNote: judged.versionNote ?? undefined,
    runs,
  };
};
