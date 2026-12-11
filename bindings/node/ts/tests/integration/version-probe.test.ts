// The version probe in TypeScript (Decision 43, Q83 a; the plan
// the archive's green-block-and-version-probe plan, V4), the
// counterpart of crates/nmax/tests/version_probe.rs through `runClaim`: the
// probe is called once per real tier on the value `real()` made, never on a
// perturbation's or in the fast tier, after an abort never, inside the try
// that disposes the real value; each red is compared with its whole text
// up to the block, header included; after a red check every planned run
// still runs. Reds were staged in ts/src/run-claim.ts (the plan's "As
// built: V4").
import { describe, expect, it } from "vitest";

import { type Claim, type Subject, type Version, claim, exact, standIn, perturbation, runClaim, subject } from "../../src/runner.js";

type Svc = { readonly id: number; readonly status: number } & Disposable;

let next = 1;

/** What a toy subject's factories, probe and disposes saw. */
type Log = { readonly real: number[]; readonly probed: number[]; readonly perturbed: number[]; readonly disposed: number[] };

const STATEMENT = "the status is 200";

/** A toy service subject about `toy:svc`, logging into the returned log. */
const makeSubject = (
  probe: ((v: Svc) => unknown) | undefined,
  { realFails = false, onReal = () => {} }: { realFails?: boolean; onReal?: () => void } = {},
) => {
  const log: Log = { real: [], probed: [], perturbed: [], disposed: [] };
  const svc = (status: number): Svc => {
    const id = next++;
    return { id, status, [Symbol.dispose]: () => log.disposed.push(id) };
  };
  const SVC: Subject<Svc> = subject<Svc>({
    about: "toy:svc",
    real: () => {
      if (realFails) throw new Error("no credentials");
      const s = svc(200);
      log.real.push(s.id);
      onReal();
      return s;
    },
    unreachable: () => svc(503),
    ...(probe === undefined
      ? {}
      : {
          versionProbe: (v: Svc) => {
            // Logged even for a value that isn't one (0), so a probe called without the real value shows.
            log.probed.push((v as Svc | undefined)?.id ?? 0);
            return probe(v) as string;
          },
        }),
  });
  return { SVC, log, svc };
};

/** A claim on a fresh toy subject: version `version`, its perturbation breaking it (`status_500`) or not (`same`). */
const makeClaim = (
  name: string,
  version: Version,
  probe: ((v: Svc) => unknown) | undefined,
  { same = false, realFails = false, onReal }: { same?: boolean; realFails?: boolean; onReal?: () => void } = {},
): { readonly c: Claim<Svc>; readonly log: Log } => {
  const { SVC, log, svc } = makeSubject(probe, { realFails, ...(onReal === undefined ? {} : { onReal }) });
  const ok = standIn(SVC, "ok", () => svc(200));
  const p = same
    ? perturbation(SVC, "same", (r) => {
        const s = svc(r.status);
        log.perturbed.push(s.id);
        return s;
      })
    : perturbation(SVC, "status_500", () => {
        const s = svc(500);
        log.perturbed.push(s.id);
        return s;
      });
  const c = claim(
    SVC,
    name,
    { statement: STATEMENT, scope: "a toy service in this test process", version, control: "none", faithful: [ok], failsIf: [p] },
    (v, t) => {
      t.asserting(() => expect(v.status).toBe(200));
    },
  );
  return { c, log };
};

const PIN = "=2.1.339";
const AT_LEAST = ">=2.1.339";

/** `version` as the header's field. */
const header = (version: string): string => `${STATEMENT}\n  scope: a toy service in this test process\n  version: ${version}`;

/** A red report's message before its block, a place in this file written `L:C`. */
const redText = (message: string | undefined, name: string): string =>
  (message ?? "").split(`\nnmax: ${name}: runs`)[0]?.replace(/version-probe\.test\.ts:\d+:\d+/g, "version-probe.test.ts:L:C") ?? "";

const OUTSIDE = (answer: string, declared: string) =>
  `the version check failed:\n  toy:svc is ${answer}, the claim says ${declared}: read the changelog, then update the claim's version`;

describe("the version check's outcome", () => {
  it.each([
    { name: "pin_met", version: PIN, answer: "2.1.339.4", note: "toy:svc is 2.1.339.4; the claim says =2.1.339" },
    { name: "at_least_met", version: AT_LEAST, answer: "2.1.340", note: "toy:svc is 2.1.340; the claim says >=2.1.339" },
    {
      name: "exact_met",
      version: exact("sha256:a", "sha256:b"),
      answer: "sha256:b",
      note: 'toy:svc is "sha256:b"; the claim says exact("sha256:a", "sha256:b")',
    },
    { name: "any_met", version: "any", answer: "whatever", note: 'toy:svc is "whatever"; the claim says any' },
  ])("$name must be green with the version found in its note", async ({ name, version, answer, note }) => {
    const { c, log } = makeClaim(name, version, () => answer);
    const r = await runClaim(c, "real");
    expect(r.green).toBe(true);
    expect(r.versionNote).toBe(`nmax: ${name}: version: ${note}`);
    expect(log.probed).toHaveLength(1);
  });

  it("an answer outside a range or every exact value must be red with the annotated header", async () => {
    const pin = await runClaim(makeClaim("pin_outside", PIN, () => "2.1.340").c, "real");
    expect(pin.green).toBe(false);
    expect(redText(pin.message, "pin_outside")).toBe(`${header("=2.1.339 (toy:svc is 2.1.340)")}\n${OUTSIDE("2.1.340", "=2.1.339")}`);
    expect(pin.versionNote).toBe(`nmax: pin_outside: version: toy:svc is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version`);
    const atLeast = await runClaim(makeClaim("at_least_outside", AT_LEAST, () => "2.1.338").c, "real");
    expect(redText(atLeast.message, "at_least_outside")).toBe(
      `${header(">=2.1.339 (toy:svc is 2.1.338)")}\n${OUTSIDE("2.1.338", ">=2.1.339")}`,
    );
    const shas = await runClaim(makeClaim("exact_outside", exact("sha256:a", "sha256:b"), () => "sha256:b\n").c, "real");
    expect(redText(shas.message, "exact_outside")).toBe(
      `${header('exact("sha256:a", "sha256:b") (toy:svc is "sha256:b\\n")')}\n${OUTSIDE('"sha256:b\\n"', 'exact("sha256:a", "sha256:b")')}`,
    );
  });

  it("a probe that throws, rejects or answers no version or no string must be red", async () => {
    const thrown = await runClaim(
      makeClaim("probe_throws", PIN, () => {
        throw new Error("no such file");
      }).c,
      "real",
    );
    expect(redText(thrown.message, "probe_throws")).toBe(
      `${header("=2.1.339 (its version probe failed)")}\nthe version check failed:\n  toy:svc's version probe failed (Error: no such file) at ts/tests/integration/version-probe.test.ts:L:C`,
    );
    const rejected = await runClaim(makeClaim("probe_rejects", "any", () => Promise.reject("no such file")).c, "real");
    expect(redText(rejected.message, "probe_rejects")).toBe(
      `${header("any (its version probe failed)")}\nthe version check failed:\n  toy:svc's version probe failed (no such file)`,
    );
    const number = await runClaim(makeClaim("probe_number", PIN, () => 2.1).c, "real");
    expect(redText(number.message, "probe_number")).toBe(
      `${header("=2.1.339 (its version probe failed)")}\nthe version check failed:\n  toy:svc's version probe failed (answered a number, not a string)`,
    );
    const notVersion = await runClaim(makeClaim("not_a_version", PIN, () => "2.1.340 (Claude Code)").c, "real");
    expect(redText(notVersion.message, "not_a_version")).toBe(
      `${header('=2.1.339 (its version probe answered "2.1.340 (Claude Code)")')}\nthe version check failed:\n  toy:svc's version probe answered "2.1.340 (Claude Code)", which isn't a version: \`2.1.340 (Claude Code)\`: a space where none is allowed (only after \`,\` and between an operator and its version)`,
    );
  });

  it("an async probe must be awaited", async () => {
    const r = await runClaim(makeClaim("async_probe", AT_LEAST, async () => "2.1.340").c, "real");
    expect(r.green).toBe(true);
    expect(r.versionNote).toBe("nmax: async_probe: version: toy:svc is 2.1.340; the claim says >=2.1.339");
  });

  it("a claim red on its evidence must state the version found, and both reds must come version first", async () => {
    const evidence =
      "the claim's evidence doesn't hold:\n  perturbation same in the claim's process: needs an assertion failure, got a pass";
    const red = await runClaim(makeClaim("evidence_red", AT_LEAST, () => "2.1.340", { same: true }).c, "real");
    expect(redText(red.message, "evidence_red")).toBe(`${header(">=2.1.339 (toy:svc is 2.1.340)")}\n${evidence}`);
    const both = await runClaim(makeClaim("both_red", PIN, () => "2.1.340", { same: true }).c, "real");
    expect(redText(both.message, "both_red")).toBe(`${header("=2.1.339 (toy:svc is 2.1.340)")}\n${OUTSIDE("2.1.340", "=2.1.339")}\n${evidence}`);
  });
});

describe("when the probe runs", () => {
  it("the probe must run once on the real value, never on a perturbation's nor in the fast tier", async () => {
    const { c, log } = makeClaim("counted", AT_LEAST, () => "2.1.340");
    expect((await runClaim(c, "fast")).green).toBe(true);
    expect(log.probed).toStrictEqual([]);
    expect((await runClaim(c, "real")).green).toBe(true);
    expect(log.real).toHaveLength(1);
    expect(log.perturbed).toHaveLength(1);
    expect(log.probed).toStrictEqual(log.real);
  });

  it("a probe with no real value must not be called, and only the header must say so", async () => {
    const withProbe = makeClaim("not_run", PIN, () => "2.1.339", { realFails: true });
    const r = await runClaim(withProbe.c, "real");
    const twin = await runClaim(makeClaim("not_run", PIN, undefined, { realFails: true }).c, "real");
    expect(withProbe.log.probed).toStrictEqual([]);
    expect(r.versionNote).toBeUndefined();
    expect(r.message ?? "").toMatch(/^the status is 200\n {2}scope: a toy service in this test process\n {2}version: =2\.1\.339 \(not probed: real\(\) failed\)\nthe claim's evidence doesn't hold:\n/);
    expect(r.message?.replace(" (not probed: real() failed)", "")).toBe(twin.message);
  });

  it("after a red check every planned run must still run", async () => {
    const { SVC, svc } = makeSubject(() => "2.1.340");
    const ok = standIn(SVC, "ok", () => svc(200));
    const broken = standIn(SVC, "broken", () => svc(500));
    const common = { statement: STATEMENT, scope: "a toy service in this test process" } as const;
    const control = claim(SVC, "full_control", { ...common, version: "any", control: "none", faithful: [ok], failsIf: [broken] }, (v, t) => {
      t.asserting(() => expect(v.status).toBe(200));
    });
    const full = claim(
      SVC,
      "full",
      { ...common, version: PIN, control, failsIf: [perturbation(SVC, "status_500", () => svc(500)), broken] },
      (v, t) => {
        t.asserting(() => expect(v.status).toBe(200));
      },
    );
    const r = await runClaim(full, "real");
    expect(r.green).toBe(false);
    expect(r.runs.map((x) => x.run.kind)).toStrictEqual(["control", "real", "perturbation", "inProcess"]);
    expect(r.runs.map((x) => x.result.kind)).toStrictEqual(["rows", "rows", "rows", "rows"]);
    const lines = (r.block ?? "").split("\n").filter((l) => /^ {2}\S/.test(l)).map((l) => l.split(" at ")[0]);
    expect(lines).toStrictEqual([
      "  control full_control: a pass",
      "  the real system: a pass",
      "  perturbation status_500 in the claim's process: an assertion failure",
      "  wrong-world stand-in broken in the claim's process: an assertion failure",
    ]);
  });

  it("an aborted test must call no probe and dispose the real value", async () => {
    const controller = new AbortController();
    const { c, log } = makeClaim("aborted", PIN, () => "2.1.339", { onReal: () => controller.abort(new Error("timed out")) });
    await expect(runClaim(c, "real", { signal: controller.signal })).rejects.toThrow(
      "nmax: aborted: stopped, no further run started: the test was aborted (Error: timed out)",
    );
    expect(log.real).toHaveLength(1);
    expect(log.probed).toStrictEqual([]);
    expect(log.disposed).toStrictEqual(log.real);
  });

  // Keeping the probe inside the disposing `try` is guarded by the aborted test above: the probe is
  // caught here, so only an abort can throw between `real()` and the runs.
  it("a throwing probe must be caught: red, and the real value disposed once", async () => {
    const { c, log } = makeClaim("throws_disposed", PIN, () => {
      throw new Error("no such file");
    });
    const report = await runClaim(c, "real").catch((e: unknown) => e);
    expect(report).toMatchObject({ green: false });
    expect(log.real).toHaveLength(1);
    expect(log.disposed.filter((id) => id === log.real[0])).toHaveLength(1);
  });
});

describe("without a probe", () => {
  it("a claim with a version must note it isn't checked, `any` must say nothing, and texts must be as before", async () => {
    const pinned = await runClaim(makeClaim("no_probe", PIN, undefined).c, "real");
    expect(pinned.green).toBe(true);
    expect(pinned.versionNote).toBe("nmax: no_probe: version not checked: toy:svc has no version probe; the claim says =2.1.339");
    const any = await runClaim(makeClaim("no_probe_any", "any", undefined).c, "real");
    expect(any.green).toBe(true);
    expect(any.versionNote).toBeUndefined();
    const red = await runClaim(makeClaim("no_probe_red", PIN, undefined, { same: true }).c, "real");
    expect(redText(red.message, "no_probe_red")).toBe(
      `${header("=2.1.339")}\nthe claim's evidence doesn't hold:\n  perturbation same in the claim's process: needs an assertion failure, got a pass`,
    );
    const fast = await runClaim(makeClaim("no_probe_fast", PIN, undefined).c, "fast");
    expect(fast.versionNote).toBeUndefined();
  });
});
