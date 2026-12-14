# nmax in TypeScript

How to use `@techycorp/nmax` with vitest, under Node or Bun. The example is in the
[README](../README.md#typescript); what nmax does, precisely, is in [product.md](product.md).

`claim`, `source` and `assumption` declare claims, source claims and assumptions at a test file's top level.

## Install

`@techycorp/nmax` is on npm since 0.6.0 (2026-12-13), with prebuilt addons for linux-x64-gnu, linux-arm64-gnu and
darwin-arm64. Each addon is its own package, `@techycorp/nmax-<platform>`, listed in `optionalDependencies` and marked
with its `os`, `cpu` and `libc`. No other platform has an addon: not musl Linux, Intel macOS or Windows.

```sh
npm install --save-dev @techycorp/nmax vitest vite
```

**Peer dependencies: vitest, and so vite.** The package's `package.json` (`bindings/node/package.json`) declares
`"peerDependencies": { "vitest": ">=5.0 <6" }`, not optional: nmax's claims register and run as vitest tests. A
project on another test runner (tape, mocha, `node:test`) must install vitest too and run its claim files under it.
nmax declares no vite range; vite is needed because vitest requires it, as a peer that isn't optional (vitest 5.1.2
declares `vite` `^6.4.0 || ^7.0.0 || ^8.0.0`, on npm, 2026-12-13). It needs Node 24 or later.

0.6.0 from npm has been seen running on Node 24 in a consumer's CI, on GitHub's ubuntu-26.04 (x64) and macos-26 arm64
runners (outpunch PR #11, 2026-12-13; run 49153434861, jobs `node-claims (ubuntu-latest)` and
`node-claims (macos-latest)`).
The linux-arm64-gnu addon hasn't been seen running.

The `engines` field's `node >=24` doesn't stop an install: in that CI's `node-test` jobs, `npm ci` on Node 22
(v22.23.5, npm 10.9.9) installed 0.6.0 with only an `EBADENGINE` warning, on ubuntu and macOS. Engine-strict hasn't
been tried.

## The real tier

`<claim> > nmax_real` is registered only when `NMAX_REAL` is `"1"` while vitest collects the claim's file. Unset or
`""` means the fast tier only; any other value fails collection. Set it with a vitest project's `test.env`, not the
shell, so the fast project never sees it:

```js
// vitest.config.js
export default {
  test: {
    projects: [
      { test: { name: "fast", include: ["tests/**/*.test.ts"] } },
      { test: { name: "real", include: ["tests/**/*.test.ts"], env: { NMAX_REAL: "1" }, allowOnly: false } },
    ],
  },
};
```

Run `vitest run --project fast` in the gate, and `vitest run --project real` in the real-tier recipe; that runs each
claim's `nmax_fast` again too. A plain `vitest run` with no `--project` runs both projects, the real tier included.

The real tier makes one real value with the subject's `real()` and runs, in order:

1. the control,
2. the claim,
3. each perturbation, on the value its factory makes from the real one,
4. for a claim with no faithful stand-in, each wrong-world stand-in, in the same process.

It disposes the real value once, after every run. A perturbation returns a new value of its own, disposed after its
run. One that returns the real value itself, or a value that resolves the real value's own `Symbol.dispose` or
`Symbol.asyncDispose` (`{ ...real }`, `Object.assign`, `Object.create(real)`, a Proxy), is refused as
`factory failed`, since ending it would end the real value under the later runs. Give the new value its own dispose,
or none; a fresh class instance, whose dispose is on its prototype, is fine. Mutating the real value and returning a
copy isn't detected.

A subject's `versionProbe` is called once, right after `real()`, on the real value, inside the same dispose-on-throw
as the runs; an aborted test calls none. Its note (`nmax: <claim>: version: …`) prints before the block, red or green.
The abort signal is checked between steps, not raced against them: a probe or a body that never returns keeps the
test waiting past its timeout, and the real value is then never disposed.

## The real-tier guard

Run the real tier through `nmax-real-guard -- --project real`, not `vitest run` alone. It takes any vitest arguments,
and the `--` is optional. This is the TypeScript [empty-run guard](glossary.md#empty-run-guard):

- It lists the tests first (`vitest list --no-staticParse` with the same arguments) and fails before running anything
  if no `<claim> > nmax_real` is listed.
- It runs `vitest run` with the default reporter, plus nmax's own reporter, which writes each test's outcome to a
  temp file the guard picks; your `outputFile` settings don't affect it. Pass your own `--reporter` to change the
  reporter: a `reporters` list in the config isn't used once a `--reporter` is given (observed with vitest 5.1.0).
- When the real tier is red, the guard exits with vitest's own exit code. After a green run it fails unless every
  listed `nmax_real` passed or failed, naming those that didn't. That catches a `beforeEach` that calls `ctx.skip`
  (listed, skipped, exit 0), even beside another claim that ran. `describe.skip`, `skipIf` and a stray `.only` already
  leave the test out of the listing.
- Keep `allowOnly: false` in the real project. `--shard` is refused. `NMAX_REAL` must come from the project's
  `test.env`.
- Ctrl-C (or SIGTERM) stops vitest, removes the guard's temp files and exits 130 (143).

## Output under an AI agent

Under an AI agent, vitest 5 picks its `minimal` reporter, which hides a passing test's output. So a passing claim's
notes (a clause checked only in the real tier, an uncovered site) don't show; a red or timed-out claim's output does.
`vitest run --reporter=default`, or `reporters: ["default"]` in the config, shows them.

A green claim's `nmax_real` prints its [block of runs](glossary.md#block-of-runs) to stderr: each run, and under it
each clause's state. So which clause each wrong world failed shows on green too. The minimal reporter, `--silent` and
a config's `silent: 'passed-only'` hide it, and `nmax-real-guard` runs the default reporter unless its arguments name
one. The fast tier prints no block; a red claim's block is in its report.

A claim whose runs need longer than `testTimeout` sets its own `timeout` option, in milliseconds.

## Assumptions and the ratchet

`assumption("name", { about, statement, context })` at a test file's top level registers `<name> > nmax_assumption`,
reported skipped, never passed. The report is the skip note, shown by `--reporter=verbose`, and goes to stderr, shown
by the default reporter unless `--silent`. The `minimal` reporter, vitest's pick under an AI agent, shows neither.

The ratchet is `nmax-ratchet [--file F] [--] [vitest list args]` in the gate. It runs the project's own vitest as
`vitest list --no-staticParse <args>` in the directory of the nearest `package.json`, counts each test file's
assumptions once however many projects include it, and fails unless the count equals the number in
`nmax-assumptions` beside that `package.json` (missing: 0). A repository with Rust assumptions too gives the TS ratchet
its own file, as nmax does in `bindings/node` (`--file ts/nmax-assumptions`).

A consumer whose vitest config uses the `threads` pool declares the assumption nmax's own gate rests on, and names it
in its stand-ins' `dependsOn`. nmax's declaration, in `bindings/node/ts/tests/assumptions.test.ts`, isn't shipped:

```ts
// tests/assumptions.test.ts
import { assumption } from "@techycorp/nmax";

export const ADDON_UNDER_THREADS = assumption("addon_loads_under_vitest_threads", {
  about: "napi-rs addon under vitest's threads pool",
  statement: "nmax's addon loads and runs in vitest's threads pool as in its forks pool",
  context: "untested: nmax's gate runs forks only (nmax's bindings/node/ts/tests/assumptions.test.ts)",
});
```

## Source claims

`source("name", { about, statement, scope, version, dependsOn?, sources: [{ url, quote }], timeout? })` at a test
file's top level registers two tests:

- `<name> > nmax_fast`, network-free: the URL rules, and no source into the `origin` of the git repository holding
  that test file.
- under `NMAX_REAL=1`, `<name> > nmax_real`. It fetches each page once per process with the Rust claim's client and
  checks each quote is on it exactly once. Its block goes to stderr.

Set `timeout` (milliseconds) above vitest's 5 s default when the pages are slow: a claim's distinct pages are fetched
in turn, each up to 60 s, so N pages may take up to N × 60 s. nmax's own example:

```ts
import { exact, source } from "@techycorp/nmax";

const ONESHOT = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs";

source("oneshot_sender_doc", {
  about: "github:tokio-rs/tokio",
  statement: "a tokio oneshot Sender is the producer's handle, and send takes it by value, so it sends at most once",
  scope: "tokio's source at one commit, quoted as an example of a code source claim; nmax runs no tokio",
  version: exact("d64421a1fcd56d17b6a6347935246fbd22052b74"),
  sources: [
    { url: ONESHOT, quote: "The `Sender` handle is used by the producer to send the value." },
    { url: ONESHOT, quote: "pub fn send(mut self, t: T) -> Result<(), T> {" },
  ],
  timeout: 90_000,
});
```

## The version probe

`subject({ about, real, unreachable, versionProbe })`, a `(real: T) => string | Promise<string>`. A throw, a rejection
or an answer that isn't a string fails it. It answers the real value's version exactly as the claims' `version`
should compare it: strip a trailing newline or a pre-release suffix there, or declare `exact`. The real tier calls it
once on the real value and makes a claim red when the answer is outside its `version`, isn't a version, or the probe
fails ("read the changelog, then update the claim's version"); the runs still run. It prints
`nmax: <claim>: version: <about> is <answer>; the claim says <version>` before the block, and `version not checked`
for a claim whose `version` isn't `any` on a subject without one. Prefer `>=` to `=` for a subject that updates
itself, so an update stays green while the evidence holds. Details: [product.md](product.md), section 3.

## Under Bun

Run vitest on Bun with `bun --bun vitest`; `bunx vitest` without `--bun` runs
it on Node. nmax is tested on Bun 1.4.4 as on Node, with these differences:

- JSC's proper tail calls drop the frame of a function that returns a call directly. So a place written
  `() => expect(x).toBe(y)` is the `t.clause` or `t.asserting` call's.
- A helper module that returns `claim(…)` directly registers the claim in the test file that calls it, instead of
  being refused. So does one another test file exports, which is refused under Node: a declaration there would
  register in neither file.
- With vite's module runner, a helper that keeps the result (`const c = claim(…); return c;`) is refused under Bun as
  under Node. Without it (`experimental.viteModuleRunner: false`), Bun drops that helper's frame too and registers the
  claim in the calling file.
- A `describe` callback written `() => claim(…)` is refused: give it a block body. So is a claim in a test file
  another test file loads with `require()`: load it with `import`.
- Error texts in reports are JSC's.

The bins run vitest on the runtime that starts them: `bun --bun node_modules/.bin/nmax-real-guard …` or
`bun --bun run nmax-real-guard …` runs the real tier on Bun; `bun run` without `--bun` follows the bin's `node`
shebang and runs it on Node. Their `--` is optional, since bun drops one that directly follows the script.
