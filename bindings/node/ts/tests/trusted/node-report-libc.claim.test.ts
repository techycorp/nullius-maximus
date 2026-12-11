// Claim:    on glibc Linux, Node, and Bun under `bun --bun vitest`, give `process.report.getReport()`,
//           with `process.report.excludeNetwork` set, a header whose `glibcVersionRuntime` is a
//           non-empty string.
// Scope:    Linux only: GitHub-hosted ubuntu-24.04 (x86_64) and ubuntu-24.04-arm (arm64), glibc 2.39,
//           Node 26.13.0 and Bun 1.4.4 from mise.toml, vitest 5.1.0. On any other OS the test
//           checks nothing about the subject and says so in its name; it runs there so the Bun
//           suite's skip count stays exact.
// Relied on by: ts/src/platform.ts's hereNow, through libcFrom: the loader (ts/src/native.ts),
//           scripts/build-addon.mjs and the test addon's loader pick linux-*-gnu only when it
//           holds; without it they refuse "with an unknown libc".
// Fails if: the runtime's report has no header, or no glibcVersionRuntime in it (as a musl build's
//           would): the type assertion fails, showing what the header holds. Seen red on Linux in
//           CI only through its consumer, before hereNow existed (build-addon refused "linux-x64
//           with an unknown libc"); no runner here lacks the field, so this clause's own red is
//           not seen.
// Control:  a positive claim: the value is asserted to be a string before its length is.
import { describe, expect, it } from "vitest";

describe("Node's report on glibc Linux", () => {
  const name =
    process.platform === "linux"
      ? "the report's header must name the glibc runtime"
      : `the report's glibc runtime is a Linux claim; nothing is checked on ${process.platform}`;
  it(name, () => {
    if (process.platform !== "linux") return;
    (process.report as { excludeNetwork?: boolean }).excludeNetwork = true;
    const header = (process.report.getReport() as { header?: { glibcVersionRuntime?: unknown } }).header;
    const glibc = header?.glibcVersionRuntime;
    expect(typeof glibc, JSON.stringify(header)).toBe("string");
    expect((glibc as string).length).toBeGreaterThan(0);
  });
});
