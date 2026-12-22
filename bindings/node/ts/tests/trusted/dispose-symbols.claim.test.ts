// Claim:    `Symbol.dispose` and `Symbol.asyncDispose` are symbols, the
//           ones a `using` and an `await using` declaration call.
// Scope:    Node 26.13.0, and Bun 1.4.4 in the Bun suite, darwin-arm64 (macOS
//           15), and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on
//           a green CI run, reds seen on darwin-arm64 (Q110 a), under vitest
//           5.1.0's `forks` pool with its module runner (which compiles this
//           file's `using`).
// Relied on by: the runner's dispose (writer's call 7): after each run it
//           awaits `value[Symbol.asyncDispose]()` or calls
//           `value[Symbol.dispose]()`, the methods a consumer's value
//           defines for `using`.
// Fails if: the runtime lacks either symbol (`Symbol.dispose` undefined:
//           the runner's lookup finds nothing and no dispose runs), or
//           `using` calls another method than the one under `Symbol.dispose`.
// Control:  none: the `using` blocks must record both calls, so a runtime
//           that disposes nothing fails.
// Seen red (2026-12-08): the runner's own dispose under Bun: ts/src/run-claim.ts's
//           lookup pointed at fresh `Symbol("asyncDispose")` and
//           `Symbol("dispose")`, runner.test.ts's "each run's value must be
//           disposed, …" failed ("expected [] to strictly equal [ 'async',
//           'zero' ]"). No runtime lacking the symbols is reachable, so these
//           reds show the tests see a missing dispose, not Bun's behaviour.
import { describe, expect, it } from "vitest";

describe("dispose symbols", () => {
  it("Symbol.dispose and Symbol.asyncDispose must be the symbols using and await using call", async () => {
    expect(typeof Symbol.dispose).toBe("symbol");
    expect(typeof Symbol.asyncDispose).toBe("symbol");
    const calls: string[] = [];
    {
      using _sync = { [Symbol.dispose]: () => { calls.push("using"); } };
      await using _async = { [Symbol.asyncDispose]: async () => { calls.push("await using"); } };
    }
    expect(calls).toStrictEqual(["await using", "using"]);
  });
});
