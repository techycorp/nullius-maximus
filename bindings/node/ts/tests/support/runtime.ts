// The runtime the suite runs on: Node (`vitest run`) or Bun (`bun --bun
// vitest run --config vitest.bun.config.ts`, T11). Where Node and Bun
// differ in a text nmax passes through (an engine's error message, a
// frame's column, a frame a tail call drops), a test states both, each
// exactly. toolchain.test.ts checks this is the runtime the config names.

/** Whether the suite runs on Bun. */
export const BUN: boolean = process.versions["bun"] !== undefined;

/** The value for the runtime the suite runs on. */
export const onRuntime = <T>(values: { readonly node: T; readonly bun: T }): T => (BUN ? values.bun : values.node);
