// `nmax-ratchet [--file F] [--] [vitest list args]` (writer's call 16): the
// assumption ratchet for vitest, the counterpart of `nmax ratchet`. It
// runs the consumer's own vitest, `vitest list --no-staticParse <args>
// --json=<temp file>` (the `--json=` option last, so a positional can't
// take its place), keeps one name per file and test across projects, and
// has the core count and judge them. Without `--no-staticParse` vitest
// parses files statically and doesn't see the tests nmax registers
// (trusted/list-static.claim.test.ts).
import { basename, join, resolve } from "node:path";

import { type Outcome, andThenAsync, parseArgs, uniqueNames } from "./listing.js";
import { binding } from "./native.js";
import { listTests, packageRoot, readIfThere, vitestBin } from "./vitest-cli.js";

/** The count file's name, beside the consumer's package.json. */
const COUNT_FILE = "nmax-assumptions";

const counted = (names: readonly string[]): Outcome<number> => {
  const c = binding.ratchetCount([...names]);
  return c.kind === "counted" ? { ok: true, value: c.count } : { ok: false, message: c.message };
};

const judged = (declared: number, file: string, text: string | undefined): Outcome<string> => {
  const j = binding.ratchetJudge(declared, basename(file), text);
  return j.kind === "ok" ? { ok: true, value: j.line } : { ok: false, message: j.message };
};

/** The ratchet's verdict in `cwd`: its ok line, or why not. */
const verdict = (argv: readonly string[], cwd: string): Promise<Outcome<string>> =>
  andThenAsync(parseArgs(argv, true), (args) =>
    andThenAsync(packageRoot(cwd), (root) => {
      const file = args.file === undefined ? join(root, COUNT_FILE) : resolve(cwd, args.file);
      return andThenAsync(vitestBin(root), (bin) =>
        andThenAsync(listTests(bin, root, args.vitest), (entries) =>
          andThenAsync(counted(uniqueNames(entries)), (declared) => andThenAsync(readIfThere(file), (text) => judged(declared, file, text))),
        ),
      );
    }),
  );

/** Runs the ratchet in `cwd` with the bin's arguments, prints its verdict, and returns the exit code. */
export const ratchet = async (argv: readonly string[], cwd: string): Promise<number> => {
  const v = await verdict(argv, cwd);
  if (v.ok) process.stdout.write(`nmax-ratchet: ${v.value}\n`);
  else process.stderr.write(`nmax-ratchet: ${v.message}\n`);
  return v.ok ? 0 : 1;
};
