// A source claim's load-time refusals (T7): each of the Rust macro's
// compile-fail cases (crates/nmax-negative/src/cf_source_*.rs) from plain
// JS, refused when the declaration runs with the macro's message worded
// for TypeScript, plus the shapes only JS can give. Declared through the
// runner entry, which registers nothing. Not reachable from JS: a key given
// twice (`cf_source_duplicate_key`, `cf_source_pair_duplicate_key`), since
// an object literal keeps the last.
import { describe, expect, it } from "vitest";

import { assumption, claim, exact, standIn, source, subject } from "../../src/runner.js";

const SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74";
const BLOB = `https://github.com/tokio-rs/tokio/blob/${SHA}/tokio/src/sync/oneshot.rs`;

const VALID = {
  about: "github:tokio-rs/tokio",
  statement: "a oneshot Sender sends at most once",
  scope: "tokio's source at one commit",
  version: exact(SHA),
  sources: [{ url: BLOB, quote: "pub fn send(mut self, t: T) -> Result<(), T> {" }],
};

/** A source claim with every key valid, `over` replacing or adding keys. */
const sourceClaim = (over: Record<string, unknown> = {}): unknown => source("oneshot", { ...VALID, ...over } as never);

const without = (...keys: string[]): Record<string, unknown> =>
  Object.fromEntries(Object.entries(VALID).filter(([k]) => !keys.includes(k)));

const stateless = assumption("stateless", { about: "toy", statement: "s", context: "c" });
const GEO = subject<number>({ about: "toy:geo", real: () => 1, unreachable: () => 0 });
const always = standIn(GEO, "always", () => 1);
const aClaim = claim(GEO, "c", { statement: "s", scope: "s", version: "any", control: "none", failsIf: [always] }, () => {});

describe("valid source claims", () => {
  it("source must accept a declaration when every rule holds (the control)", () => {
    expect(() => sourceClaim()).not.toThrow();
    expect(() => sourceClaim({ version: "any", dependsOn: [stateless], timeout: 30_000 })).not.toThrow();
    expect(() => sourceClaim({ version: ">=1.2, <2", sources: [{ url: "https://docs.rs/tokio", quote: "x" }] })).not.toThrow();
  });
});

const SOURCE_HINT = '`sources: [{ url: "…", quote: "…" }]`';
const SCOPE_HINT = '`scope: "…"`: where the quoted pages may differ from the subject our code uses, or that they don\'t';
const VERSION_HINT = '`version: ">=1.2, <2"`, the versions the quoted pages describe; `"any"` or `exact("…")`';

const CASES: readonly { name: string; make: () => unknown; message: string }[] = [
  {
    name: "a branch URL (cf_source_branch_url)",
    make: () => sourceClaim({ sources: [{ url: "https://github.com/o/r/blob/main/x.rs", quote: "q" }] }),
    message: "nmax.source: source 1: a code URL must be pinned to a full 40-hex commit SHA",
  },
  {
    name: "a short SHA (cf_source_short_sha)",
    make: () => sourceClaim({ sources: [{ url: "https://github.com/o/r/blob/d64421a/x.rs", quote: "q" }] }),
    message: "nmax.source: source 1: a code URL must be pinned to a full 40-hex commit SHA",
  },
  {
    name: "clauses (cf_source_clauses)",
    make: () => sourceClaim({ clauses: { A: "a" } }),
    message: "nmax.source: a source claim has one clause, its `statement`; `clauses` is for tested claims",
  },
  {
    name: "a repeated pair (cf_source_duplicate)",
    make: () => sourceClaim({ sources: [VALID.sources[0], VALID.sources[0]] }),
    message: "nmax.source: source 2 repeats source 1 (same page, same quote)",
  },
  {
    name: "an empty quote (cf_source_empty_quote)",
    make: () => sourceClaim({ sources: [VALID.sources[0], { url: BLOB, quote: " ​ " }] }),
    message: "nmax.source: source 2: the quote is empty after normalization",
  },
  {
    name: "an empty statement (cf_source_empty_statement)",
    make: () => sourceClaim({ statement: " " }),
    message: "nmax.source: `statement` is empty",
  },
  {
    name: "an http URL (cf_source_http)",
    make: () => sourceClaim({ sources: [{ url: "http://docs.rs/tokio", quote: "q" }] }),
    message: "nmax.source: source 1: a source URL must be https",
  },
  {
    name: "about, scope and version left out (cf_source_keys_omitted)",
    make: () => source("s", without("about", "scope", "version") as never),
    message: `nmax.source: \`about\`, \`scope\` and \`version\` are required: \`about: "…"\`; ${SCOPE_HINT}; ${VERSION_HINT}`,
  },
  {
    name: "no sources (cf_source_no_sources)",
    make: () => sourceClaim({ sources: [] }),
    message: "nmax.source: a source claim needs at least one source",
  },
  {
    name: "about left out (cf_source_omitted_about)",
    make: () => source("s", without("about") as never),
    message: 'nmax.source: `about` is required (`about: "…"`)',
  },
  {
    name: "sources left out (cf_source_omitted_sources)",
    make: () => source("s", without("sources") as never),
    message: `nmax.source: \`sources\` is required (${SOURCE_HINT})`,
  },
  {
    name: "statement left out (cf_source_omitted_statement)",
    make: () => source("s", without("statement") as never),
    message: 'nmax.source: `statement` is required (`statement: "…"`)',
  },
  {
    name: "a source without quote (cf_source_pair_missing_quote)",
    make: () => sourceClaim({ sources: [{ url: BLOB }] }),
    message: "nmax.source: source 1: a source needs `quote`",
  },
  {
    name: "a source without url (cf_source_pair_missing_url)",
    make: () => sourceClaim({ sources: [{ quote: "q" }] }),
    message: "nmax.source: source 1: a source needs `url`",
  },
  {
    name: "an unknown key in a source (cf_source_pair_unknown_key)",
    make: () => sourceClaim({ sources: [{ ...VALID.sources[0], lines: "1-2" }] }),
    message: "nmax.source: source 1: unknown key `lines`; expected url and quote",
  },
  {
    name: "an empty scope (cf_source_scope_empty)",
    make: () => sourceClaim({ scope: "" }),
    message: "nmax.source: `scope` is empty: say where the quoted pages may differ from the subject our code uses, or that they don't",
  },
  {
    name: "scope left out (cf_source_scope_omitted)",
    make: () => source("s", without("scope") as never),
    message: `nmax.source: \`scope\` is required (${SCOPE_HINT})`,
  },
  {
    name: "an unknown key (cf_source_unknown_key)",
    make: () => sourceClaim({ url: BLOB }),
    message: "nmax.source: unknown key `url`; expected about, statement, scope, version, dependsOn, sources or timeout",
  },
  {
    name: "version left out (cf_source_version_omitted)",
    make: () => source("s", without("version") as never),
    message: `nmax.source: \`version\` is required (${VERSION_HINT})`,
  },
  {
    name: "a version no version meets",
    make: () => sourceClaim({ version: ">=2, <1" }),
    message: "nmax.source: `version`: no version meets every comparison of `>=2, <1`",
  },
  {
    name: "sources that aren't a list",
    make: () => sourceClaim({ sources: { url: BLOB, quote: "q" } }),
    message: "nmax.source: `sources` is a list of { url, quote }, not an object",
  },
  {
    name: "a source that isn't an object",
    make: () => sourceClaim({ sources: [BLOB] }),
    message: `nmax.source: source 1 is an object { url, quote }, not the string ${JSON.stringify(BLOB)}`,
  },
  {
    name: "a url that isn't a string",
    make: () => sourceClaim({ sources: [{ url: 7, quote: "q" }] }),
    message: "nmax.source: source 1: `url` is a string, not a number",
  },
  {
    name: "a claim in dependsOn",
    make: () => sourceClaim({ dependsOn: [aClaim] }),
    message: "nmax.source: `dependsOn` lists assumptions, not the claim `c`",
  },
  {
    name: "a source claim in dependsOn",
    make: () => sourceClaim({ dependsOn: [sourceClaim()] }),
    message: "nmax.source: `dependsOn` lists assumptions, not the source claim `oneshot`",
  },
  {
    name: "a timeout that isn't positive",
    make: () => sourceClaim({ timeout: 0 }),
    message: "nmax.source: `timeout` is a positive number of milliseconds, not 0",
  },
  {
    name: "an empty name",
    make: () => source(" ", VALID as never),
    message: "nmax.source: the name is empty",
  },
  {
    name: "options that aren't an object",
    make: () => source("s", "x" as never),
    message: 'nmax.source: the options are an object, not the string "x"',
  },
];

describe("refused source claims", () => {
  it.each(CASES)("source must refuse $name", ({ make, message }) => {
    expect(make).toThrow(new Error(message));
  });
});
