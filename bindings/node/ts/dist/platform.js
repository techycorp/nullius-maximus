// The platforms nmax builds a native addon for, and each one's file names
// (the archive's linux-gate plan, F2; Q119 a). The loader, the test
// addon's loader and scripts/build-addon.mjs all pick through `targetFor`.
// A row with no libc matches any; the names are chosen to match napi-rs's naming.
const ROWS = [
    { platform: "darwin", arch: "arm64", libc: undefined, library: "libnmax_node.dylib" },
    { platform: "linux", arch: "arm64", libc: "gnu", library: "libnmax_node.so" },
    { platform: "linux", arch: "x64", libc: "gnu", library: "libnmax_node.so" },
];
const keyOf = (row) => `${row.platform}-${row.arch}${row.libc === undefined ? "" : `-${row.libc}`}`;
const matches = (row, here) => row.platform === here.platform && row.arch === here.arch && (row.libc === undefined || row.libc === here.libc);
const targetOf = (row) => {
    const key = keyOf(row);
    return { key, record: `${row.platform}-${row.arch}`, addon: `nmax.${key}.node`, testAddon: `nmax-test.${key}.node`, library: row.library };
};
const listed = (keys) => `${keys.slice(0, -1).join(", ")} and ${keys.at(-1) ?? ""}`;
const named = (here) => {
    const base = `${here.platform}-${here.arch}`;
    if (here.libc !== undefined)
        return `${base}-${here.libc}`;
    return here.platform === "linux" ? `${base} with an unknown libc` : base;
};
const refusal = (here) => `@techycorp/nmax builds native addons for ${listed(ROWS.map(keyOf))} only; this is ${named(here)}`;
/** Every platform nmax builds for, in key order. */
export const TARGETS = ROWS.map(targetOf);
/** The target nmax builds for `here`, or the refusal naming it. */
export const targetFor = (here) => {
    const row = ROWS.find((r) => matches(r, here));
    return row === undefined ? { ok: false, message: refusal(here) } : { ok: true, value: targetOf(row) };
};
/** Linux's libc from Node's diagnostic report: glibc when its header names a glibc runtime. */
export const libcFrom = (report) => {
    const header = typeof report === "object" && report !== null ? report.header : undefined;
    const glibc = typeof header === "object" && header !== null ? header.glibcVersionRuntime : undefined;
    return typeof glibc === "string" && glibc !== "" ? "gnu" : undefined;
};
/** Where the code runs, with `report` asked for the libc on Linux only. */
export const hereFrom = (inputs) => ({
    platform: inputs.platform,
    arch: inputs.arch,
    libc: inputs.platform === "linux" ? libcFrom(inputs.report()) : undefined,
});
/**
 * `reporter`'s report, without the network section (no DNS lookups), its
 * setting restored after: the consumer's own reports keep theirs.
 */
export const reportWithoutNetwork = (reporter) => {
    const before = reporter.excludeNetwork;
    reporter.excludeNetwork = true;
    try {
        return reporter.getReport();
    }
    finally {
        reporter.excludeNetwork = before;
    }
};
// @types/node doesn't declare excludeNetwork (Node 22.13+), hence the cast.
const nodeReport = () => reportWithoutNetwork(process.report);
/** Where this process runs. */
export const hereNow = () => hereFrom({ platform: process.platform, arch: process.arch, report: nodeReport });
