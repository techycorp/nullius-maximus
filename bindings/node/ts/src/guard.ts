// `nmax-real-guard [--] [vitest args]` (the plan's real-tier guard, review A
// S7; product.md §5's guard for Rust): runs the real tier and fails unless
// every real-tier test it lists ran. Before the run, `vitest list
// --no-staticParse` with the run's own arguments must list a `<claim> >
// nmax_real`; after it, each listed one (by project, file and name) must
// have passed or failed, as nmax's own reporter records it
// (guard-reporter.ts). The listing alone isn't enough: a test a
// `beforeEach` skips is listed, skipped, and the run exits 0
// (trusted/list-shape). A red run exits with vitest's own exit code, as
// Rust's `just real` does; the guard's own refusals exit 1. NMAX_REAL
// comes from the real project's `test.env`, never from here.
import { fileURLToPath } from "node:url";

import { GUARD_REPORT } from "./config.js";
import { type Outcome, type RealTest, andThenAsync, judgeRealRun, parseArgs, readResults, realTests, shardGiven } from "./listing.js";
import { listTests, packageRoot, readIfThere, runVitest, vitestBin, withTempFile } from "./vitest-cli.js";

const REPORTER = fileURLToPath(new URL("./guard-reporter.js", import.meta.url));

/** The guard's verdict: how many distinct real-tier tests ran, or why not, with the exit code to end with. */
type Verdict = { readonly ok: true; readonly value: number } | { readonly ok: false; readonly message: string; readonly code: number };

/** A refusal of the guard's own: exit 1. */
const refusal = (message: string): Verdict => ({ ok: false, message, code: 1 });

const refuseShard = (args: readonly string[]): Outcome<readonly string[]> =>
  shardGiven(args)
    ? { ok: false, message: "--shard isn't supported: every listed real-tier test must run in this one run, and a shard may hold none" }
    : { ok: true, value: args };

/** The real-tier tests vitest lists with `args`; refused when none. */
const listed = async (bin: string, root: string, args: readonly string[]): Promise<Outcome<RealTest[]>> =>
  andThenAsync(listTests(bin, root, args), (entries) => {
    const real = realTests(entries);
    return real.length > 0
      ? { ok: true, value: real }
      : {
          ok: false,
          message: `vitest lists no real-tier test (<claim> > nmax_real) with these arguments; does the project set NMAX_REAL to "1" in test.env?`,
        };
  });

/** The default reporter unless the arguments name one, then the guard's own. */
const reporters = (args: readonly string[]): string[] => [
  ...(args.some((a) => a === "--reporter" || a.startsWith("--reporter=")) ? [] : ["--reporter=default"]),
  `--reporter=${REPORTER}`,
];

/** Runs the real tier, its output shown as it comes, and judges it against `real`, the listed tests. */
const ran = (bin: string, root: string, args: readonly string[], real: readonly RealTest[]): Promise<Verdict> =>
  withTempFile("results.json", async (out): Promise<Verdict> => {
    const run = await runVitest(bin, root, ["run", ...args, ...reporters(args)], "inherit", { [GUARD_REPORT]: out });
    if (run.error !== undefined) return refusal(`vitest didn't start: ${run.error}`);
    if (run.code !== 0)
      return {
        ok: false,
        message: `the real tier is red (vitest exited ${run.code ?? `on ${run.signal ?? "a signal"}`})`,
        code: run.code ?? 1,
      };
    const results = await andThenAsync(readIfThere(out), (text) =>
      text === undefined ? { ok: false, message: `nmax's reporter wrote no results to ${out}` } : readResults(text),
    );
    const judged = results.ok ? judgeRealRun(real, results.value) : results;
    return judged.ok ? judged : refusal(judged.message);
  });

const verdict = async (argv: readonly string[], cwd: string): Promise<Verdict> => {
  const ready = await andThenAsync(parseArgs(argv, false), ({ vitest: args }) =>
    andThenAsync(refuseShard(args), () =>
      andThenAsync(packageRoot(cwd), (root) =>
        andThenAsync(vitestBin(root), (bin) => andThenAsync(listed(bin, root, args), (real) => ({ ok: true, value: { bin, root, args, real } }))),
      ),
    ),
  );
  return ready.ok ? ran(ready.value.bin, ready.value.root, ready.value.args, ready.value.real) : refusal(ready.message);
};

/** Runs the guarded real tier in `cwd` with the bin's arguments, prints its verdict, and returns the exit code. */
export const guard = async (argv: readonly string[], cwd: string): Promise<number> => {
  const v = await verdict(argv, cwd);
  if (v.ok) process.stdout.write(`nmax-real-guard: ok (${v.value} real-tier test${v.value === 1 ? "" : "s"} ran)\n`);
  else process.stderr.write(`nmax-real-guard: ${v.message}\n`);
  return v.ok ? 0 : v.code;
};
