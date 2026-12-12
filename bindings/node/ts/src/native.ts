// The native addon (the archive's ts-wrapper plan, writer's call 15; the
// archive's linux-gate plan, F2; P2's plan, 2.3), from the first of:
//  1. ts/native, when its build.json exists: the repo's own build, which the
//     gate and nmax's tests use (the published package ships neither);
//  2. the installed platform package @techycorp/nmax-<key> (an optional
//     dependency per platform), at exactly the package's version;
//  3. otherwise a refusal naming that package.
// Before any file is touched: build.json's `platform` must be this one (a record without it is
// darwin-arm64's), then this must be a platform nmax builds for
// (platform.ts); build.json's version must match package.json's before the
// addon loads; the loaded addon's version() must match package.json's version
// (an addon from another release than the JS) and build.json's commit (an
// addon and build record from different builds).
import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import type * as Binding from "../native/binding.js";
import { type Libc, type Target, hereNow, targetFor } from "./platform.js";

export type { Binding };

const require = createRequire(import.meta.url);

/** What a build.json without `platform` was built for: every release before the field. */
const UNRECORDED = "darwin-arm64";

/** What the loader reads; parameters so the fast suite can inject them. */
export type LoadInputs = {
  readonly platform: string;
  readonly arch: string;
  /** Linux's libc; none refuses Linux. */
  readonly libc?: Libc | undefined;
  /** The repo's own build, used when its build.json exists. */
  readonly nativeDir: string;
  readonly packageJson: string;
  /** The directory of the installed package `name`; undefined when it isn't installed. */
  readonly resolvePlatform: (name: string) => string | undefined;
  readonly load: (path: string) => typeof Binding;
};

/**
 * The installed package `name`'s directory, by `resolve`; undefined when it
 * isn't installed. Any other resolution error is thrown, not taken for absence.
 */
export const resolveInstalledWith =
  (resolve: (id: string) => string) =>
  (name: string): string | undefined => {
    try {
      return dirname(resolve(`${name}/package.json`));
    } catch (error) {
      if ((error as { code?: unknown }).code === "MODULE_NOT_FOUND") return undefined;
      throw error;
    }
  };

/** The installed package `name`'s directory, by Node's resolution from this file. */
export const resolveInstalled = resolveInstalledWith((id) => require.resolve(id));

/** Loads the addon at `path`, with no checks. */
export function loadAddon(path: string): typeof Binding {
  return require(path) as typeof Binding;
}

type Json = Record<string, unknown>;

const cantRead = (path: string): string => `@techycorp/nmax: can't read ${path}; reinstall the package`;

const isObject = (value: unknown): value is Json => typeof value === "object" && value !== null && !Array.isArray(value);

/** The JSON object at `path`; undefined when it can't be read, parsed, or isn't an object. */
const tryReadJson = (path: string): Json | undefined => {
  try {
    const value: unknown = JSON.parse(readFileSync(path, "utf8"));
    return isObject(value) ? value : undefined;
  } catch {
    return undefined;
  }
};

const readJson = (path: string): Json => {
  const json = tryReadJson(path);
  if (json === undefined) throw new Error(cantRead(path));
  return json;
};

const refuseOtherBuildPlatform = (recorded: unknown, platform: string, arch: string): void => {
  const built = recorded === undefined ? UNRECORDED : String(recorded);
  const here = `${platform}-${arch}`;
  if (built !== here) throw new Error(`@techycorp/nmax: this package's native addon is built for ${built}; this is ${here}`);
};

const targetOrRefuse = (platform: string, arch: string, libc: Libc | undefined): Target => {
  const picked = targetFor({ platform, arch, libc });
  if (!picked.ok) throw new Error(picked.message);
  return picked.value;
};

const refuseOtherBuildVersion = (buildVersion: unknown, packageVersion: unknown): void => {
  if (buildVersion !== packageVersion)
    throw new Error(
      `@techycorp/nmax: build.json records version ${String(buildVersion)}, but the package is ${String(packageVersion)}; reinstall the package`,
    );
};

const refuseMismatch = (addon: Binding.Version, packageVersion: unknown, buildCommit: unknown): void => {
  if (addon.version !== packageVersion)
    throw new Error(
      `@techycorp/nmax: the native addon is version ${addon.version}, but the package is ${String(packageVersion)}; reinstall the package`,
    );
  if (addon.commit !== buildCommit)
    throw new Error(
      `@techycorp/nmax: the native addon was built from ${addon.commit}, but build.json records ${String(buildCommit)}; reinstall the package`,
    );
};

const platformPackage = (key: string): string => `@techycorp/nmax-${key}`;

const missingPlatformPackage = (key: string): string =>
  `@techycorp/nmax: can't find ${platformPackage(key)}, the package holding its native addon for ${key}; ` +
  "it is an optional dependency, so install without --omit=optional (or --no-optional); " +
  "in nmax's own repo, build ts/native with scripts/build-addon.mjs";

const refuseOtherPackageVersion = (name: string, version: unknown, packageVersion: unknown): void => {
  if (version !== packageVersion)
    throw new Error(
      `@techycorp/nmax: ${name} is version ${String(version)}, but the package is ${String(packageVersion)}; reinstall the package`,
    );
};

/**
 * The directory holding the addon and its build.json: ts/native when its
 * build.json exists, else the platform package's, which must be at
 * `packageVersion`.
 */
const addonDir = (inputs: LoadInputs, target: Target, packageVersion: unknown): string => {
  if (existsSync(join(inputs.nativeDir, "build.json"))) return inputs.nativeDir;
  const name = platformPackage(target.key);
  const dir = inputs.resolvePlatform(name);
  if (dir === undefined) throw new Error(missingPlatformPackage(target.key));
  refuseOtherPackageVersion(name, readJson(join(dir, "package.json")).version, packageVersion);
  return dir;
};

/**
 * Loads the addon, refusing a build for another platform, a platform nmax
 * doesn't build for, or a mismatched build. A missing or unreadable dev
 * build.json skips the record check, and the platform's is checked first.
 */
export function loadNative(inputs: LoadInputs): typeof Binding {
  const devRecord = tryReadJson(join(inputs.nativeDir, "build.json"));
  if (devRecord !== undefined) refuseOtherBuildPlatform(devRecord.platform, inputs.platform, inputs.arch);
  const target = targetOrRefuse(inputs.platform, inputs.arch, inputs.libc);
  const packageVersion = readJson(inputs.packageJson).version;
  const dir = addonDir(inputs, target, packageVersion);
  const buildJson = join(dir, "build.json");
  const record = tryReadJson(buildJson);
  if (record === undefined) throw new Error(cantRead(buildJson));
  // Only ts/native's build.json predates the platform record; a platform package's must name it.
  if (dir !== inputs.nativeDir && record.platform === undefined)
    throw new Error(`@techycorp/nmax: ${buildJson} records no platform; reinstall the package`);
  refuseOtherBuildPlatform(record.platform, inputs.platform, inputs.arch);
  refuseOtherBuildVersion(record.version, packageVersion);
  const addon = inputs.load(join(dir, target.addon));
  refuseMismatch(addon.version(), packageVersion, record.commit);
  return addon;
}

const PRODUCTION: LoadInputs = {
  ...hereNow(),
  nativeDir: fileURLToPath(new URL("../native", import.meta.url)),
  packageJson: fileURLToPath(new URL("../../package.json", import.meta.url)),
  resolvePlatform: resolveInstalled,
  load: loadAddon,
};

export const binding: typeof Binding = loadNative(PRODUCTION);
