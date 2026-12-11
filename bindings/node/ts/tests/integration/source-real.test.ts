// A source claim's real tier through the binding (T7), against a local HTTP
// server in this worker, by the test addon's `sourceRealLocal`
// (support/test-addon.ts), which runs `sourceReal`'s code off the JS
// thread, so the server answers while it runs. It allows http and moves
// GitHub raw fetches to the server, as the Rust suite's `github_at` does;
// the sequencing is the Rust claim's (`nmax-source`). Each server serves
// under its own random path prefix: the local fetcher is one per process,
// and keeps every URL's result.
import { randomUUID } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { type Server, createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { describe, expect, it, onTestFinished } from "vitest";

import type * as Binding from "../../native/binding.js";
import { testAddon } from "../support/test-addon.js";

const SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74";

type Reply = { readonly status: number; readonly type?: string; readonly body?: string; readonly location?: string };

type Site = {
  /** The URL of `path` under this server's prefix. */
  readonly url: (path: string) => string;
  /** How many requests `path` got. */
  readonly hits: (path: string) => number;
};

/** A local server answering `routes` (paths under its prefix), 404 otherwise; closed after the test. */
const serve = async (routes: Readonly<Record<string, Reply>>): Promise<Site> => {
  const prefix = `/${randomUUID()}`;
  const counts = new Map<string, number>();
  const server: Server = createServer((req, res) => {
    const path = (req.url ?? "").slice(prefix.length);
    counts.set(path, (counts.get(path) ?? 0) + 1);
    const reply = req.url?.startsWith(prefix) === true ? routes[path] : undefined;
    const r = reply ?? { status: 404 };
    res.writeHead(r.status, {
      Connection: "close",
      ...(r.type === undefined ? {} : { "Content-Type": r.type }),
      ...(r.location === undefined ? {} : { Location: `${prefix}${r.location}` }),
    });
    res.end(r.body ?? "");
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  onTestFinished(() => new Promise<void>((resolve) => server.close(() => resolve())));
  const address = server.address();
  if (address === null || typeof address === "string") throw new Error("no port");
  const base = `http://127.0.0.1:${address.port}${prefix}`;
  return { url: (path) => `${base}${path}`, hits: (path) => counts.get(path) ?? 0 };
};

/** A directory in no git repository, so no own repo refuses anything. */
const noRepo = (): string => {
  const dir = mkdtempSync(join(tmpdir(), "nmax-t7-"));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
};

const claimOf = (id: string, sources: readonly Binding.Source[]): Binding.SourceClaim => ({
  id,
  about: "toy:docs",
  header: {
    stated: { kind: "statement", statement: "quota exhaustion is refused" },
    scope: "a toy page served in this test process",
    version: { kind: "any" },
    dependsOn: [],
  },
  sources: [...sources],
});

const HEADER = "quota exhaustion is refused\n  scope: a toy page served in this test process\n  version: any";

const DOCS: Readonly<Record<string, Reply>> = {
  [`/o/r/${SHA}/src/x.rs`]: { status: 200, type: "text/plain; charset=utf-8", body: "one\ntwo three\nfour\nfive" },
  "/docs": { status: 200, type: "text/html; charset=utf-8", body: "<html><body><p>over your quota</p></body></html>" },
  "/moved": { status: 302, location: "/docs" },
};

describe("sourceRealLocal", () => {
  it("sourceRealLocal must print the block: each URL as written, fetched and redirected, its quote, and a GitHub file's lines as a #L anchor", async () => {
    const site = await serve(DOCS);
    const blob = `https://github.com/o/r/blob/${SHA}/src/x.rs`;
    const claim = claimOf("geo_docs", [
      { url: blob, quote: "three four" },
      { url: site.url("/moved"), quote: "over your quota" },
    ]);
    const judged = await testAddon.sourceRealLocal(claim, noRepo(), site.url(""));
    expect(judged.block).toBe(
      [
        `nmax: geo_docs: ${HEADER}`,
        `  source 1: ${blob}`,
        `    fetched as ${site.url(`/o/r/${SHA}/src/x.rs`)}`,
        '    quote: "three four"',
        `    found once, at ${blob}#L2-L3`,
        `  source 2: ${site.url("/moved")}`,
        `    redirected to ${site.url("/docs")}`,
        '    quote: "over your quota"',
        "    found once",
      ].join("\n"),
    );
    expect(judged.green).toBe(true);
    expect(judged.failure ?? undefined).toBeUndefined();
  });

  it("sourceRealLocal must be red with the header and each failing source's reason when a quote isn't on its page", async () => {
    const site = await serve(DOCS);
    const claim = claimOf("geo_docs", [
      { url: site.url("/docs"), quote: "over your quota" },
      { url: site.url("/docs"), quote: "under your quota" },
    ]);
    const judged = await testAddon.sourceRealLocal(claim, noRepo(), site.url(""));
    expect(judged.green).toBe(false);
    expect(judged.failure).toBe(
      `${HEADER}\nthe claim's evidence doesn't hold:\n  the real system: needs a pass, got an assertion failure (${site.url("/docs")}: quote not found: "under your quota")`,
    );
    expect(judged.block).toContain(`  source 2: ${site.url("/docs")}\n    quote: "under your quota"\n    quote not found`);
  });

  it("sourceRealLocal must fetch a URL once per process, across claims", async () => {
    const site = await serve({ "/once": { status: 200, type: "text/plain", body: "the words, once" } });
    const first = await testAddon.sourceRealLocal(claimOf("first", [{ url: site.url("/once"), quote: "the words" }]), noRepo(), site.url(""));
    const second = await testAddon.sourceRealLocal(claimOf("second", [{ url: site.url("/once"), quote: "once" }]), noRepo(), site.url(""));
    expect([first.green, second.green]).toStrictEqual([true, true]);
    expect(site.hits("/once")).toBe(1);
  });
});
