// The native addon, loaded from ts/native (the archive's ts-wrapper plan,
// writer's call 15; the archive's linux-gate plan, F2). Before any file
// is touched: build.json's `platform` must be this one (a record without it is
// darwin-arm64's), then this must be a platform nmax builds for
// (platform.ts); build.json's version must match package.json's before the
// addon loads; the loaded addon's version() must match package.json's version
// (an addon from another release than the JS) and build.json's commit (an
// addon and build record from different builds).
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { targetFor } from "./platform.js";
const require = createRequire(import.meta.url);
/** What a build.json without `platform` was built for: every release before the field. */
const UNRECORDED = "darwin-arm64";
/** The darwin-arm64 addon, which addon.claim.test.ts loads; that claim's scope is darwin-arm64. */
export const ADDON_PATH = fileURLToPath(new URL("../native/nmax.darwin-arm64.node", import.meta.url));
/** Loads the addon at `path`, with no checks. */
export function loadAddon(path) {
    return require(path);
}
const cantRead = (path) => `@techycorp/nmax: can't read ${path}; reinstall the package`;
const isObject = (value) => typeof value === "object" && value !== null && !Array.isArray(value);
/** The JSON object at `path`; undefined when it can't be read, parsed, or isn't an object. */
const tryReadJson = (path) => {
    try {
        const value = JSON.parse(readFileSync(path, "utf8"));
        return isObject(value) ? value : undefined;
    }
    catch {
        return undefined;
    }
};
const readJson = (path) => {
    const json = tryReadJson(path);
    if (json === undefined)
        throw new Error(cantRead(path));
    return json;
};
const refuseOtherBuildPlatform = (recorded, platform, arch) => {
    const built = recorded === undefined ? UNRECORDED : String(recorded);
    const here = `${platform}-${arch}`;
    if (built !== here)
        throw new Error(`@techycorp/nmax: this package's native addon is built for ${built}; this is ${here}`);
};
const targetOrRefuse = (platform, arch, libc) => {
    const picked = targetFor({ platform, arch, libc });
    if (!picked.ok)
        throw new Error(picked.message);
    return picked.value;
};
const refuseOtherBuildVersion = (buildVersion, packageVersion) => {
    if (buildVersion !== packageVersion)
        throw new Error(`@techycorp/nmax: build.json records version ${String(buildVersion)}, but the package is ${String(packageVersion)}; reinstall the package`);
};
const refuseMismatch = (addon, packageVersion, buildCommit) => {
    if (addon.version !== packageVersion)
        throw new Error(`@techycorp/nmax: the native addon is version ${addon.version}, but the package is ${String(packageVersion)}; reinstall the package`);
    if (addon.commit !== buildCommit)
        throw new Error(`@techycorp/nmax: the native addon was built from ${addon.commit}, but build.json records ${String(buildCommit)}; reinstall the package`);
};
/**
 * Loads the shipped addon, refusing a build for another platform, a platform
 * nmax doesn't build for, or a mismatched build. A missing or unreadable
 * build.json skips the record check, and is refused after the platform's.
 */
export function loadNative(inputs) {
    const buildJson = join(inputs.nativeDir, "build.json");
    const record = tryReadJson(buildJson);
    if (record !== undefined)
        refuseOtherBuildPlatform(record.platform, inputs.platform, inputs.arch);
    const target = targetOrRefuse(inputs.platform, inputs.arch, inputs.libc);
    const packageVersion = readJson(inputs.packageJson).version;
    if (record === undefined)
        throw new Error(cantRead(buildJson));
    refuseOtherBuildVersion(record.version, packageVersion);
    const buildCommit = record.commit;
    const addon = inputs.load(join(inputs.nativeDir, target.addon));
    refuseMismatch(addon.version(), packageVersion, buildCommit);
    return addon;
}
const PRODUCTION = {
    platform: process.platform,
    arch: process.arch,
    nativeDir: fileURLToPath(new URL("../native", import.meta.url)),
    packageJson: fileURLToPath(new URL("../../package.json", import.meta.url)),
    load: loadAddon,
};
export const binding = loadNative(PRODUCTION);
