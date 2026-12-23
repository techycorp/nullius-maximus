// The real tier of crates/nmax/tests/registries.rs (a helper it spawns, not
// a vitest test): one registry request made as the release scripts make it
// (scripts/release/registry.ts: its URL and its GET, Bun's fetch, the
// release's User-Agent), always against the default registries: the
// environment passed to `url` is empty, so NMAX_RELEASE_TEST_BASE can't
// redirect it.
//
// Usage: bun tests/ask_registry.ts <registry> <name> <version> [platform|file] [--empty-user-agent]
// Prints the status, then for a PyPI 200 each file name the version JSON
// lists, one per line. Exits 1, naming the reason, when there is no answer.

import { artifact, get, pypiFiles, url, USER_AGENT } from "../scripts/release/registry.ts";

const args = process.argv.slice(2);
const emptyUserAgent = args.includes("--empty-user-agent");
const parsed = artifact(args.filter((a) => a !== "--empty-user-agent"));
const target = parsed.ok ? url(parsed.value, {}) : parsed;
const answer = target.ok ? await get(target.value, { userAgent: emptyUserAgent ? "" : USER_AGENT }) : target;
if (!answer.ok) {
  console.error(`ask: ${answer.error}`);
  process.exit(1);
}
const isPypi200 = parsed.ok && parsed.value.registry === "pypi" && answer.value.status === 200;
const files = isPypi200 ? pypiFiles(answer.value.body) : undefined;
if (files && !files.ok) {
  console.error(`ask: ${files.error}`);
  process.exit(1);
}
console.log([String(answer.value.status), ...(files?.ok ? files.value : [])].join("\n"));
