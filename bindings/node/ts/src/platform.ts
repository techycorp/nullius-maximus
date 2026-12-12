// The platforms nmax builds a native addon for, and each one's file names
// (the archive's linux-gate plan, F2; Q119 a). The loader, the test
// addon's loader and scripts/build-addon.mjs all pick through `targetFor`.

/** The C library on Linux: glibc (`gnu`) or musl. */
export type Libc = "gnu" | "musl";

/** Where the code runs: `process.platform`, `process.arch` and, on Linux, the libc. */
export type Here = { readonly platform: string; readonly arch: string; readonly libc?: Libc | undefined };

/** A platform nmax builds for, and its files. */
export type Target = {
  /** The platform's key in the addon's name, chosen to match napi-rs's naming. */
  readonly key: string;
  /** `<platform>-<arch>`, which build.json's `platform` records. */
  readonly record: string;
  /** The shipped addon's file name in ts/native. */
  readonly addon: string;
  /** The test addon's file name in ts/native. */
  readonly testAddon: string;
  /** The library cargo builds for bindings/node, in target/remapped/release (scripts/build-addon.mjs). */
  readonly library: string;
};

export type Picked = { readonly ok: true; readonly value: Target } | { readonly ok: false; readonly message: string };

type Row = { readonly platform: string; readonly arch: string; readonly libc: Libc | undefined; readonly library: string };

// A row with no libc matches any; the names are chosen to match napi-rs's naming.
const ROWS: readonly Row[] = [
  { platform: "darwin", arch: "arm64", libc: undefined, library: "libnmax_node.dylib" },
  { platform: "linux", arch: "arm64", libc: "gnu", library: "libnmax_node.so" },
  { platform: "linux", arch: "x64", libc: "gnu", library: "libnmax_node.so" },
];

const keyOf = (row: Row): string => `${row.platform}-${row.arch}${row.libc === undefined ? "" : `-${row.libc}`}`;

const matches = (row: Row, here: Here): boolean =>
  row.platform === here.platform && row.arch === here.arch && (row.libc === undefined || row.libc === here.libc);

const targetOf = (row: Row): Target => {
  const key = keyOf(row);
  return { key, record: `${row.platform}-${row.arch}`, addon: `nmax.${key}.node`, testAddon: `nmax-test.${key}.node`, library: row.library };
};

const listed = (keys: readonly string[]): string => `${keys.slice(0, -1).join(", ")} and ${keys.at(-1) ?? ""}`;

const named = (here: Here): string => {
  const base = `${here.platform}-${here.arch}`;
  if (here.libc !== undefined) return `${base}-${here.libc}`;
  return here.platform === "linux" ? `${base} with an unknown libc` : base;
};

const refusal = (here: Here): string =>
  `@techycorp/nmax builds native addons for ${listed(ROWS.map(keyOf))} only; this is ${named(here)}`;

/** Every platform nmax builds for, in key order. */
export const TARGETS: readonly Target[] = ROWS.map(targetOf);

/** The target nmax builds for `here`, or the refusal naming it. */
export const targetFor = (here: Here): Picked => {
  const row = ROWS.find((r) => matches(r, here));
  return row === undefined ? { ok: false, message: refusal(here) } : { ok: true, value: targetOf(row) };
};

/** Linux's libc from Node's diagnostic report: glibc when its header names a glibc runtime. */
export const libcFrom = (report: unknown): Libc | undefined => {
  const header: unknown = typeof report === "object" && report !== null ? (report as { header?: unknown }).header : undefined;
  const glibc: unknown = typeof header === "object" && header !== null ? (header as { glibcVersionRuntime?: unknown }).glibcVersionRuntime : undefined;
  return typeof glibc === "string" && glibc !== "" ? "gnu" : undefined;
};

/** Where the code runs, with `report` asked for the libc on Linux only. */
export const hereFrom = (inputs: { readonly platform: string; readonly arch: string; readonly report: () => unknown }): Here => ({
  platform: inputs.platform,
  arch: inputs.arch,
  libc: inputs.platform === "linux" ? libcFrom(inputs.report()) : undefined,
});

/** The part of `process.report` the libc read uses. */
export type Reporter = { excludeNetwork?: boolean; readonly getReport: () => unknown };

/**
 * `reporter`'s report, without the network section (no DNS lookups), its
 * setting restored after: the consumer's own reports keep theirs.
 */
export const reportWithoutNetwork = (reporter: Reporter): unknown => {
  const before = reporter.excludeNetwork;
  reporter.excludeNetwork = true;
  try {
    return reporter.getReport();
  } finally {
    reporter.excludeNetwork = before;
  }
};

// @types/node doesn't declare excludeNetwork (Node 22.13+), hence the cast.
const nodeReport = (): unknown => reportWithoutNetwork(process.report as Reporter);

/** Where this process runs. */
export const hereNow = (): Here => hereFrom({ platform: process.platform, arch: process.arch, report: nodeReport });
