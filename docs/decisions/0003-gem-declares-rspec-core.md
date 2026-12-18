# The Ruby gem declares rspec-core as a runtime dependency

## Context and Problem Statement

The Ruby wrapper's plan made rspec-core a peer of `techycorp-nmax`, after vitest's place in the npm package
(writer's call 16 in the archived Ruby wrapper plan): the gemspec declared no runtime dependency, and loading
`nmax/rspec` checked rspec-core's version against `>= 3.13, < 4`. RubyGems has no peer dependency, so nothing checked
that rspec-core was installed, and a consumer without it got a load error from `require "nmax/rspec"` (techycorp's
mordor, with 0.6.0). Should the gem declare rspec-core?

## Considered Options

* Keep rspec-core undeclared (a peer), and say in the docs that a project must add it
* Declare rspec-core `>= 3.13, < 4` as a runtime dependency

## Decision Outcome

Chosen option: "declare rspec-core as a runtime dependency", because it makes the failure impossible: installing
nmax installs rspec-core. Every way a consumer uses the gem goes through `nmax/rspec`, which requires rspec-core, or
through its bins, whose child rspec loads `nmax/listing`. The range is the one the load-time check already enforced,
now held once in `Nmax::RSPEC_CORE` (`bindings/ruby/lib/nmax/version.rb`), which both the gemspec and the check use.
`spec/integration/gem_files_spec.rb` checks every built gem's declaration, and `scripts/release/artifact-check` checks
it again on the release's artifacts.

### Consequences

* Good, because Bundler and `gem install` resolve rspec-core with nmax, or refuse to install when no rspec-core fits
  the range, before anything loads.
* Bad, because a project that uses only `require "nmax"` or `nmax/runner`, without RSpec, still installs rspec-core.
