# frozen_string_literal: true

require "json"

require_relative "../support/native"
require_relative "../support/lean_fixtures"

# The events-to-table conversion on its own (Q81 b), as
# bindings/node/ts/tests/integration/events-to-table.test.ts and nmax-py's
# test_events_to_table.py: for every distinct row of every verdict fixture,
# the runs the runner would record for that outcome convert back to that
# row, so the conversion loses nothing the verdict reads. An error is
# recorded two ways: the run errored, or the clause was never reached. A
# run that left no row leaves none.
RSpec.describe "Nmax::Native.table_of_runs" do
  before(:context) { NativeSupport.load! }

  # A run table's row, flattened: its table, its key's fields, its outcome.
  row = Struct.new(:table, :claim, :clause, :world, :about, :control, :outcome) do
    def key
      JSON.generate([table, claim, clause, world, about, control])
    end

    def whole?
      %w[unreachable ctl].include?(table)
    end
  end
  no_control = { kind: :none }.freeze

  define_method(:row_class) { row }
  define_method(:no_control) { no_control }

  # Each table's key fields, beside its claim.
  keyed = { stand_in: %i[clause world], unreachable: %i[about], real: %i[clause], ctl: %i[control],
            proc: %i[clause world] }.freeze
  define_method(:keyed) { keyed }

  def rows_of(table)
    keyed.flat_map do |t, fields|
      table[t].map do |r|
        key = %i[clause world about control].map { |f| fields.include?(f) ? r[f] : nil }
        row_class.new(t.to_s, r[:claim], *key, r[:outcome])
      end
    end
  end

  def clauses_of(claim)
    form = claim[:form]
    form[:kind] == :statement ? ["statement"] : form[:clauses].map { |k| k[:name] }
  end

  def listed_perturbations(claim)
    form = claim[:form]
    worlds = form[:kind] == :statement ? form[:fails_if] : form[:clauses].flat_map { |k| k[:fails_if] }
    worlds.select { |w| w[:kind] == :perturbation }.map { |w| w[:world][:id] }
  end

  # The run a row belongs to.
  def run_of(row, claim)
    case row.table
    when "stand_in"
      { kind: claim[:faithful].any? { |f| f[:id] == row.world } ? :faithful : :wrong_world, world: row.world }
    when "proc" then in_process_run(row, claim)
    when "unreachable" then { kind: :unreachable, about: row.about }
    when "ctl" then { kind: :control, control: row.control }
    else { kind: :real }
    end
  end

  def in_process_run(row, claim)
    if listed_perturbations(claim).include?(row.world)
      { kind: :perturbation, perturbation: row.world }
    else
      { kind: :in_process, world: row.world }
    end
  end

  def passed(clause)
    { clause: clause, site: "a_spec.rb:1", outcome: { kind: :passed } }
  end

  def failed(clause)
    { clause: clause, site: "a_spec.rb:1", outcome: { kind: :failed, cause: "no", at: nil } }
  end

  def rows(events, errors = [])
    { kind: :rows, events: events, errors: errors }
  end

  # What a run records for an outcome: of one clause, or of every clause for a whole run.
  def recordings(outcome, clauses)
    case outcome
    when :pass then [rows(clauses.map { |k| passed(k) })]
    when :assert_fail then [rows(clauses.each_with_index.map { |k, i| i.zero? ? failed(k) : passed(k) })]
    else [rows([], [{ kind: :threw, message: "m" }]), rows([])]
    end
  end

  # The keys of every row one run of `row`'s run records: one per declared
  # clause, or the one whole-run row.
  def expected_keys(row, claim)
    return [row.key] if row.whole?

    clauses_of(claim).uniq.map do |k|
      row_class.new(row.table, row.claim, k, row.world, row.about, row.control, row.outcome).key
    end.sort
  end

  def table_of(neighbourhood, run, result)
    rows_of(Nmax::Native.table_of_runs(neighbourhood,
                                       [{ run: run, result: result, dispose: { kind: :ok }, at: nil,
                                          backtrace: nil }]))
  end

  # Whether a declaration can say `row`'s run.
  def declarable?(row, claim, control)
    return false if claim.nil? || (row.table == "ctl" && control.nil?)

    row.whole? || clauses_of(claim).include?(row.clause)
  end

  # The recorded rows don't depend on the control, so the claim names the row's control, or none.
  def neighbourhood_of(claim, control)
    return { claim: claim.merge(control: no_control), control: nil } if control.nil?

    { claim: claim.merge(control: { kind: :claim, key: control[:key], id: control[:id] }), control: control }
  end

  # `row` back through `table_of_runs`, or nil when no declaration can say its run.
  def convert(row, declared)
    claim = declared[row.claim]
    control = row.control.nil? ? nil : declared[row.control]
    return nil unless declarable?(row, claim, control)

    clauses = row.whole? ? clauses_of(control || claim) : [row.clause]
    neighbourhood = neighbourhood_of(claim, control)
    run = run_of(row, claim)
    {
      row: row,
      back: recordings(row.outcome, clauses).map { |result| table_of(neighbourhood, run, result) },
      expected: expected_keys(row, claim),
      none: table_of(neighbourhood, run, { kind: :no_row, reason: { kind: :factory_failed, message: "m" } })
    }
  end

  it "gives back every verdict fixture row, and only its run's rows" do
    fixture = LeanFixtures.read("verdict.json")
    claims = LeanFixtures.to_model(fixture["model"])[:claims].reverse.select { |c| c[:kind] == :declared }
    # The first declared claim with each ID, as TS's `find`.
    declared = claims.to_h { |c| [c[:claim][:id], c[:claim]] }
    distinct = fixture["cases"].flat_map { |c| rows_of(LeanFixtures.run_table(c["run"])) }.uniq
    checked = distinct.map { |r| convert(r, declared) }
    converted = checked.compact
    expect(converted.length).to eq(834)
    expect(checked.length - converted.length).to eq(75)
    lost = converted.select do |c|
      !c[:none].empty? || c[:back].any? { |b| b.find { |got| got.key == c[:row].key }&.outcome != c[:row].outcome }
    end
    expect(lost.map { |c| c[:row] }).to eq([])
    extra = converted.select { |c| c[:back].any? { |b| b.map(&:key).sort != c[:expected] } }
    expect(extra.map { |c| c[:row] }).to eq([])
  end

  it "refuses a control run whose control isn't the neighbourhood's" do
    claim = {
      key: 2, id: "geo_c", interface: { key: 1, about: "geo" }, control: no_control, faithful: [],
      form: { kind: :statement, fails_if: [] }
    }
    refused = NativeSupport.raised do
      table_of({ claim: claim, control: nil }, { kind: :control, control: "k" }, rows([]))
    end
    expect(refused).to be_a(Nmax::Error)
    expect(refused.message).to eq("nmax: a run of control k, which isn't claim geo_c's control")
  end
end
