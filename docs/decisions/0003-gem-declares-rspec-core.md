# The Ruby gem declares rspec-core as a runtime dependency

## Context and Problem Statement

The Ruby wrapper's plan made rspec-core a peer of `techycorp-nmax`, after vitest's place in the npm package (writer's
call 16 in `docs/plans/2026-12-09-ruby-wrapper.md` of the nullius-maximus-archive repository): the gemspec declared no
runtime dependency, and loading `nmax/rspec` checked rspec-core's version against `>= 3.13, < 4`. RubyGems has no peer
dependency, so nothing checked that rspec-core was installed, and a consumer without it got a load error from
`require "nmax/rspec"`: techycorp's mordor hit it with 0.6.0, and the published 0.6.0 arm64-darwin gem installed on its
own loads `require "nmax"`, then fails `require "nmax/rspec"` with "cannot load such file -- rspec/core" (the red
recorded in commit d5d3285). Should the gem declare rspec-core?

## Considered Options

* Keep rspec-core undeclared (a peer), and say in the docs that a project must add it
* Declare rspec-core `>= 3.13, < 4` as a runtime dependency

## Decision Outcome

Chosen option: "Declare rspec-core `>= 3.13, < 4` as a runtime dependency", because the gem's RSpec integration
(`nmax/rspec`, the entry point the docs give) and its bins (whose child rspec loads `nmax/listing`) require
rspec-core, and a declared dependency is installed with the gem instead of failing at load. `require "nmax"` and
`nmax/runner` don't need it. The range is the one the load-time check already enforced, now held once in
`Nmax::RSPEC_CORE` (`bindings/ruby/lib/nmax/version.rb`), which both the gemspec and the check use.

The evidence: `bindings/ruby/spec/integration/gem_files_spec.rb` (every built gem's declaration; `gem install --local`
into an empty GEM_HOME installing rspec-core with the gem, or refusing without it; `bundle install --local` against a
GEM_HOME holding only the built gem, with rspec-core installed or without it, locking rspec-core or refusing),
`scripts/release/artifact-check` (the release's artifacts), and the release workflow's gem-smoke (`gem install`
resolving rspec-core from rubygems.org).

### Consequences

* Good, because `gem install` and Bundler resolve rspec-core with nmax, or refuse to install when no rspec-core fits
  the range, before anything loads.
* Bad, because a project that uses only `require "nmax"` or `nmax/runner`, without RSpec, still installs rspec-core.
