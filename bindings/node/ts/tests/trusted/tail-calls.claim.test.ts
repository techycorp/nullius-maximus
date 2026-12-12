// Claim:    under Bun 1.4.4, a function in a test module whose body returns a
//           call's result directly has no frame of its own in the `.stack` of
//           an `Error` made in the callee, while one that keeps the result
//           before returning it has its frame; under Node 26.13.0 both have
//           their frames.
// Scope:    Bun 1.4.4 (`bun --bun vitest`, JSC) and Node 26.13.0 (V8),
//           darwin-arm64 (macOS 15), and linux-x64 and linux-arm64
//           (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen on
//           darwin-arm64 (Q110 a), vitest 5.1.0's `forks` pool with its
//           module runner, an ESM test module (strict code); tested on the
//           `.stack` string, as ts/src/thrown.ts reads it. ts/src/site.ts
//           reads structured call sites (`Error.prepareStackTrace`) instead,
//           which this test doesn't read: under Bun only
//           registration.test.ts's Bun cases (a helper's `() => claim(…)`, a
//           `describe` callback's) exercise them.
// Relied on by: product.md §8's Bun rows and the tests that state Bun's
//           texts: a backtrace lacks the frames of functions that returned a
//           call directly (runner.test.ts's library crash); a failure's place
//           is the caller of a callback written `() => expect(x).toBe(y)`
//           (generated-test.test.ts); a declaration a helper module makes by
//           `() => claim(…)` is placed in the helper's caller
//           (registration.test.ts; ts/src/site.ts reads the same frames
//           through structured call sites).
// Fails if: Bun keeps a tail-calling frame (JSC without proper tail calls):
//           the `tailCaller` assertion is true under Bun; or Node drops it:
//           false under Node; or the stack names no caller frame at all (a
//           stack cut to its top frame): the control fails.
//           Not modelled: sloppy-mode code (no proper tail calls in JSC);
//           nmax's dist and vitest's test modules are ESM, so strict.
// Control:  the frame of `keepingCaller` is there under both runtimes, so
//           the probe sees caller frames by name at all.
// Seen red (2026-12-08): under Bun, `tailCaller` rewritten to keep the
//           result, on the `tailCaller` assertion ("expected true to be
//           false"); under Node, that assertion run against Bun's value
//           ("expected true to be false"); under both, `Error.stackTraceLimit
//           = 1`, on the control ("expected false to be true").
import { describe, expect, it } from "vitest";

import { onRuntime } from "../support/runtime.js";

const stackHere = (): string => new Error("here").stack ?? "";

const tailCaller = (): string => stackHere();

const keepingCaller = (): string => {
  const stack = stackHere();
  return stack;
};

const hasFrame = (stack: string, name: string): boolean => new RegExp(`^\\s+at ${name} \\(`, "m").test(stack);

describe("tail calls", () => {
  it("a function returning a call directly must have no frame of its own under Bun, and must have one under Node", () => {
    const kept = keepingCaller();
    expect(kept).toMatch(/^\s+at stackHere \(/m);
    expect(hasFrame(kept, "keepingCaller")).toBe(true);
    expect(hasFrame(tailCaller(), "tailCaller")).toBe(onRuntime({ node: true, bun: false }));
  });
});
