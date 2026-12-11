# frozen_string_literal: true

# rb-check's step 6a (the archive's ruby-wrapper plan, "Gate"): the
# code nmax ships, checked under the Rubies the gate doesn't run on.
#
#   --syntax <version>  `ruby -wc` under that Ruby over every file in lib/
#                       and exe/: 3.1.7, the lowest ABI shipped, refuses
#                       newer syntax such as `def f(*) = g(*)`.
#   --pure <version>    the :pure specs (no native code) under that Ruby,
#                       its gems in bindings/ruby/.bundle/config's BUNDLE_PATH
#                       (tmp/bundle, where Bundler keeps a directory per ABI,
#                       tmp/bundle/ruby/<abi>), the lint group
#                       left out, a frozen lockfile, and the Ruby's own
#                       highest installed Bundler pinned with BUNDLER_VERSION,
#                       so no Bundler switches versions or installs another.
#
# Usage: mise exec -- ruby bindings/ruby/scripts/other_rubies.rb --syntax 3.1.7 --pure 3.1.7 --pure 4.0.9

require "open3"
require "optparse"

RB = File.expand_path("..", __dir__)

def fail!(message)
  abort "other-rubies: #{message}"
end

def ran_under?(version, *cmd, env: {})
  pid = Process.spawn(env, "mise", "exec", "ruby@#{version}", "--", *cmd, chdir: RB)
  Process.wait(pid)
  Process.last_status.success?
end

def syntax(version)
  files = Dir.glob(%w[lib/**/*.rb exe/*], base: RB).sort
  fail!("no files to check under lib/ and exe/") if files.empty?
  files.each do |f|
    out, status = Open3.capture2e("mise", "exec", "ruby@#{version}", "--", "ruby", "-wc", f, chdir: RB)
    fail!("ruby -wc (#{version}) #{f}:\n#{out}") unless status.success? && out == "Syntax OK\n"
  end
  warn "other-rubies: ruby -wc (#{version}): #{files.length} files, Syntax OK"
end

def pure(version)
  own, status = Open3.capture2("mise", "exec", "ruby@#{version}", "--", "ruby", "-e",
                               'print Gem::Specification.find_all_by_name("bundler").map(&:version).max',
                               chdir: RB)
  fail!("can't read Ruby #{version}'s Bundlers") unless status.success? && !own.empty?
  env = { "BUNDLER_VERSION" => own, "BUNDLE_WITHOUT" => "lint", "BUNDLE_FROZEN" => "true" }
  warn "other-rubies: the :pure specs under Ruby #{version}, Bundler #{own}"
  fail!("bundle install (#{version}) failed") unless ran_under?(version, "bundle", "install", "--quiet", env: env)
  fail!("the :pure specs failed under #{version}") unless
    ran_under?(version, "bundle", "exec", "rspec", "--tag", "pure", env: env)
end

OptionParser.new do |o|
  o.on("--syntax VERSION") { |v| syntax(v) }
  o.on("--pure VERSION") { |v| pure(v) }
end.parse!
