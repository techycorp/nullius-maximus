# frozen_string_literal: true

require_relative "lib/nmax/version"

# The base of the gem scripts/build-gem.rb builds (Decision 47): it adds the
# bundles and build.json, and sets the platform to ruby.
Gem::Specification.new do |spec|
  spec.name = "techycorp-nmax"
  spec.version = Nmax::VERSION
  spec.authors = ["TechyCorp"]
  spec.license = "MIT"
  spec.summary = "nmax for RSpec: claims about the systems your tests rely on, checked"
  spec.homepage = "https://github.com/techycorp/nullius-maximus"
  spec.metadata["github_repo"] = "ssh://github.com/techycorp/nullius-maximus"

  spec.files = Dir["lib/**/*.rb"] + Dir["exe/*"] + ["LICENSE", "README.md"]
  spec.bindir = "exe"
  spec.executables = %w[nmax-ratchet nmax-real-guard]
  spec.require_paths = ["lib"]
  spec.required_ruby_version = [">= 3.1", "< 4.1.dev"]
end
