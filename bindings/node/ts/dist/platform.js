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
/** The target nmax builds for `here`, or the refusal naming it. */
export const targetFor = (here) => {
    const row = ROWS.find((r) => matches(r, here));
    return row === undefined ? { ok: false, message: refusal(here) } : { ok: true, value: targetOf(row) };
};
