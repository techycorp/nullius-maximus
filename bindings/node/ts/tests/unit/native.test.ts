// The loader's checks around the addon (the archive's ts-wrapper plan,
// writer's call 15; T9; the archive's linux-gate plan, F2): the build
// recorded for this platform and a platform nmax builds for, both checked
// before any file is touched, and an addon whose version() matches
// package.json's version and build.json's commit. Where the addon comes from
// (P2's plan, 2.3): the in-repo ts/native when its build.json exists, else the
// installed platform package @techycorp/nmax-<key> at the package's own
// version, else a refusal naming that package.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { describe, expect, it, onTestFinished } from "vitest";

import { type LoadInputs, loadNative, resolveInstalled, resolveInstalledWith } from "../../src/native.js";
import type { Libc } from "../../src/platform.js";

type Stamp = { readonly version: string; readonly commit: string };
type Build = Stamp & { readonly platform?: string };

const STAMP: Stamp = { version: "0.1.0", commit: "abc123" };

const makeInputs = (
  over: {
    readonly platform?: string;
    readonly arch?: string;
    readonly libc?: Libc;
    readonly packageVersion?: string;
    readonly build?: Build;
    readonly addon?: Stamp;
    /** No ts/native/build.json: an installed package, not the repo. */
    readonly noDevBuild?: boolean;
    /** An installed platform package, resolvable by its name. */
    readonly platformPackage?: { readonly name: string; readonly version?: string; readonly build?: Build };
  } = {},
): { readonly inputs: LoadInputs; readonly loaded: string[]; readonly platformDir: string } => {
  const dir = mkdtempSync(join(tmpdir(), "nmax-loader-"));
  const platformDir = mkdtempSync(join(tmpdir(), "nmax-loader-platform-"));
  onTestFinished(() => {
    rmSync(dir, { recursive: true, force: true });
    rmSync(platformDir, { recursive: true, force: true });
  });
  writeFileSync(join(dir, "package.json"), JSON.stringify({ name: "@techycorp/nmax", version: over.packageVersion ?? STAMP.version }));
  if (over.noDevBuild !== true) writeFileSync(join(dir, "build.json"), JSON.stringify(over.build ?? STAMP));
  const pkg = over.platformPackage;
  if (pkg !== undefined) {
    writeFileSync(join(platformDir, "package.json"), JSON.stringify({ name: pkg.name, version: pkg.version ?? STAMP.version }));
    writeFileSync(join(platformDir, "build.json"), JSON.stringify(pkg.build ?? STAMP));
  }
  const loaded: string[] = [];
  const addon = over.addon ?? STAMP;
  return {
    loaded,
    platformDir,
    inputs: {
      platform: over.platform ?? "darwin",
      arch: over.arch ?? "arm64",
      libc: over.libc,
      nativeDir: dir,
      packageJson: join(dir, "package.json"),
      resolvePlatform: (name) => (pkg !== undefined && name === pkg.name ? platformDir : undefined),
      load: (path) => {
        loaded.push(path);
        return { version: () => addon } as unknown as ReturnType<LoadInputs["load"]>;
      },
    },
  };
};

const BUILDS = "@techycorp/nmax builds native addons for darwin-arm64, linux-arm64-gnu and linux-x64-gnu only";

describe("loadNative's platform check", () => {
  it.each<{ readonly platform: string; readonly arch: string; readonly libc?: Libc; readonly recorded?: string; readonly built: string }>([
    { platform: "linux", arch: "x64", libc: "gnu", built: "darwin-arm64" },
    { platform: "linux", arch: "arm64", libc: "gnu", built: "darwin-arm64" },
    { platform: "linux", arch: "x64", built: "darwin-arm64" },
    { platform: "darwin", arch: "x64", built: "darwin-arm64" },
    { platform: "win32", arch: "x64", built: "darwin-arm64" },
    { platform: "darwin", arch: "arm64", recorded: "linux-x64", built: "linux-x64" },
    { platform: "linux", arch: "arm64", libc: "gnu", recorded: "linux-x64", built: "linux-x64" },
  ])(
    "loadNative must refuse a build recorded for $built on $platform-$arch, naming both, before touching any addon",
    ({ platform, arch, libc, recorded, built }) => {
      const { inputs, loaded } = makeInputs({ platform, arch, ...(libc && { libc }), build: { ...STAMP, ...(recorded && { platform: recorded }) } });
      expect(() => loadNative(inputs)).toThrow(
        `@techycorp/nmax: this package's native addon is built for ${built}; this is ${platform}-${arch}`,
      );
      expect(loaded).toStrictEqual([]);
    },
  );

  it.each<{ readonly platform: string; readonly arch: string; readonly libc?: Libc; readonly named: string }>([
    { platform: "linux", arch: "x64", named: "linux-x64 with an unknown libc" },
    { platform: "linux", arch: "x64", libc: "musl", named: "linux-x64-musl" },
    { platform: "win32", arch: "x64", named: "win32-x64" },
  ])("loadNative must refuse $named with a build recorded for it, naming the platforms nmax builds for, before touching the file", ({ platform, arch, libc, named }) => {
    const { inputs, loaded } = makeInputs({ platform, arch, ...(libc && { libc }), build: { ...STAMP, platform: `${platform}-${arch}` } });
    expect(() => loadNative(inputs)).toThrow(`${BUILDS}; this is ${named}`);
    expect(loaded).toStrictEqual([]);
  });

  it.each<{ readonly platform: string; readonly arch: string; readonly libc?: Libc; readonly recorded?: string; readonly addon: string }>([
    { platform: "darwin", arch: "arm64", addon: "nmax.darwin-arm64.node" },
    { platform: "darwin", arch: "arm64", recorded: "darwin-arm64", addon: "nmax.darwin-arm64.node" },
    { platform: "linux", arch: "x64", libc: "gnu", recorded: "linux-x64", addon: "nmax.linux-x64-gnu.node" },
    { platform: "linux", arch: "arm64", libc: "gnu", recorded: "linux-arm64", addon: "nmax.linux-arm64-gnu.node" },
  ])("loadNative must load $addon on $platform-$arch with a build recorded as $recorded", ({ platform, arch, libc, recorded, addon }) => {
    const { inputs, loaded } = makeInputs({ platform, arch, ...(libc && { libc }), build: { ...STAMP, ...(recorded && { platform: recorded }) } });
    expect(loadNative(inputs).version()).toStrictEqual(STAMP);
    expect(loaded).toStrictEqual([join(inputs.nativeDir, addon)]);
  });

  it("loadNative must refuse another platform by the platforms nmax builds for when build.json is missing", () => {
    const { inputs, loaded } = makeInputs({ platform: "linux", arch: "x64", noDevBuild: true });
    expect(() => loadNative(inputs)).toThrow(`${BUILDS}; this is linux-x64 with an unknown libc`);
    expect(loaded).toStrictEqual([]);
  });
});

describe("loadNative's version and commit check", () => {
  it("loadNative must refuse an addon of another version than package.json's, naming both", () => {
    const { inputs } = makeInputs({ packageVersion: "0.2.0", build: { version: "0.2.0", commit: "abc123" } });
    expect(() => loadNative(inputs)).toThrow(
      "@techycorp/nmax: the native addon is version 0.1.0, but the package is 0.2.0; reinstall the package",
    );
  });

  it("loadNative must refuse an addon from another build than build.json's, naming both commits", () => {
    const { inputs } = makeInputs({ build: { version: "0.1.0", commit: "def456" } });
    expect(() => loadNative(inputs)).toThrow(
      "@techycorp/nmax: the native addon was built from abc123, but build.json records def456; reinstall the package",
    );
  });

  it("loadNative must refuse a build.json of another version than package.json's, naming both, before loading the addon", () => {
    const { inputs, loaded } = makeInputs({ build: { version: "0.2.0", commit: "abc123" } });
    expect(() => loadNative(inputs)).toThrow(
      "@techycorp/nmax: build.json records version 0.2.0, but the package is 0.1.0; reinstall the package",
    );
    expect(loaded).toStrictEqual([]);
  });

  it.each([{ text: "null" }, { text: "1" }, { text: '"darwin-arm64"' }, { text: "[]" }])(
    "loadNative must refuse a build.json holding $text, naming the file, before loading the addon",
    ({ text }) => {
      const { inputs, loaded } = makeInputs();
      writeFileSync(join(inputs.nativeDir, "build.json"), text);
      expect(() => loadNative(inputs)).toThrow(`@techycorp/nmax: can't read ${join(inputs.nativeDir, "build.json")}`);
      expect(loaded).toStrictEqual([]);
    },
  );

  it("loadNative must refuse a platform package's missing build.json, naming the file", () => {
    const name = "@techycorp/nmax-darwin-arm64";
    const { inputs, platformDir } = makeInputs({ noDevBuild: true, platformPackage: { name } });
    rmSync(join(platformDir, "build.json"));
    expect(() => loadNative(inputs)).toThrow(`@techycorp/nmax: can't read ${join(platformDir, "build.json")}`);
  });
});

describe("loadNative's source of the addon", () => {
  it("loadNative must load the in-repo addon when ts/native has a build.json, even with a platform package installed", () => {
    const { inputs, loaded } = makeInputs({ platformPackage: { name: "@techycorp/nmax-darwin-arm64" } });
    expect(loadNative(inputs).version()).toStrictEqual(STAMP);
    expect(loaded).toStrictEqual([join(inputs.nativeDir, "nmax.darwin-arm64.node")]);
  });

  it("loadNative must load the platform package's addon when ts/native has no build.json", () => {
    const { inputs, loaded, platformDir } = makeInputs({
      platform: "linux",
      arch: "x64",
      libc: "gnu",
      noDevBuild: true,
      platformPackage: { name: "@techycorp/nmax-linux-x64-gnu", build: { ...STAMP, platform: "linux-x64" } },
    });
    expect(loadNative(inputs).version()).toStrictEqual(STAMP);
    expect(loaded).toStrictEqual([join(platformDir, "nmax.linux-x64-gnu.node")]);
  });

  it("loadNative must refuse when neither ts/native nor the platform package has the addon, naming the package and --omit=optional", () => {
    const { inputs, loaded } = makeInputs({ noDevBuild: true });
    expect(() => loadNative(inputs)).toThrow(
      "@techycorp/nmax: can't find @techycorp/nmax-darwin-arm64, the package holding its native addon for darwin-arm64; " +
        "it is an optional dependency, so install without --omit=optional (or --no-optional); " +
        "in nmax's own repo, build ts/native with scripts/build-addon.mjs",
    );
    expect(loaded).toStrictEqual([]);
  });

  it("loadNative must refuse a platform package whose build.json records another platform, before loading the addon", () => {
    const { inputs, loaded } = makeInputs({
      noDevBuild: true,
      platformPackage: { name: "@techycorp/nmax-darwin-arm64", build: { ...STAMP, platform: "linux-x64" } },
    });
    expect(() => loadNative(inputs)).toThrow(
      "@techycorp/nmax: this package's native addon is built for linux-x64; this is darwin-arm64",
    );
    expect(loaded).toStrictEqual([]);
  });

  it("loadNative must refuse a platform package whose build.json records no platform, naming the file, before loading the addon", () => {
    const { inputs, loaded, platformDir } = makeInputs({
      noDevBuild: true,
      platformPackage: { name: "@techycorp/nmax-darwin-arm64" },
    });
    expect(() => loadNative(inputs)).toThrow(
      `@techycorp/nmax: ${join(platformDir, "build.json")} records no platform; reinstall the package`,
    );
    expect(loaded).toStrictEqual([]);
  });

  it("loadNative must refuse a platform package of another version than the package's, naming both, before loading the addon", () => {
    const { inputs, loaded } = makeInputs({
      noDevBuild: true,
      platformPackage: { name: "@techycorp/nmax-darwin-arm64", version: "0.0.9" },
    });
    expect(() => loadNative(inputs)).toThrow(
      "@techycorp/nmax: @techycorp/nmax-darwin-arm64 is version 0.0.9, but the package is 0.1.0; reinstall the package",
    );
    expect(loaded).toStrictEqual([]);
  });
});

describe("resolveInstalled", () => {
  it("resolveInstalled must give an installed package's directory, the one holding its package.json", () => {
    const dir = resolveInstalled("vitest");
    expect(dir).toBeDefined();
    expect(JSON.parse(readFileSync(join(dir ?? "", "package.json"), "utf8")).name).toBe("vitest");
  });

  it("resolveInstalled must give undefined for a package that isn't installed", () => {
    expect(resolveInstalled("@techycorp/nmax-no-such-platform")).toBeUndefined();
  });

  it("resolveInstalledWith must rethrow a resolution error other than not-found", () => {
    const resolve = (): string => {
      throw Object.assign(new Error("package.json isn't exported"), { code: "ERR_PACKAGE_PATH_NOT_EXPORTED" });
    };
    expect(() => resolveInstalledWith(resolve)("@techycorp/nmax-darwin-arm64")).toThrow("package.json isn't exported");
  });
});
