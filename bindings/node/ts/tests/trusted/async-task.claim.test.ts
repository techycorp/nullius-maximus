// Claim:    a `#[napi]` function returning an napi-rs `AsyncTask` returns, in
//           JS, a Promise that resolves with the value the task's `resolve`
//           returns, under Node and under Bun.
// Scope:    Node 26.13.0 and Bun 1.4.4 (`bun --bun vitest`), darwin-arm64
//           (macOS 15), and linux-x64 and linux-arm64 (ubuntu-24.04, glibc
//           2.39) on a green CI run, reds seen on darwin-arm64 (Q110 a),
//           vitest 5.1.0's `forks` pool, napi 3.17.0 / napi-derive 3.8.0;
//           the test addon's `sourceRealLocal` (support/test-addon.ts), the
//           shipped `sourceReal`'s task with the local network, against a
//           `node:http` server in this worker, which answers while the task
//           computes.
// Relied on by: `runSource` (ts/src/run-source.ts) and the generated
//           `nmax_real` test of a source claim: they await `sourceReal` and
//           read its `green`, `failure` and `block`.
// Fails if: the runtime hands back something other than `resolve`'s value
//           (no Promise, a Promise of undefined, of the task itself, or one
//           that rejects): the Promise or the equality assertion fails.
// Control:  the value is the block a quote found once on the served page
//           gives, which only a fetch of that page can make.
// Seen red (2026-12-08), under Node and under Bun: the test addon rebuilt
//           with `resolve` returning its output with `green` flipped and the
//           block replaced ("expected { green: false, …(2) } to strictly
//           equal { green: true, …(2) }"); the Promise clause, with the
//           synchronous `sourceFast` called in `sourceRealLocal`'s place
//           ("expected { green: false, …(1) } to be an instance of
//           Promise").
import { randomUUID } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { type Server, createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { describe, expect, it, onTestFinished } from "vitest";

import { testAddon } from "../support/test-addon.js";

/** A local server answering one page under a random prefix, closed after the test; its base URL. */
const servePage = async (body: string): Promise<string> => {
  const prefix = `/${randomUUID()}`;
  const server: Server = createServer((req, res) => {
    const found = req.url === `${prefix}/page`;
    res.writeHead(found ? 200 : 404, { Connection: "close", "Content-Type": "text/plain; charset=utf-8" });
    res.end(found ? body : "");
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  onTestFinished(() => new Promise<void>((resolve) => server.close(() => resolve())));
  const address = server.address();
  if (address === null || typeof address === "string") throw new Error("no port");
  return `http://127.0.0.1:${address.port}${prefix}`;
};

const noRepo = (): string => {
  const dir = mkdtempSync(join(tmpdir(), "nmax-t11-"));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
};

describe("an AsyncTask", () => {
  it("an AsyncTask export must return a Promise resolving with its resolve's value", async () => {
    const base = await servePage("the task resolves its promise");
    const pending: unknown = testAddon.sourceRealLocal(
      {
        id: "task",
        about: "toy:docs",
        header: { stated: { kind: "statement", statement: "s" }, scope: "a toy page", version: { kind: "any" }, dependsOn: [] },
        sources: [{ url: `${base}/page`, quote: "resolves its" }],
      },
      noRepo(),
      base,
    );
    expect(pending).toBeInstanceOf(Promise);
    const judged = await (pending as ReturnType<typeof testAddon.sourceRealLocal>);
    expect({ green: judged.green, failure: judged.failure ?? undefined, block: judged.block }).toStrictEqual({
      green: true,
      failure: undefined,
      block: [`nmax: task: s\n  scope: a toy page\n  version: any`, `  source 1: ${base}/page`, '    quote: "resolves its"', "    found once"].join("\n"),
    });
  });
});
