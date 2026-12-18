# frozen_string_literal: true

require_relative "lib/nmax/version"

# The base of the gems scripts/gem_build.rb builds (P2's plan, 2.5): each
# platform gem adds its bundles, build.json and its platform; the fallback gem
# adds build.json, keeps the platform ruby and drops the upper bound on Ruby.
Gem::Specification.new do |spec|
  spec.name = "techycorp-nmax"
  spec.version = Nmax::VERSION
  spec.authors = ["TechyCorp"]
  spec.license = "MIT"
  spec.summary = "nmax for RSpec: claims about the systems your tests rely on, checked"
  spec.homepage = "https://github.com/techycorp/nullius-maximus"
  spec.metadata["github_repo"] = "ssh://github.com/techycorp/nullius-maximus"
  spec.metadata["allowed_push_host"] = "https://rubygems.org"

  spec.files = Dir["lib/**/*.rb"] + Dir["exe/*"] + ["LICENSE", "README.md", "THIRD-PARTY-NOTICES"]
  spec.bindir = "exe"
  spec.executables = %w[nmax-ratchet nmax-real-guard]
  spec.require_paths = ["lib"]
  spec.required_ruby_version = [">= 3.1", "< 4.1.dev"]

  spec.add_dependency "rspec-core", *Nmax::RSPEC_CORE
end
