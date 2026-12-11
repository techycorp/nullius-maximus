// The async examples in TypeScript: product.md §5's `index` claim and the
// crate docs' `answers` (crates/nmax/src/lib.rs, "Async bodies"). Rust's
// need `block_on` on the interface; in TS `real()`, the factories and the
// body may be async and the runner awaits them (writer's calls 1 and 8), so
// the subject has no `block_on`. The client is an in-process toy, declared
// with the vitest entry, so each claim registers `<name> > nmax_fast` here.
import { describe, expect, it } from "vitest";

import { claim, standIn, subject } from "../../src/index.js";
import { runClaim } from "../../src/runner.js";

type Response = { readonly status: number; readonly text: () => Promise<string> };

type Client = { readonly get: (path: string) => Promise<Response> };

type Behaviour = "healthy" | "answers500" | "unavailable" | "emptyBody" | "refusing";

const respond = async (behaviour: Behaviour): Promise<Response> => {
  if (behaviour === "refusing") throw new Error("connection refused");
  const body = behaviour === "emptyBody" ? "" : "the index";
  const status = behaviour === "answers500" ? 500 : behaviour === "unavailable" ? 503 : 200;
  return { status, text: async () => body };
};

const client = (behaviour: Behaviour): Client => ({ get: () => respond(behaviour) });

/** `Client::connect()`: async, as the real one would be. */
const connect = async (): Promise<Client> => client("healthy");

const API = subject<Client>({ about: "http:api", real: connect, unreachable: () => client("refusing") });

const healthy = standIn(API, "healthy", async () => client("healthy"));
const answers500 = standIn(API, "answers_500", () => client("answers500"));
const emptyBody = standIn(API, "empty_body", () => client("emptyBody"));
/**
 * A wrong world must fail the assertion, not error the run: `down` answers
 * 503. One that rejects (`refusing`, the unreachable stand-in's) would make the claim
 * red, in Rust too ("needs an assertion failure, got an error").
 */
const down = standIn(API, "down", () => client("unavailable"));

/** product.md §5: two clauses, each asserted after the await that gives its value. */
const index = claim(
  API,
  "index",
  {
    clauses: { STATUS: "GET / answers 200", BODY: "its body is the index" },
    scope: "the toy's test API; one account",
    version: "any",
    control: "none",
    faithful: [healthy],
    failsIf: { STATUS: [answers500], BODY: [emptyBody] },
  },
  async (c, t) => {
    const r = await c.get("/");
    t.clause("STATUS", () => expect(r.status).toBe(200));
    const body = await r.text();
    t.clause("BODY", () => expect(body).toContain("index"));
  },
);

/** The crate docs: one statement, `down` its wrong world. */
const answers = claim(
  API,
  "answers",
  {
    statement: "GET / answers 200",
    scope: "the toy's test API; one account",
    version: "any",
    control: "none",
    failsIf: [down],
  },
  async (c, t) => {
    const r = await c.get("/");
    t.asserting(() => expect(r.status).toBe(200));
  },
);

describe("the async examples in TypeScript", () => {
  it("index must be green in both tiers, each wrong world failing only its own clause", async () => {
    const fast = await runClaim(index, "fast");
    expect(fast.green, fast.message).toBe(true);
    expect(fast.block).toMatch(/\n {2}wrong-world stand-in answers_500: an assertion failure\n {4}clause STATUS: failed at .*\n.*\n {4}clause BODY: passed\n/);
    expect(fast.block).toMatch(/\n {2}wrong-world stand-in empty_body: an assertion failure\n {4}clause STATUS: passed\n {4}clause BODY: failed at /);
    expect((await runClaim(index, "real")).green).toBe(true);
  });

  it("answers must be green in both tiers, its unreachable stand-in's rejection an error the unreachable run accepts", async () => {
    const fast = await runClaim(answers, "fast");
    expect(fast.green, fast.message).toBe(true);
    expect(fast.block).toContain("  wrong-world stand-in down: an assertion failure at ts/tests/integration/async-examples.test.ts:");
    expect(fast.block).toContain("  unreachable stand-in of http:api: an error at ts/tests/integration/async-examples.test.ts:");
    const real = await runClaim(answers, "real");
    expect(real.green, real.message).toBe(true);
    expect(real.block).toContain("  wrong-world stand-in down in the claim's process: an assertion failure at ");
  });
});
