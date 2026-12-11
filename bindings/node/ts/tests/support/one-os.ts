// The tests that apply to one OS only, left out on the other by design (the
// archive's linux-gate plan, "The Linux CI gate"), each with its reason. A
// test file filters its cases through `appliesOn`; one-os.test.ts holds the
// list's count, so a case can't leave a platform without a line here.

export type OneOs = { readonly file: string; readonly test: string; readonly os: NodeJS.Platform; readonly reason: string };

export const ONE_OS: readonly OneOs[] = [
  { file: "ts/tests/trusted/loader-frames.claim.test.ts", test: "caseVariant", os: "darwin", reason: "needs a case-insensitive file system: the fixture imports ./B.test.js, and only b.test.js exists" },
  {
    file: "ts/tests/integration/registration.test.ts",
    test: "a case-variant self-import called from a third file",
    os: "darwin",
    reason: "needs a case-insensitive file system: the fixture imports ./B.test.js, and only b.test.js exists",
  },
];

/** Whether `file`'s case `test` runs on `platform`: true unless the list keeps it to another OS. */
export const appliesOn = (list: readonly OneOs[], file: string, test: string, platform: string): boolean =>
  !list.some((e) => e.file === file && e.test === test && e.os !== platform);
