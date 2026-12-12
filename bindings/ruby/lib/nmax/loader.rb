# frozen_string_literal: true

require "json"
require_relative "platform"

module Nmax
  # Raised by `require "nmax"` when the native extension can't be loaded.
  class LoadError < ::LoadError; end

  # Finds and loads the native extension (the archive's ruby-wrapper plan,
  # "Packaging"; Decision 47; the archive's linux-gate plan, F3): the
  # gem's lib/nmax/<minor>/<bundle>, else a local build's lib/nmax/<bundle>,
  # the bundle's name by Nmax::Platform. First, when build.json can be read,
  # a build recorded for another platform is refused (a record without
  # `platform` is arm64-darwin's), before any bundle is looked for; then a
  # platform nmax doesn't build for, or no bundle, says why. A build.json of
  # another version than the gem's, or an extension whose version or commit
  # differs from build.json's, is refused. The fallback gem (platform ruby,
  # installed where no platform gem fits) records `platform: null` and ships no
  # bundle: it says which platforms and Rubies the platform gems cover, and how
  # Bundler gets the right one.
  # Its inputs are parameters with production defaults, so the fast suite can
  # inject them: `native` loads the file at a path and returns the extension's
  # `{ version:, commit: }`. Written for Ruby 3.0 syntax, so an older Ruby
  # gets this message rather than a syntax error.
  module Loader
    ABIS = %w[3.1 3.2 3.3 3.4 4.0].freeze
    # What a build.json without `platform` was built for: every gem before the field.
    UNRECORDED = "arm64-darwin"

    module_function

    def load(platform: RUBY_PLATFORM, ruby_version: RUBY_VERSION, dir: __dir__, version: Nmax::VERSION,
             native: method(:require_native))
      path = File.join(dir, "build.json")
      record = try_read_build(path)
      check_record(record, platform, ruby_version, version) if record
      name = bundle_name(platform)
      minor = ruby_version[/\A\d+\.\d+/]
      local = File.join(dir, name)
      bundle = [File.join(dir, minor, name), local].find { |f| File.exist?(f) }
      refuse_missing(minor, dir) unless bundle
      build = record || read_build(path)
      refuse_mismatch("build.json records version #{build['version']}, but the gem is #{version}") unless
        build["version"] == version
      refuse_local_abi(build, minor, dir) if bundle == local
      loaded = native.call(bundle)
      check_native(loaded, build)
      loaded
    end

    def require_native(path)
      require path
      Nmax::Native.version
    end

    # nmax's own test bundle (its specs' NmaxTest::Native) is the same crate
    # built with another feature: the two never share a process. Called
    # before `load`.
    def refuse_test_bundle(test_bundle: defined?(::NmaxTest::Native))
      return unless test_bundle

      raise LoadError, "techycorp-nmax can't load: this process loaded nmax's test bundle (NmaxTest::Native), and " \
                       "the two never load together"
    end

    # The fallback gem's record (`platform: null`) refuses with what to do; any
    # other refuses a build for another platform.
    def check_record(record, platform, ruby_version, version)
      refuse_fallback(platform, ruby_version, version) if record.key?("platform") && record["platform"].nil?
      refuse_other_build_platform(record["platform"], platform)
    end

    def refuse_fallback(platform, ruby_version, version)
      minor = ruby_version[/\A\d+\.\d+/]
      key = Platform.named(platform)
      platforms = "#{Platform::KEYS[0..-2].join(', ')} and #{Platform::KEYS[-1]}"
      message = "techycorp-nmax #{version} ships native extensions for #{platforms} (glibc) on Ruby " \
                "#{ABIS[0]}-#{ABIS[-1]}; this is #{key}, Ruby #{minor}"
      if Platform.target(ruby_platform: platform)[:ok] && ABIS.include?(minor)
        message += ". Bundler installed the platform-independent gem: run `bundle lock --add-platform #{key}`, " \
                   "then `bundle install`"
      end
      raise LoadError, message
    end

    def refuse_other_build_platform(recorded, platform)
      built = recorded.nil? ? UNRECORDED : recorded.to_s
      return if built == Platform.here(platform)

      raise LoadError, "techycorp-nmax: this gem's native extension is built for #{built}; this is " \
                       "#{Platform.named(platform)}"
    end

    # The bundle's file name on `platform`, or the refusal of a platform nmax doesn't build for.
    def bundle_name(platform)
      target = Platform.target(ruby_platform: platform)
      raise LoadError, target[:message] unless target[:ok]

      target[:bundle]
    end

    def refuse_missing(minor, dir)
      unless ABIS.include?(minor)
        shipped = "#{ABIS[0..-2].join(', ')} and #{ABIS[-1]}"
        raise LoadError, "techycorp-nmax ships native extensions for Ruby #{shipped}; this is Ruby #{minor}"
      end
      raise LoadError, "techycorp-nmax: no native extension for Ruby #{minor} in #{dir}; reinstall the gem"
    end

    # A local build records the one ABI it was compiled for (scripts/compile.rb).
    def refuse_local_abi(build, minor, dir)
      abis = Array(build["abis"])
      return if abis.include?(minor)
      if abis.empty?
        raise LoadError, "techycorp-nmax: the local build in #{dir} records no Ruby ABI, and this is Ruby #{minor}; " \
                         "rebuild it"
      end

      raise LoadError, "techycorp-nmax: the local build in #{dir} is for Ruby #{abis.join(', ')}, but this is " \
                       "Ruby #{minor}; rebuild it"
    end

    # build.json's object, or nil when it can't be read, parsed, or isn't an object.
    def try_read_build(path)
      build = JSON.parse(File.read(path))
      build.is_a?(Hash) ? build : nil
    rescue SystemCallError, JSON::ParserError
      nil
    end

    def read_build(path)
      try_read_build(path) or raise LoadError, "techycorp-nmax: can't read #{path}; reinstall the gem"
    end

    def check_native(loaded, build)
      unless loaded[:version] == build["version"]
        refuse_mismatch("the native extension is version #{loaded[:version]}, but build.json records " \
                        "#{build['version']}")
      end
      return if loaded[:commit] == build["commit"]

      refuse_mismatch("the native extension was built from #{loaded[:commit]}, but build.json records " \
                      "#{build['commit']}")
    end

    def refuse_mismatch(what)
      raise LoadError, "techycorp-nmax: #{what}; reinstall the gem"
    end
  end
end
