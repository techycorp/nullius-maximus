#!/usr/bin/env node
// Builds the native addon the gate tests and `just publish` ships
// (the archive's ts-wrapper plan, writer's call 15): a release build
// of bindings/node's crate with the package's version and the source commit
// compiled in, copied to ts/native/nmax.<key>.node, and ts/native/build.json
// recording the same version and commit and the platform built for. Then the test addon,
// ts/native/nmax-test.<key>.node: the same build with the
// `local-network` feature (`sourceRealLocal`, for nmax's own tests against a
// local server). Never shipped: package.json's `files` doesn't list it, and
// .gitignore keeps it out of the repo. The platform's files come from
// ts/src/platform.ts's `targetFor`, through the committed ts/dist (this runs
// before tsc in the gate; ts-fresh-check keeps ts/dist current).
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { targetFor } from "../bindings/node/ts/dist/platform.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const pkg = join(root, "bindings", "node");
const picked = targetFor({ platform: process.platform, arch: process.arch });
if (!picked.ok) {
  console.error(`build-addon: ${picked.message}`);
  process.exit(1);
}
const target = picked.value;

const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim();
const version = JSON.parse(readFileSync(join(pkg, "package.json"), "utf8")).version;
const dirty = git("status", "--porcelain") !== "";
const commit = git("rev-parse", "HEAD") + (dirty ? "-dirty" : "");

const native = join(pkg, "ts", "native");
mkdirSync(native, { recursive: true });
// No test addon outlives a build that fails before replacing it.
rmSync(join(native, target.testAddon), { force: true });

/** Builds nmax-node (bindings/node) with `features` and copies the library to ts/native/`name`. */
const build = (features, name) => {
  execFileSync("cargo", ["build", "--release", "--locked", "-p", "nmax-node", ...features], {
    cwd: root,
    stdio: "inherit",
    env: { ...process.env, NMAX_PACKAGE_VERSION: version, NMAX_COMMIT: commit },
  });
  copyFileSync(join(root, "target", "release", target.library), join(native, name));
  console.error(`build-addon: ts/native/${name} ${version} ${commit}`);
};

build([], target.addon);
writeFileSync(join(native, "build.json"), `${JSON.stringify({ version, commit, platform: target.record }, null, 2)}\n`);
build(["--features", "local-network"], target.testAddon);
