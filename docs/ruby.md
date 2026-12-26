# nmax in Ruby

How to use the `techycorp-nmax` gem with RSpec. The example is in the [README](../README.md#ruby); what nmax does,
precisely, is in [product.md](product.md). The gem's own README is
[bindings/ruby/README.md](../bindings/ruby/README.md).

`Nmax.claim`, `Nmax.source` and `Nmax.assumption` declare claims, source claims and assumptions in a spec or support
file.

## Install

`techycorp-nmax` is on RubyGems: `gem install techycorp-nmax`, or in the `Gemfile`
`gem "techycorp-nmax", group: :test`. `just gem-build` builds the arm64-darwin gem from this repository instead. It
ships one gem per platform, `arm64-darwin`, `x86_64-linux` and `aarch64-linux` (glibc), each carrying native
extensions for Ruby 3.1, 3.2, 3.3, 3.4 and 4.0, and a platform-independent fallback gem with none. Every gem declares
one runtime dependency, rspec-core `>= 3.13, < 4` (since the release after 0.6.0; 0.6.0 declared none, so a project
needed rspec in its own `Gemfile`). `gem install` installs rspec-core with the gem, and Bundler locks an installed
rspec-core with it, or refuses the bundle when none fits; Bundler fetching rspec-core from rubygems.org hasn't been
checked.

When Bundler installs the fallback gem, `require "nmax"` raises a message saying why: the platforms and Rubies nmax
ships for and this one's, and, where this platform and Ruby are supported (a `Gemfile.lock` without the platform),
`bundle lock --add-platform <platform>`. Bundler has been seen to pick the fallback for a Ruby the platform gem doesn't
support (`bundle install --local`, Bundler 2.6.9); Windows, a lockfile without the
platform and a remote `gem install` haven't been checked. `gem install --local` of a platform gem for another Ruby
fails instead. On musl, RubyGems takes the Linux gem, and `require "nmax"` refuses it.

The aarch64-linux gem, and Ruby 3.4 and 4.0 on Linux, haven't been seen running in a consumer's project.

### webmock

Strict mode needs webmock 3.42.0: pin `gem "webmock", "~> 3.42.0"`. When strict mode hooks webmock (as `nmax/rspec`
loads, or when the suite starts), it checks webmock's entry points against 3.42.0's and refuses any difference,
missing or added names alike, with a message naming webmock's version and each name. An older webmock such as 3.34.0
is refused (run `bundle update webmock` first), and a later one is accepted only if its entry points match. What
strict mode refuses: [product.md](product.md), section 8.

## The example, run

Load nmax in `spec_helper`, then declare a subject, its stand-ins and a claim in a spec file, as the README's example
does. `rspec` runs `known_address nmax_fast`; `NMAX_REAL=1 rspec` adds `known_address nmax_real`, which runs the body
on the subject's `real` value. The body runs on the example, so `expect` works in it. The README's example runs as
written in `bindings/ruby/spec/integration/readme_example_spec.rb`.

## Where to declare

Load nmax in `spec_helper` with `require "nmax/rspec"`. Declare `Nmax.claim`, `Nmax.source` and `Nmax.assumption` in
a spec file, or in a support file (`module GeoClaims; KNOWN = Nmax.claim(…); end` in `spec/support/geo_claims.rb`)
required from `spec_helper`, from `rails_helper` (through `.rspec` or each spec file, rspec-rails' default) or by some
spec files.

- Each declaration defines its own top-level group at its declaration's line, so RSpec's rerun line names that line
  (`rspec ./spec/support/geo_claims.rb:5`). One inside a `describe` works too, and the enclosing group's `let`s and
  hooks don't reach it.
- A spec file run alone that requires another spec file's claim runs that claim too.
- Declarations are refused while an example runs, after loading ended, from `eval`'d code, and when one ID from one
  line declares two different things.

**`--only-failures`.** Under `--only-failures`, RSpec loads only the spec files that failed. So a failed claim in a
support file that only spec files with no failure require wouldn't load. nmax then fails the run
("nmax: --only-failures: <ids> failed in the last run, but no spec file this run loads <file>…"). Run without
`--only-failures`, or require that file from `spec_helper` (or `rails_helper`, if every spec file requires it).

nmax checks only files that still call `Nmax.claim`, `Nmax.source` or `Nmax.assumption` by name, and not a run given
paths of its own (`rspec --only-failures spec/a_spec.rb`). If a file's claims moved out, delete its stale line from
the status file (`example_status_persistence_file_path`). A project whose `.rspec` always lists paths other than the
default (`spec/unit spec/integration`) counts as given paths on every run, so the check never runs there.

## Assumptions, the ratchet and the guard

An `Nmax.assumption`'s `nmax_assumption` example ends pending with its report, which the default formatter prints
under "Pending:". The gem's executables, run with `bundle exec`, run your rspec from the directory of the nearest
`Gemfile`:

- `nmax-ratchet [--file F] [-- rspec args]` counts the assumptions an `rspec --dry-run` lists, and fails unless
  `nmax-assumptions` (beside the `Gemfile`, or `--file`) holds that number.
- `nmax-real-guard [-- rspec args]` runs the real tier (it sets `NMAX_REAL=1`) and fails unless every listed
  `nmax_real` ran and passed, exiting with rspec's own code when the run is red.

Your formatters stay yours.

## The version probe

`Nmax.subject(…, version_probe: f)`, called with the real value and answering a string. What it answers and when a
claim is red: [product.md](product.md), section 3, "The version probe".

## A larger example

[product.md](product.md), section 5, "In Ruby": clauses, a control, a perturbation and an assumption.
