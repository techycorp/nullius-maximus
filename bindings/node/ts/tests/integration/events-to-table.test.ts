// The events-to-table conversion on its own (Q81 b): for every distinct row
// of every verdict fixture, the runs the runner would record for that
// outcome convert back to that row, so the conversion loses nothing the
// verdict reads. An error is recorded two ways: the run errored, or the
// clause was never reached. A run that left no row leaves none.
import { describe, expect, it } from "vitest";

import { type Binding, binding } from "../../src/native.js";
import { type VerdictFile, readFixture, toModel, toRunTable } from "../support/fixtures.js";

type Row = {
  readonly table: "standIn" | "unreachable" | "real" | "ctl" | "proc";
  readonly claim: string;
  readonly clause?: string;
  readonly world?: string;
  readonly about?: string;
  readonly control?: string;
  readonly outcome: Binding.Outcome;
};

const rowsOf = (t: Binding.RunTable): readonly Row[] => [
  ...t.standIn.map((r) => ({ table: "standIn" as const, ...r })),
  ...t.unreachable.map((r) => ({ table: "unreachable" as const, ...r })),
  ...t.real.map((r) => ({ table: "real" as const, ...r })),
  ...t.ctl.map((r) => ({ table: "ctl" as const, ...r })),
  ...t.proc.map((r) => ({ table: "proc" as const, ...r })),
];

const keyOf = ({ outcome: _, ...key }: Row): string => JSON.stringify(key);

const clausesOf = (c: Binding.Claim): readonly string[] =>
  c.form.kind === "statement" ? ["statement"] : c.form.clauses.map((k) => k.name);

const listed = (c: Binding.Claim, kind: "standIn" | "perturbation"): readonly string[] =>
  (c.form.kind === "statement" ? c.form.failsIf : c.form.clauses.flatMap((k) => k.failsIf))
    .filter((w) => w.kind === kind)
    .map((w) => w.world.id);

/** The run a row belongs to. */
const runOf = (row: Row, claim: Binding.Claim): Binding.RunId => {
  switch (row.table) {
    case "standIn":
      return claim.faithful.some((f) => f.id === row.world)
        ? { kind: "faithful", world: row.world! }
        : { kind: "wrongWorld", world: row.world! };
    case "proc":
      return listed(claim, "perturbation").includes(row.world!)
        ? { kind: "perturbation", perturbation: row.world! }
        : { kind: "inProcess", world: row.world! };
    case "real":
      return { kind: "real" };
    case "unreachable":
      return { kind: "unreachable", about: row.about! };
    case "ctl":
      return { kind: "control", control: row.control! };
  }
};

type Checked =
  | { readonly row: Row; readonly how: "inexpressible" }
  | {
      readonly row: Row;
      readonly how: "converted";
      readonly back: readonly (readonly Row[])[];
      readonly expected: readonly string[];
      readonly none: readonly Row[];
    };

const passed = (clause: string): Binding.Event => ({ clause, site: "a.test.ts:1", outcome: { kind: "passed" } });
const failed = (clause: string): Binding.Event => ({
  clause,
  site: "a.test.ts:1",
  outcome: { kind: "failed", cause: "no" },
});
const rows = (events: Binding.Event[], errors: Binding.Errored[] = []): Binding.RunResult => ({
  kind: "rows",
  events,
  errors,
});

/** What a run records for an outcome: of one clause, or of every clause for a whole run. */
const recordings = (outcome: Binding.Outcome, clauses: readonly string[]): readonly Binding.RunResult[] => {
  switch (outcome) {
    case "pass":
      return [rows(clauses.map(passed))];
    case "assert_fail":
      return [rows(clauses.map((k, i) => (i === 0 ? failed(k) : passed(k))))];
    case "error":
      return [rows([], [{ kind: "threw", message: "m" }]), rows([])];
  }
};

/** The keys of every row one run of `row`'s run records: one per declared clause, or the one whole-run row. */
const expectedKeys = (row: Row, claim: Binding.Claim): readonly string[] =>
  row.table === "unreachable" || row.table === "ctl"
    ? [keyOf(row)]
    : [...new Set(clausesOf(claim))].map((clause) => keyOf({ ...row, clause })).sort();

const NO_CONTROL: Binding.ControlRef = { kind: "none" };

describe("the events-to-table conversion", () => {
  it("tableOfRuns must give back every verdict fixture row, and only its run's rows, from the events recorded for it", () => {
    const { model, cases } = readFixture<VerdictFile>("verdict.json");
    const declared = toModel(model).claims.flatMap((c) => (c.kind === "declared" ? [c.claim] : []));
    const distinct = [...new Map(cases.flatMap((c) => rowsOf(toRunTable(c.run))).map((r) => [JSON.stringify(r), r])).values()];
    const checked = distinct.flatMap((row): Checked[] => {
      const claim = declared.find((c) => c.id === row.claim);
      const control = row.table === "ctl" ? declared.find((c) => c.id === row.control) : undefined;
      if (claim === undefined || (row.table === "ctl" && control === undefined)) return [{ row, how: "inexpressible" }];
      const whole = row.table === "unreachable" || row.table === "ctl";
      const clauses = whole ? clausesOf(control ?? claim) : [row.clause!];
      if (!whole && !clausesOf(claim).includes(row.clause!)) return [{ row, how: "inexpressible" }];
      // The recorded rows don't depend on the control, so the claim names the row's control, or none.
      const neighbourhood: Binding.Neighbourhood =
        control === undefined
          ? { claim: { ...claim, control: NO_CONTROL } }
          : { claim: { ...claim, control: { kind: "claim", key: control.key, id: control.id } }, control };
      const run = runOf(row, claim);
      const back = recordings(row.outcome, clauses).map((result) =>
        rowsOf(binding.tableOfRuns(neighbourhood, [{ run, result, dispose: { kind: "ok" } }])),
      );
      const none = rowsOf(
        binding.tableOfRuns(neighbourhood, [
          { run, result: { kind: "noRow", reason: { kind: "factoryFailed", message: "m" } }, dispose: { kind: "ok" } },
        ]),
      );
      return [{ row, how: "converted", back, expected: expectedKeys(row, claim), none }];
    });
    const converted = checked.flatMap((c) => (c.how === "converted" ? [c] : []));
    console.info(`verdict.json: ${distinct.length} distinct rows, ${converted.length} converted back`);
    expect(converted.length).toBe(834);
    expect(checked.length - converted.length).toBe(75);
    const lost = converted.filter(
      ({ row, back, none }) =>
        back.some((b) => b.find((got) => keyOf(got) === keyOf(row))?.outcome !== row.outcome) || none.length > 0,
    );
    expect(lost.map((c) => c.row)).toStrictEqual([]);
    const extra = converted.filter(({ back, expected }) =>
      back.some((b) => JSON.stringify(b.map(keyOf).sort()) !== JSON.stringify(expected)),
    );
    expect(extra.map((c) => c.row)).toStrictEqual([]);
  });

  it("tableOfRuns must refuse a control run whose control isn't the neighbourhood's", () => {
    const GEO = { key: 1, about: "geo" };
    const claim: Binding.Claim = {
      key: 2,
      id: "geo_c",
      interface: GEO,
      control: NO_CONTROL,
      faithful: [],
      form: { kind: "statement", failsIf: [] },
    };
    expect(() =>
      binding.tableOfRuns({ claim }, [{ run: { kind: "control", control: "k" }, result: rows([]), dispose: { kind: "ok" } }]),
    ).toThrow(/^nmax: a run of control k, which isn't claim geo_c's control$/);
  });
});
