# frozen_string_literal: true

require_relative "nmax/version"
require_relative "nmax/loader"

Nmax::Loader.refuse_test_bundle
Nmax::Loader.load

require_relative "nmax/declare"
require_relative "nmax/plain"
