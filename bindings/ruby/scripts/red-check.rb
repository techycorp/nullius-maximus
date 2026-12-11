# frozen_string_literal: true

# The Ruby red corpus (the archive's ruby-wrapper plan, RB7), the
# counterpart of scripts/negative-check's red.rs run and
# scripts/ts-red-check.mjs: each example a `<dir>/*_spec.rb` file names in
# an `# expect:` line runs alone, in a child rspec with `<dir>/.rspec`'s
# options, and must be the one example that ran, fail, and show every
# `expect:` line it names and none of its `never:` lines; each `# green:`
# example, run alone, must pass. The text searched is the report alone,
# never the example's source: the failure's message (rspec's JSON report)
# and the lines of the child's output that start with "nmax: " (run names
# and notes, on stderr). rspec's code snippets, which quote the spec file,
# are left out. Children run in parallel, each killed after 60 s (a hang
# catch only). Every claim and source claim the dir's `*.rb` files declare
# must be named by a line (as scripts/negative-check counts red.rs's), and
# every named example must be in a `*_spec.rb` file. Every problem is
# reported, then the check exits 1 if there was any.
#
# Usage, from bindings/ruby/ under bundle exec: ruby scripts/red-check.rb [dir]
# (default red; places in reports read `<dir>/<file>:<line>`).

require "etc"
require "json"
require "rbconfig"
require "tmpdir"

module RedCheck
  # A named example: its spec file, `expect:` and `never:` lines, and
  # whether it is a green control.
  Case = Struct.new(:name, :file, :expects, :nevers, :green, keyword_init: true)
  # How a child ended: its exit status, output, the examples its JSON
  # report holds (nil when there is none), and whether it was killed.
  Ran = Struct.new(:status, :output, :examples, :hung, keyword_init: true)

  # The check's logic, no I/O: the corpus's lines, its own problems, and
  # the verdict on one example's run.
  module Logic
    LINE = /\A# (expect|never|green): (.*?)(?: \| (.*))?\z/
    # A claim's declaration (its name follows the subject) or a source
    # claim's (its name first).
    DECLARED = /\bNmax\.(?:claim\(\s*[\w:]+\s*,\s*|source\(\s*):(\w+)/

    module_function

    # The cases `files` (name => text) name, and the malformed lines: an
    # `expect:` or `never:` with no ` | <text>`, a `green:` with one.
    def corpus(files)
      cases = {}
      malformed = []
      files.each do |file, text|
        text.lines(chomp: true).each_with_index do |line, i|
          m = LINE.match(line) or next
          problem = malformed(m[1], m[3])
          next malformed << "#{file}:#{i + 1}: #{problem}: #{line}" if problem

          add(cases, file, *m.captures)
        end
      end
      [cases.values, malformed]
    end

    def add(cases, file, kind, name, text)
      found = (cases[name] ||= Case.new(name: name, file: file, expects: [], nevers: [], green: false))
      raise "red-check: #{name} is named in #{found.file} and #{file}" unless found.file == file
      return found.green = true if kind == "green"

      (kind == "expect" ? found.expects : found.nevers) << text
    end

    def malformed(kind, text)
      return (text ? "a green: line takes no text" : nil) if kind == "green"

      "#{kind == 'expect' ? 'an' : 'a'} #{kind}: line needs \" | <text>\"" if text.nil? || text.empty?
    end

    # The claims and source claims `files` (name => text) declare, by name.
    def declared(files)
      files.values.flat_map { |text| text.scan(DECLARED).flatten }
    end

    # The corpus's own problems, before anything runs.
    def problems(cases, malformed, dir, declared)
      [*malformed, *kinds(cases, dir), *cases.reject { |c| c.file.end_with?("_spec.rb") }.map { |c| not_spec(c) },
       *unchecked(cases, dir, declared)]
    end

    # No red or no green case, a green with lines, a red without an expect line.
    def kinds(cases, dir)
      greens, reds = cases.partition(&:green)
      none = { "red" => reds, "green" => greens }.select { |_, list| list.empty? }.keys
      [*none.map { |kind| "#{dir} names no #{kind} example" }, *greens.filter_map { |g| green_lines(g) },
       *reds.select { |r| r.expects.empty? }.map { |r| "#{r.name}: never lines and no expect line" }]
    end

    def not_spec(one)
      "#{one.name}: named in #{one.file}, which isn't a spec file (*_spec.rb)"
    end

    # Each declared claim no case checks, and each case's claim not declared.
    def unchecked(cases, dir, declared)
      checked = cases.map { |c| c.name.sub(/ nmax_(?:fast|real)\z/, "") }.uniq
      missing = declared.uniq - checked
      unknown = checked - declared
      [*("#{dir} declares claims no expect: or green: line checks: #{missing.join(', ')}" unless missing.empty?),
       *("#{dir}'s lines name claims it doesn't declare: #{unknown.join(', ')}" unless unknown.empty?)]
    end

    def green_lines(green)
      "#{green.name}: green, with expect or never lines" unless green.expects.empty? && green.nevers.empty?
    end

    # The problems with `one`'s run, none when it failed (or, green,
    # passed) as its lines say. `ended` is how rspec exited.
    def judge(one, ran, ended)
      return ["#{one.name}: still running after #{RedCheck::CHILD_TIMEOUT} s, killed"] if ran.hung
      return ["#{one.name}: no JSON report (rspec #{ended})"] unless ran.examples.is_a?(Array)

      done = ran.examples.select { |e| %w[passed failed].include?(e["status"]) }
      problem = alone(one, done) || outcome(one, done[0], ran.status.success?, ended)
      return [problem] if problem

      lines(one, [done[0].dig("exception", "message").to_s, *ran.output.lines.map(&:chomp).grep(/\Anmax: /)])
    end

    def alone(one, done)
      return nil if done.length == 1 && done[0]["full_description"] == one.name

      "#{one.name}: #{done.length} examples ran (#{done.map { |e| e['full_description'] }.join(', ')}), wanted it alone"
    end

    def outcome(one, example, success, ended)
      want = one.green ? "passed" : "failed"
      return "#{one.name}: #{example['status']}, wanted #{want}" unless example["status"] == want

      "#{one.name}: rspec #{ended}" unless one.green == success
    end

    # Each `expect:` line the report lacks and `never:` line it holds.
    def lines(one, report)
      text = report.join("\n")
      one.expects.reject { |l| text.include?(l) }.map { |l| "#{one.name}: lacks \"#{l}\"" } +
        one.nevers.select { |l| text.include?(l) }.map { |l| "#{one.name}: says \"#{l}\"" }
    end
  end

  RB = File.expand_path("..", __dir__)
  CHILD_TIMEOUT = 60

  module_function

  # `one` alone: rspec with `dir`'s options, the example's full description
  # matched exactly, a JSON report beside the default formatter.
  def run_alone(dir, one)
    Dir.mktmpdir("nmax-red-") do |tmp|
      report = File.join(tmp, "report.json")
      output = File.join(tmp, "output.txt")
      vars = { "NMAX_REAL" => "1", "SPEC_OPTS" => nil, "NO_COLOR" => "1" }
      pid = Process.spawn(vars, *rspec(dir, one, report), chdir: RB, in: File::NULL, out: output, err: %i[child out])
      hung = false
      watch = Thread.new do
        sleep CHILD_TIMEOUT
        hung = true
        Process.kill("KILL", pid)
      end
      _, status = Process.wait2(pid)
      watch.kill
      Ran.new(status: status, output: File.read(output), examples: examples(report), hung: hung)
    end
  end

  def rspec(dir, one, report)
    [RbConfig.ruby, "-I", File.join(RB, "lib"), Gem.bin_path("rspec-core", "rspec"),
     "--options", File.join(dir, ".rspec"), File.join(dir, one.file),
     "--example-matches", "\\A#{Regexp.escape(one.name)}\\z",
     "--format", "progress", "--format", "json", "--out", report]
  end

  # The examples rspec's JSON report holds, nil when there is none.
  def examples(report)
    return nil unless File.size?(report)

    JSON.parse(File.read(report))["examples"]
  rescue JSON::ParserError
    nil
  end

  def ended(status)
    status.exitstatus ? "exited #{status.exitstatus}" : "exited on SIG#{Signal.signame(status.termsig)}"
  end

  # Runs every case, at most `width` at once, in the corpus's order.
  def run_all(dir, cases, width)
    queue = Queue.new
    cases.each_with_index { |one, i| queue << [one, i] }
    results = Array.new(cases.length)
    Array.new([width, cases.length].min) do
      Thread.new do
        loop do
          one, i = queue.pop(true)
          results[i] = run_alone(dir, one)
        end
      rescue ThreadError
        nil
      end
    end.each(&:join)
    results
  end

  def main(argv)
    dir = File.expand_path(argv.fetch(0, "red"), RB)
    files = Dir.glob("**/*.rb", base: dir).sort.to_h { |f| [f, File.read(File.join(dir, f))] }
    cases, malformed = Logic.corpus(files)
    found = Logic.problems(cases, malformed, File.basename(dir), Logic.declared(files))
    results = run_all(dir, cases, (Etc.nprocessors - 1).clamp(1, 8))
    failed = cases.zip(results).map { |one, ran| [one, Logic.judge(one, ran, ended(ran.status)), ran] }
    say(cases, found, failed.reject { |_, judged, _| judged.empty? })
  end

  # Prints every problem, each failed case's output once, or the summary;
  # gives the exit code.
  def say(cases, found, failed)
    found.each { |p| warn "red-check: #{p}" }
    failed.each do |one, judged, ran|
      judged.each { |p| warn "red-check: #{p}" }
      warn "red-check: #{one.name}'s output:\n#{ran.output}"
    end
    return 1 unless found.empty? && failed.empty?

    puts summary(cases)
    0
  end

  def summary(cases)
    greens, reds = cases.partition(&:green)
    "red-check: ok (#{reds.length} red cases failed as expected, " \
      "#{greens.length == 1 ? 'the green control' : "#{greens.length} green controls"} passed)"
  end
end

exit RedCheck.main(ARGV) if $PROGRAM_NAME == __FILE__
