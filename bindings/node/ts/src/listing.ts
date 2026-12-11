// What `nmax-ratchet` and `nmax-real-guard` read (writer's call 16, the
// plan's real-tier guard), as pure functions: vitest's listing and JSON
// report, and the bins' arguments. No vitest import, no I/O.

/** A fallible step's outcome. */
export type Outcome<T> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly message: string };

/** One entry of `vitest list --json`'s listing. */
export type Entry = { readonly name: string; readonly file: string; readonly projectName?: string };

/** One test's outcome as nmax's guard reporter records it (ts/src/guard-reporter.ts). */
export type TestOutcome = { readonly file: string; readonly fullName: string; readonly project: string; readonly state: string };

/** A bin's arguments: the count file, if given, and vitest's own. */
export type Args = { readonly file: string | undefined; readonly vitest: readonly string[] };

const ok = <T>(value: T): Outcome<T> => ({ ok: true, value });

/** `f` on the value, or the refusal as it is. */
export const andThen = <A, B>(r: Outcome<A>, f: (value: A) => Outcome<B>): Outcome<B> => (r.ok ? f(r.value) : r);

/** `andThen` for steps that may be async. */
export const andThenAsync = async <A, B>(
  r: Outcome<A> | Promise<Outcome<A>>,
  f: (value: A) => Outcome<B> | Promise<Outcome<B>>,
): Promise<Outcome<B>> => {
  const v = await r;
  return v.ok ? f(v.value) : v;
};
const refused = <T>(message: string): Outcome<T> => ({ ok: false, message });

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);

const parsed = (text: string): Outcome<unknown> => {
  try {
    return ok(JSON.parse(text) as unknown);
  } catch {
    return refused("isn't JSON");
  }
};

/** Each item through `read`, or the first refusal. */
const each = <T>(items: readonly unknown[], read: (item: unknown, i: number) => Outcome<T>): Outcome<T[]> => {
  const out: T[] = [];
  for (const [i, item] of items.entries()) {
    const r = read(item, i);
    if (!r.ok) return r;
    out.push(r.value);
  }
  return ok(out);
};

const entryOf = (item: unknown, i: number): Outcome<Entry> => {
  if (!isObject(item)) return refused(`entry ${i} isn't an object`);
  const { name, file, projectName } = item;
  if (typeof name !== "string") return refused(`entry ${i} has no name`);
  if (typeof file !== "string") return refused(`entry ${i} has no file`);
  if (projectName === undefined) return ok({ name, file });
  if (typeof projectName !== "string") return refused(`entry ${i}'s projectName isn't a string`);
  return ok({ name, file, projectName });
};

const prefixed = <T>(r: Outcome<T>, what: string): Outcome<T> => (r.ok ? r : refused(`${what} ${r.message}`));

/** `vitest list --json=<path>`'s file: a list of entries, each with its name and file. */
export const readListing = (text: string): Outcome<Entry[]> => {
  const json = parsed(text);
  const entries: Outcome<Entry[]> = !json.ok
    ? json
    : Array.isArray(json.value)
      ? each(json.value, entryOf)
      : refused("isn't a list");
  return prefixed(entries, "vitest's listing");
};

/**
 * One name per test: a test file included by several projects is listed
 * once per project, and counts once (keyed by file and name), while the
 * same name in two files is two tests.
 */
export const uniqueNames = (entries: readonly Entry[]): string[] => {
  const seen = new Set<string>();
  return entries.flatMap(({ file, name }) => {
    const key = JSON.stringify([file, name]);
    if (seen.has(key)) return [];
    seen.add(key);
    return [name];
  });
};

/** A real-tier test the listing names: its project ("" with none), file and name. */
export type RealTest = { readonly project: string; readonly file: string; readonly name: string };

const REAL_TEST = " > nmax_real";

const keyOf = (project: string, file: string, name: string): string => JSON.stringify([project, file, name]);

/**
 * The listed `<claim> > nmax_real` tests, once each by project, file and
 * name: the same test under two projects is two runs, each of which must
 * happen.
 */
export const realTests = (entries: readonly Entry[]): RealTest[] => {
  const seen = new Set<string>();
  return entries.flatMap(({ file, name, projectName }) => {
    const project = projectName ?? "";
    const key = keyOf(project, file, name);
    if (!name.endsWith(REAL_TEST) || seen.has(key)) return [];
    seen.add(key);
    return [{ project, file, name }];
  });
};

const outcomeOf = (item: unknown): Outcome<TestOutcome> => {
  if (!isObject(item)) return refused("has a record that isn't an object");
  const { file, fullName, project, state } = item;
  if (typeof file !== "string") return refused("has a record with no file");
  if (typeof fullName !== "string") return refused("has a record with no fullName");
  if (typeof project !== "string") return refused("has a record with no project");
  if (typeof state !== "string") return refused("has a record with no state");
  return ok({ file, fullName, project, state });
};

/** The guard reporter's file: one record per test. */
export const readResults = (text: string): Outcome<TestOutcome[]> => {
  const json = parsed(text);
  const results: Outcome<TestOutcome[]> = !json.ok
    ? json
    : Array.isArray(json.value)
      ? each(json.value, outcomeOf)
      : refused("isn't a list");
  return prefixed(results, "the guard reporter's results");
};

const shown = (t: RealTest): string => (t.project === "" ? t.name : `|${t.project}| ${t.name}`);

/**
 * The real tier's verdict on its run: every listed real-tier test must
 * have passed or failed in its own project, so a skipped one can't hide
 * behind another that ran; the count is of distinct tests by file and
 * name, a test run in two projects once.
 */
export const judgeRealRun = (listed: readonly RealTest[], results: readonly TestOutcome[]): Outcome<number> => {
  const ran = new Set(
    results.filter((r) => r.state === "passed" || r.state === "failed").map((r) => keyOf(r.project, r.file, r.fullName)),
  );
  const unrun = listed.filter((t) => !ran.has(keyOf(t.project, t.file, t.name)));
  if (unrun.length > 0)
    return refused(
      `${unrun.length} of ${listed.length} listed real-tier tests didn't run (skipped, or left out by a filter or a stray .only): ${unrun.map(shown).join(", ")}`,
    );
  return ok(new Set(listed.map((t) => JSON.stringify([t.file, t.name]))).size);
};

/** Whether vitest's arguments ask for a shard. */
export const shardGiven = (args: readonly string[]): boolean => args.some((a) => a === "--shard" || a.startsWith("--shard="));

/**
 * `[--file F] [--] [vitest args]`, `--file` only where `file` is true: the
 * bin's own leading options, then vitest's, from the first argument that
 * isn't the bin's own; a `--` there is dropped. The `--` is optional because
 * bun drops one that directly follows the script (`bun guard.js -- --project
 * real` gives the guard `--project real`).
 */
export const parseArgs = (argv: readonly string[], file: boolean): Outcome<Args> => {
  let path: string | undefined;
  let i = 0;
  for (; i < argv.length; i++) {
    const arg = argv[i] ?? "";
    if (!(file && (arg === "--file" || arg.startsWith("--file=")))) break;
    path = arg === "--file" ? argv[++i] : arg.slice("--file=".length);
    if (path === undefined || path === "") return refused("--file needs a path");
  }
  const rest = argv.slice(i);
  return ok({ file: path, vitest: rest[0] === "--" ? rest.slice(1) : rest });
};
