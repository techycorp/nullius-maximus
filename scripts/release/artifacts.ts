// The release's artifacts as scripts/release/artifact-check and
// scripts/release/verify-served read them (P2's plan, 2.8): release/expected.txt's
// entries, each artifact unpacked to its members (paths from the package's
// root), and what each must match in the repo: its committed file list, the
// committed LICENSE and notices it copies, its native libraries, and where
// it records its version and commit.

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { gunzip, type Member, untar, unzip } from "./archive.ts";

export const ROOT = resolve(import.meta.dir, "../..");

/** A value, or the reason there is none. */
export type Outcome<T> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: string };
export const ok = <T>(value: T): Outcome<T> => ({ ok: true, value });
export const fail = <T>(error: string): Outcome<T> => ({ ok: false, error });
export const andThen = <T, U>(outcome: Outcome<T>, next: (value: T) => Outcome<U>): Outcome<U> =>
  outcome.ok ? next(outcome.value) : outcome;
export const attempt = <T>(run: () => T, context: string): Outcome<T> => {
  try {
    return ok(run());
  } catch (e) {
    return fail(`${context}: ${(e as Error).message}`);
  }
};

export type Registry = "crates" | "npm" | "pypi" | "rubygems";
const REGISTRIES: readonly Registry[] = ["crates", "npm", "pypi", "rubygems"];
const isRegistry = (name: string): name is Registry => (REGISTRIES as readonly string[]).includes(name);

/** One line of release/expected.txt, with the file name the release gives its artifact. */
export type Entry = {
  readonly registry: Registry;
  readonly name: string;
  readonly version: string;
  readonly key: string | null;
  readonly file: string;
};

const fileName = (registry: Registry, name: string, version: string, key: string | null): Outcome<string> => {
  switch (registry) {
    case "crates":
      return key === null ? ok(`${name}-${version}.crate`) : fail(`crates ${name} takes no key`);
    case "npm":
      return key === null ? ok(`${name.replace(/^@/, "").replace("/", "-")}-${version}.tgz`) : fail(`npm ${name} takes no key`);
    case "pypi":
      return key === null ? fail(`pypi ${name} needs a file name`) : ok(key);
    case "rubygems":
      if (key === null) return fail(`rubygems ${name} needs a platform`);
      return ok(key === "ruby" ? `${name}-${version}.gem` : `${name}-${version}-${key}.gem`);
    default: {
      const exhaustive: never = registry;
      return exhaustive;
    }
  }
};

const entryOf = (line: string): Outcome<Entry> => {
  const [registry, name, version, key, ...rest] = line.split(/\s+/);
  if (!registry || !name || !version || rest.length > 0) return fail(`expected.txt: bad line "${line}"`);
  if (!isRegistry(registry)) return fail(`expected.txt: unknown registry ${registry}`);
  const file = fileName(registry, name, version, key ?? null);
  return file.ok ? ok({ registry, name, version, key: key ?? null, file: file.value }) : fail(`expected.txt: ${file.error}`);
};

export const significantLines = (text: string): readonly string[] =>
  text
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l !== "" && !l.startsWith("#"));

/** expected.txt's entries for `version`. */
export const expectedEntries = (text: string, version: string): Outcome<readonly Entry[]> => {
  const parsed = significantLines(text.replaceAll("{version}", version)).map(entryOf);
  const bad = parsed.find((p) => !p.ok);
  if (bad && !bad.ok) return fail(bad.error);
  const entries = parsed.flatMap((p) => (p.ok ? [p.value] : []));
  return entries.length === 0 ? fail("expected.txt lists nothing") : ok(entries);
};

const repoBytes = (rel: string): Uint8Array => readFileSync(join(ROOT, rel));
const repoText = (rel: string): string => readFileSync(join(ROOT, rel), "utf8");
const text = (bytes: Uint8Array): string => Buffer.from(bytes).toString("utf8");

export const sha256 = (bytes: Uint8Array): string => createHash("sha256").update(bytes).digest("hex");
export const integrity = (bytes: Uint8Array): string => `sha512-${createHash("sha512").update(bytes).digest("base64")}`;
const sameBytes = (a: Uint8Array, b: Uint8Array): boolean => Buffer.from(a).equals(Buffer.from(b));

/** An artifact's members, paths from the package's root, a gem's gemspec, and
 * what else is scanned for build paths (a gem's metadata.gz, decompressed). */
export type Unpacked = { readonly members: readonly Member[]; readonly gemspec: unknown; readonly scanned: readonly Member[] };

const member = (members: readonly Member[], path: string): Member | undefined => members.find((m) => m.path === path);

// Members are written under a scratch directory for the path scan and the
// native checks, so a path leaving its archive is refused.
const unsafePath = (path: string): boolean => path.startsWith("/") || path.split("/").includes("..");

const underPrefix = (members: readonly Member[], prefix: string): readonly Member[] => {
  const outside = members.find((m) => !m.path.startsWith(prefix));
  if (outside) throw new Error(`${outside.path} is outside ${prefix}`);
  return members.map((m) => ({ path: m.path.slice(prefix.length), bytes: m.bytes }));
};

const GEM_OUTER = ["metadata.gz", "data.tar.gz", "checksums.yaml.gz"];

const outerMember = (outer: readonly Member[], path: string): Member => {
  const found = member(outer, path);
  if (!found) throw new Error(`not a gem: it holds no ${path}`);
  return found;
};

const unpackGem = (bytes: Uint8Array): Unpacked => {
  const outer = untar(bytes);
  const odd = outer.find((m) => !GEM_OUTER.includes(m.path));
  if (odd) throw new Error(`the gem holds ${odd.path}, besides metadata.gz, data.tar.gz and checksums.yaml.gz`);
  const metadata = gunzip(outerMember(outer, "metadata.gz").bytes);
  return {
    members: untar(gunzip(outerMember(outer, "data.tar.gz").bytes)),
    gemspec: Bun.YAML.parse(text(metadata)),
    scanned: [{ path: "metadata.gz", bytes: metadata }],
  };
};

const unpackEntry = (entry: Entry, bytes: Uint8Array): Unpacked => {
  switch (entry.registry) {
    case "crates":
      return { members: underPrefix(untar(gunzip(bytes)), `${entry.name}-${entry.version}/`), gemspec: null, scanned: [] };
    case "npm":
      return { members: underPrefix(untar(gunzip(bytes)), "package/"), gemspec: null, scanned: [] };
    case "pypi":
      return { members: unzip(bytes), gemspec: null, scanned: [] };
    case "rubygems":
      return unpackGem(bytes);
    default: {
      const exhaustive: never = entry.registry;
      return exhaustive;
    }
  }
};

const safe = (unpacked: Unpacked): Unpacked => {
  const bad = unpacked.members.find((m) => unsafePath(m.path));
  if (bad) throw new Error(`member ${bad.path} leaves the archive`);
  return unpacked;
};

/** The artifact `bytes` of `entry`, unpacked, or why it can't be read. */
export const unpack = (entry: Entry, bytes: Uint8Array): Outcome<Unpacked> =>
  attempt(() => safe(unpackEntry(entry, bytes)), `${entry.file}: can't be unpacked`);

/** A native library and its scripts/native_check.rb spec, without the path. */
export type Native = { readonly member: string; readonly spec: string };

export type Floors = { readonly node: string; readonly wheel: string; readonly gem: string; readonly minos: string };

/** What an artifact must match in the repo. */
export type Reference = {
  readonly list: readonly string[];
  readonly copies: readonly (readonly [member: string, committed: string])[];
  readonly natives: readonly Native[];
};

const NODE_RECORD: Readonly<Record<string, string>> = {
  "darwin-arm64": "darwin-arm64",
  "linux-arm64-gnu": "linux-arm64",
  "linux-x64-gnu": "linux-x64",
};
const PLATFORM_PACKAGES = Object.keys(NODE_RECORD).map((key) => `@techycorp/nmax-${key}`);
const NODE_MACHINE: Readonly<Record<string, string>> = { "linux-arm64-gnu": "aarch64", "linux-x64-gnu": "x86_64" };
const GEM_MACHINE: Readonly<Record<string, string>> = { "aarch64-linux": "aarch64", "x86_64-linux": "x86_64" };
const LICENSES = ["LICENSE", "THIRD-PARTY-NOTICES"] as const;

const copiesFrom = (memberDir: string, committedDir: string): Reference["copies"] =>
  LICENSES.map((f) => [`${memberDir}${f}`, `${committedDir}${f}`] as const);

// Every macOS artifact is for darwin-arm64.
const nativeSpec = (machine: string | undefined, floor: string, minos: string): string =>
  machine === undefined ? `macho:arm64:${minos}` : `elf:${machine}:${floor}`;

const platformKey = (entry: Entry): string | undefined => entry.name.match(/^@techycorp\/nmax-(.+)$/)?.[1];

const wheelPlatform = (entry: Entry): string =>
  entry.file.replace(`nmax-${entry.version}-cp310-abi3-`, "").replace(/\.whl$/, "");

const wheelMachine = (platform: string): string | undefined =>
  platform.startsWith("macosx") ? undefined : platform.endsWith("aarch64") ? "aarch64" : "x86_64";

const minors = (): readonly string[] =>
  significantLines(repoText("bindings/ruby/ruby-abis.txt")).map((v) => v.split(".").slice(0, 2).join("."));

const gemList = (key: string): readonly string[] => {
  const bundle = key === "arm64-darwin" ? "nmax.bundle" : "nmax.so";
  const list = key === "ruby" ? "bindings/ruby/gem-files-fallback.txt" : "bindings/ruby/gem-files.txt";
  return significantLines(repoText(list)).flatMap((line) =>
    line.includes("{abi}") ? minors().map((m) => line.replace("{abi}", m).replace("{bundle}", bundle)) : [line],
  );
};

const crateReference = (entry: Entry): Reference => {
  const dir = entry.name === "nullius-maximus" ? "" : `crates/${entry.name}/`;
  return { list: significantLines(repoText(`${dir}package-files.txt`)), copies: copiesFrom("", dir), natives: [] };
};

const npmReference = (entry: Entry, floors: Floors): Reference => {
  const key = platformKey(entry);
  if (key === undefined) {
    return {
      list: significantLines(repoText("bindings/node/ts/package-files.txt")),
      copies: copiesFrom("", "bindings/node/"),
      natives: [],
    };
  }
  const committed = JSON.parse(repoText(`bindings/node/npm/${key}/package.json`)) as { readonly files: readonly string[] };
  return {
    list: [...committed.files, "package.json"],
    copies: copiesFrom("", `bindings/node/npm/${key}/`),
    natives: [{ member: `nmax.${key}.node`, spec: nativeSpec(NODE_MACHINE[key], floors.node, floors.minos) }],
  };
};

const wheelReference = (entry: Entry, floors: Floors): Reference => ({
  list: significantLines(repoText("bindings/python/wheel-files.txt").replaceAll("{version}", entry.version)),
  copies: copiesFrom(`nmax-${entry.version}.dist-info/licenses/`, "bindings/python/"),
  natives: [{ member: "nmax/_core.abi3.so", spec: nativeSpec(wheelMachine(wheelPlatform(entry)), floors.wheel, floors.minos) }],
});

const gemReference = (entry: Entry, floors: Floors): Reference => {
  const key = entry.key ?? "";
  const list = gemList(key);
  const spec = nativeSpec(GEM_MACHINE[key], floors.gem, floors.minos);
  const bundles = key === "ruby" ? [] : list.filter((p) => /^lib\/nmax\/\d+\.\d+\//.test(p));
  return { list, copies: copiesFrom("", "bindings/ruby/"), natives: bundles.map((m) => ({ member: m, spec })) };
};

export const referenceOf = (entry: Entry, floors: Floors): Reference => {
  switch (entry.registry) {
    case "crates":
      return crateReference(entry);
    case "npm":
      return npmReference(entry, floors);
    case "pypi":
      return wheelReference(entry, floors);
    case "rubygems":
      return gemReference(entry, floors);
    default: {
      const exhaustive: never = entry.registry;
      return exhaustive;
    }
  }
};

const listProblems = (entry: Entry, members: readonly Member[], list: readonly string[]): readonly string[] => {
  const shipped = new Set(members.map((m) => m.path));
  const listed = new Set(list);
  return [
    ...[...shipped].filter((p) => !listed.has(p)).map((p) => `${entry.file}: ships ${p}, which its list doesn't name`),
    ...[...listed].filter((p) => !shipped.has(p)).map((p) => `${entry.file}: its list names ${p}, which doesn't ship`),
  ];
};

const copyProblems = (entry: Entry, members: readonly Member[], copies: Reference["copies"]): readonly string[] =>
  copies.flatMap(([path, committed]) => {
    const found = member(members, path);
    if (!found) return [`${entry.file}: ships no ${path}, the copy of ${committed}`];
    return sameBytes(found.bytes, repoBytes(committed)) ? [] : [`${entry.file}: ${path} differs from ${committed}`];
  });

type Json = Readonly<Record<string, unknown>>;

const jsonMember = (members: readonly Member[], path: string): Json | undefined => {
  const found = member(members, path);
  const parsed = found ? attempt((): unknown => JSON.parse(text(found.bytes)), path) : fail<unknown>("absent");
  return parsed.ok && typeof parsed.value === "object" && parsed.value !== null ? (parsed.value as Json) : undefined;
};

const recorded = (entry: Entry, where: string, field: string, got: unknown, want: unknown): readonly string[] =>
  got === want ? [] : [`${entry.file}: ${where} records ${field} ${got === undefined ? "none" : String(got)}, not ${String(want)}`];

/** Whether `bytes` hold `commit` not followed by `-dirty`, the mark the
 * addon and gem builds add for a dirty tree (scripts/build-addon.mjs,
 * bindings/ruby/scripts/build-gem.rb). The wheel build adds no mark: its
 * release jobs fail on a dirty tree instead. Any other byte may follow: the
 * darwin wheel of dry run 3 (run 49044963170) held `<commit>features`. */
const holdsCommit = (bytes: Uint8Array, commit: string): boolean =>
  new RegExp(`${commit}(?!-dirty)`).test(Buffer.from(bytes).toString("latin1"));

const header = (members: readonly Member[], path: string, name: string): string | undefined => {
  const found = member(members, path);
  return found ? text(found.bytes).match(new RegExp(`^${name}: (.*)$`, "m"))?.[1]?.trim() : undefined;
};

type CargoToml = { readonly package?: { readonly version?: unknown } };

const cargoVersion = (members: readonly Member[]): unknown => {
  const manifest = member(members, "Cargo.toml");
  const parsed = manifest ? attempt(() => Bun.TOML.parse(text(manifest.bytes)) as CargoToml, "Cargo.toml") : fail<CargoToml>("absent");
  return parsed.ok ? parsed.value.package?.version : undefined;
};

const isObject = (value: unknown): value is Json => typeof value === "object" && value !== null && !Array.isArray(value);

/** The main package's optionalDependencies: exactly the platform packages, each at `version`. */
const optionalProblems = (entry: Entry, optional: unknown, version: string): readonly string[] => {
  if (optional === undefined) return pinProblems(entry, {}, version);
  return isObject(optional) ? pinProblems(entry, optional, version) : [`${entry.file}: package.json's optionalDependencies is no object`];
};

const pinProblems = (entry: Entry, pins: Json, version: string): readonly string[] => [
  ...PLATFORM_PACKAGES.flatMap((name) => {
    if (!(name in pins)) return [`${entry.file}: optionalDependencies lacks ${name}`];
    return pins[name] === version ? [] : [`${entry.file}: optionalDependencies pins ${name} at ${String(pins[name])}, not ${version}`];
  }),
  ...Object.keys(pins)
    .filter((name) => !PLATFORM_PACKAGES.includes(name))
    .map((name) => `${entry.file}: optionalDependencies pins ${name}, which is no platform package`),
];

const crateProvenance = (entry: Entry, members: readonly Member[], version: string, commit: string): readonly string[] => {
  const git = (jsonMember(members, ".cargo_vcs_info.json")?.git ?? {}) as Json;
  return [
    ...recorded(entry, "Cargo.toml", "version", cargoVersion(members), version),
    ...recorded(entry, ".cargo_vcs_info.json", "commit", git.sha1, commit),
    ...(git.dirty === true ? [`${entry.file}: .cargo_vcs_info.json records a dirty tree`] : []),
  ];
};

const npmProvenance = (entry: Entry, members: readonly Member[], version: string, commit: string): readonly string[] => {
  const pkg = jsonMember(members, "package.json");
  const key = platformKey(entry);
  const pkgVersion = recorded(entry, "package.json", "version", pkg?.version, version);
  if (key === undefined) return [...pkgVersion, ...optionalProblems(entry, pkg?.optionalDependencies, version)];
  const build = jsonMember(members, "build.json");
  return [
    ...pkgVersion,
    ...recorded(entry, "build.json", "version", build?.version, version),
    ...recorded(entry, "build.json", "commit", build?.commit, commit),
    ...recorded(entry, "build.json", "platform", build?.platform, NODE_RECORD[key]),
  ];
};

const wheelProvenance = (entry: Entry, members: readonly Member[], version: string, commit: string): readonly string[] => {
  const tag = `cp310-abi3-${wheelPlatform(entry)}`;
  const info = `nmax-${entry.version}.dist-info`;
  const found = header(members, `${info}/WHEEL`, "Tag");
  const core = member(members, "nmax/_core.abi3.so");
  return [
    ...recorded(entry, "METADATA", "version", header(members, `${info}/METADATA`, "Version"), version),
    ...(found === tag ? [] : [`${entry.file}: WHEEL's tag is ${found ?? "missing"}, not ${tag}`]),
    ...(core && !holdsCommit(core.bytes, commit) ? [`${entry.file}: nmax/_core.abi3.so doesn't hold the commit ${commit}`] : []),
  ];
};

type Gemspec = { readonly version?: { readonly version?: unknown }; readonly platform?: unknown };

const gemProvenance = (entry: Entry, art: Unpacked, version: string, commit: string): readonly string[] => {
  const spec = (art.gemspec ?? {}) as Gemspec;
  const build = jsonMember(art.members, "lib/nmax/build.json");
  const platform = spec.platform === undefined ? undefined : String(spec.platform);
  const where = "lib/nmax/build.json";
  return [
    ...recorded(entry, "the gemspec", "version", spec.version?.version, version),
    ...(platform === entry.key ? [] : [`${entry.file}: its gemspec's platform is ${platform}, not ${entry.key}`]),
    ...recorded(entry, where, "version", build?.version, version),
    ...(entry.key === "ruby"
      ? recorded(entry, where, "platform", build?.platform, null)
      : [...recorded(entry, where, "commit", build?.commit, commit), ...recorded(entry, where, "platform", build?.platform, entry.key)]),
  ];
};

type GemDependency = {
  readonly name?: unknown;
  readonly type?: unknown;
  readonly requirement?: { readonly requirements?: unknown };
};

const RSPEC_CORE_SOURCE = "bindings/ruby/lib/nmax/version.rb";

/** Nmax::RSPEC_CORE, the range nmax.gemspec declares rspec-core in: [">= 3.13", "< 4"]. */
const rspecCoreRange = (): readonly string[] => {
  const list = repoText(RSPEC_CORE_SOURCE).match(/RSPEC_CORE = \[([^\]]*)\]/)?.[1] ?? "";
  return [...list.matchAll(/"([^"]*)"/g)].map((m) => m[1] ?? "");
};

/** One requirement from the gemspec's YAML, `[">=", {version: "3.13"}]`, as RubyGems prints it. */
const requirementPart = (part: unknown): string =>
  Array.isArray(part) ? `${String(part[0])} ${String((part[1] as { readonly version?: unknown } | null)?.version)}` : String(part);

const requirementParts = (dep: GemDependency): readonly string[] =>
  Array.isArray(dep.requirement?.requirements) ? dep.requirement.requirements.map(requirementPart) : [];

const sameParts = (a: readonly string[], b: readonly string[]): boolean =>
  [...a].sort().join(", ") === [...b].sort().join(", ");

const runtimeDependencies = (gemspec: unknown): readonly GemDependency[] => {
  const listed = isObject(gemspec) && Array.isArray(gemspec.dependencies) ? (gemspec.dependencies as readonly GemDependency[]) : [];
  return listed.filter((d) => d.type !== ":development");
};

const rspecCoreProblems = (entry: Entry, core: GemDependency | undefined, want: readonly string[]): readonly string[] => {
  const range = want.join(", ");
  if (core === undefined) return [`${entry.file}: its gemspec declares no runtime dependency on rspec-core (${range})`];
  const got = requirementParts(core);
  return sameParts(got, want) ? [] : [`${entry.file}: its gemspec declares rspec-core ${got.join(", ")}, not ${range}`];
};

/** A gem's runtime dependencies: exactly rspec-core, in Nmax::RSPEC_CORE's range, as nmax/rspec requires it. */
const gemDependencyProblems = (entry: Entry, gemspec: unknown): readonly string[] => {
  const want = rspecCoreRange();
  if (want.length === 0) return [`${RSPEC_CORE_SOURCE} names no RSPEC_CORE range`];
  const runtime = runtimeDependencies(gemspec);
  return [
    ...rspecCoreProblems(entry, runtime.find((d) => d.name === "rspec-core"), want),
    ...runtime
      .filter((d) => d.name !== "rspec-core")
      .map((d) => `${entry.file}: its gemspec declares the runtime dependency ${String(d.name)}, which nmax doesn't`),
  ];
};

/** Where `entry` records its version and commit, each checked against the release's. */
const provenanceProblems = (entry: Entry, art: Unpacked, version: string, commit: string): readonly string[] => {
  switch (entry.registry) {
    case "crates":
      return crateProvenance(entry, art.members, version, commit);
    case "npm":
      return npmProvenance(entry, art.members, version, commit);
    case "pypi":
      return wheelProvenance(entry, art.members, version, commit);
    case "rubygems":
      return gemProvenance(entry, art, version, commit);
    default: {
      const exhaustive: never = entry.registry;
      return exhaustive;
    }
  }
};

/** Everything about one artifact but its paths and native libraries, which need tools. */
export const artifactProblems = (entry: Entry, art: Unpacked, ref: Reference, version: string, commit: string): readonly string[] => [
  ...listProblems(entry, art.members, ref.list),
  ...copyProblems(entry, art.members, ref.copies),
  ...provenanceProblems(entry, art, version, commit),
  ...(entry.registry === "rubygems" ? gemDependencyProblems(entry, art.gemspec) : []),
];

/** How a served artifact shows which commit it was built from. */
export type Provenance =
  | { readonly kind: "commit"; readonly commit: string | undefined }
  | { readonly kind: "holds"; readonly holds: boolean }
  | { readonly kind: "contents" }
  | { readonly kind: "crate" };

/** A crate records its commit in .cargo_vcs_info.json, and verify-served compares every crate's
 * other contents whatever its pre-state; the npm main package and the fallback gem record no
 * commit, so their contents are compared. */
export const provenance = (entry: Entry, art: Unpacked, commit: string): Provenance => {
  switch (entry.registry) {
    case "crates":
      return { kind: "crate" };
    case "npm":
      return platformKey(entry) === undefined
        ? { kind: "contents" }
        : { kind: "commit", commit: jsonMember(art.members, "build.json")?.commit as string | undefined };
    case "pypi": {
      const core = member(art.members, "nmax/_core.abi3.so");
      return { kind: "holds", holds: core !== undefined && holdsCommit(core.bytes, commit) };
    }
    case "rubygems":
      return entry.key === "ruby"
        ? { kind: "contents" }
        : { kind: "commit", commit: jsonMember(art.members, "lib/nmax/build.json")?.commit as string | undefined };
    default: {
      const exhaustive: never = entry.registry;
      return exhaustive;
    }
  }
};

/** Each member path, outside `ignore`, whose bytes differ between `a` and `b` or that only one holds. */
export const differingMembers = (a: readonly Member[], b: readonly Member[], ignore: readonly string[]): readonly string[] =>
  [...new Set([...a, ...b].map((m) => m.path))]
    .filter((p) => !ignore.includes(p))
    .sort()
    .filter((p) => {
      const x = member(a, p);
      const y = member(b, p);
      return !x || !y || !sameBytes(x.bytes, y.bytes);
    });
