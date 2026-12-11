# frozen_string_literal: true

module Nmax
  # The platforms nmax builds a native extension for, and each one's bundle
  # file name (the archive's linux-gate plan, F3; Q119 a). The loader and
  # the gem build pick through `target`. The name comes from the platform, not
  # RbConfig's DLEXT. Written for Ruby 3.0 syntax, as the loader is.
  module Platform
    # [cpu, os, bundle file name]; the key is "<cpu>-<os>". Linux rows are
    # glibc's: musl is refused.
    ROWS = [%w[arm64 darwin nmax.bundle], %w[aarch64 linux nmax.so], %w[x86_64 linux nmax.so]].freeze
    KEYS = ROWS.map { |cpu, os, _| "#{cpu}-#{os}" }.freeze

    module_function

    # `<cpu>-<os>` of `ruby_platform`, as Gem::Platform splits it.
    def here(ruby_platform)
      gem_platform = Gem::Platform.new(ruby_platform)
      "#{gem_platform.cpu}-#{gem_platform.os}"
    end

    def musl?(ruby_platform)
      Gem::Platform.new(ruby_platform).version == "musl"
    end

    # How a refusal names `ruby_platform`: `<cpu>-<os>`, then `-musl` on musl.
    def named(ruby_platform)
      musl?(ruby_platform) ? "#{here(ruby_platform)}-musl" : here(ruby_platform)
    end

    # `{ ok: true, key:, bundle: }` for a platform nmax builds for, else
    # `{ ok: false, message: }` naming it.
    def target(ruby_platform:)
      key = here(ruby_platform)
      row = ROWS.find { |cpu, os, _| "#{cpu}-#{os}" == key } unless musl?(ruby_platform)
      return { ok: false, message: refusal(ruby_platform) } unless row

      { ok: true, key: key, bundle: row[2] }
    end

    def refusal(ruby_platform)
      "techycorp-nmax builds native extensions for #{KEYS[0..-2].join(', ')} and #{KEYS[-1]} only; " \
        "this is #{named(ruby_platform)}"
    end
  end
end
