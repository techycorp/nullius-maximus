// The platforms nmax builds a native addon for, and each one's files
// (the archive's linux-gate plan, F2): the loader, the test addon's
// loader and scripts/build-addon.mjs pick through `targetFor`.
import { describe, expect, it } from "vitest";

import { type Here, targetFor } from "../../src/platform.js";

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
