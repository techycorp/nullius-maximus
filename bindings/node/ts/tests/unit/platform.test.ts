// The platforms nmax builds a native addon for, and each one's files
// (the archive's linux-gate plan, F2): the loader, the test addon's
// loader and scripts/build-addon.mjs pick through `targetFor`.
import { describe, expect, it } from "vitest";

import { type Here, type Reporter, TARGETS, hereFrom, libcFrom, reportWithoutNetwork, targetFor } from "../../src/platform.js";

describe("targetFor", () => {
  it.each([
    {
      here: { platform: "darwin", arch: "arm64" },
      key: "darwin-arm64",
      record: "darwin-arm64",
      library: "libnmax_node.dylib",
    },
    {
      here: { platform: "linux", arch: "arm64", libc: "gnu" },
      key: "linux-arm64-gnu",
      record: "linux-arm64",
      library: "libnmax_node.so",
    },
    {
      here: { platform: "linux", arch: "x64", libc: "gnu" },
      key: "linux-x64-gnu",
      record: "linux-x64",
      library: "libnmax_node.so",
    },
  ] satisfies readonly { readonly here: Here; readonly key: string; readonly record: string; readonly library: string }[])("targetFor must name $key's addon, test addon and cargo library", ({ here, key, record, library }) => {
    expect(targetFor(here)).toStrictEqual({
      ok: true,
      value: { key, record, addon: `nmax.${key}.node`, testAddon: `nmax-test.${key}.node`, library },
    });
  });

  it.each<{ readonly here: Here; readonly named: string }>([
    { here: { platform: "linux", arch: "x64", libc: "musl" }, named: "linux-x64-musl" },
    { here: { platform: "linux", arch: "arm64", libc: "musl" }, named: "linux-arm64-musl" },
    { here: { platform: "linux", arch: "x64" }, named: "linux-x64 with an unknown libc" },
    { here: { platform: "linux", arch: "arm64" }, named: "linux-arm64 with an unknown libc" },
    { here: { platform: "linux", arch: "ia32", libc: "gnu" }, named: "linux-ia32-gnu" },
    { here: { platform: "darwin", arch: "x64" }, named: "darwin-x64" },
    { here: { platform: "win32", arch: "x64" }, named: "win32-x64" },
  ])("targetFor must refuse $named, naming it and the platforms nmax builds for", ({ here, named }) => {
    expect(targetFor(here)).toStrictEqual({
      ok: false,
      message: `@techycorp/nmax builds native addons for darwin-arm64, linux-arm64-gnu and linux-x64-gnu only; this is ${named}`,
    });
  });
});

describe("TARGETS", () => {
  it("TARGETS must list each platform nmax builds for, as targetFor picks it", () => {
    expect(TARGETS?.map((target) => target.key)).toStrictEqual(["darwin-arm64", "linux-arm64-gnu", "linux-x64-gnu"]);
    const linux = targetFor({ platform: "linux", arch: "x64", libc: "gnu" });
    expect(linux.ok).toBe(true);
    expect(TARGETS.at(-1)).toStrictEqual(linux.ok ? linux.value : undefined);
  });
});

describe("libcFrom", () => {
  it("libcFrom must read glibc from a report whose header has glibcVersionRuntime", () => {
    expect(libcFrom({ header: { glibcVersionRuntime: "2.39" } })).toBe("gnu");
  });

  it.each<{ readonly name: string; readonly report: unknown }>([
    { name: "a header without glibcVersionRuntime", report: { header: {} } },
    { name: "an empty glibcVersionRuntime", report: { header: { glibcVersionRuntime: "" } } },
    { name: "a report without a header", report: {} },
    { name: "no report", report: undefined },
  ])("libcFrom must give no libc for $name", ({ report }) => {
    expect(libcFrom(report)).toBeUndefined();
  });
});

describe("hereFrom", () => {
  it("hereFrom must ask Linux's report for the libc", () => {
    expect(hereFrom({ platform: "linux", arch: "x64", report: () => ({ header: { glibcVersionRuntime: "2.39" } }) })).toStrictEqual({
      platform: "linux",
      arch: "x64",
      libc: "gnu",
    });
  });

  it("hereFrom must not ask for a report off Linux", () => {
    const report = (): unknown => {
      throw new Error("asked for a report");
    };
    expect(hereFrom({ platform: "darwin", arch: "arm64", report })).toStrictEqual({ platform: "darwin", arch: "arm64", libc: undefined });
  });
});

describe("reportWithoutNetwork", () => {
  it("reportWithoutNetwork must take the report without its network section and leave the setting as it was", () => {
    const seen: (boolean | undefined)[] = [];
    const reporter: Reporter = {
      excludeNetwork: false,
      getReport: () => {
        seen.push(reporter.excludeNetwork);
        return { header: {} };
      },
    };
    expect(reportWithoutNetwork(reporter)).toStrictEqual({ header: {} });
    expect([seen, reporter.excludeNetwork]).toStrictEqual([[true], false]);
  });

  it("reportWithoutNetwork must restore the setting when the report throws", () => {
    const reporter: Reporter = {
      excludeNetwork: false,
      getReport: () => {
        throw new Error("no report");
      },
    };
    expect(() => reportWithoutNetwork(reporter)).toThrow("no report");
    expect(reporter.excludeNetwork).toBe(false);
  });
});
