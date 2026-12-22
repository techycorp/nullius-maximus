# frozen_string_literal: true

require "fileutils"
require "rbconfig"
require "rubygems/package"
require "tmpdir"

require_relative "bounded_capture"

# Installs and inspects gems in throwaway GEM_HOMEs, each in a spawned `gem`
# outside this run's Bundler. Used by gem_files_spec.rb.
module GemChecks
  module_function

  # The environment from before this run's Bundler, if Bundler is loaded.
  def unbundled_env
    defined?(Bundler) ? Bundler.unbundled_env : ENV.to_h
  end

  # The cached .gem files of this run's rspec-support (rspec-core's own
  # dependency) and rspec-core (the gem's runtime dependency).
  def rspec_core_gems
    %w[rspec-support rspec-core].map do |name|
      file = Gem.loaded_specs.fetch(name).cache_file
      raise "no cached #{name} gem at #{file}" unless File.file?(file)

      file
    end
  end

  # `gem install --local` of the .gem file at `gem` into `home`, with GEM_PATH
  # holding only `home`, run in a directory holding only copies of the .gem
  # files `deps`, where `--local` finds the dependencies it installs; returns
  # `home`. `flags` go to `gem install`.
  def local_install(gem, home, deps: rspec_core_gems, flags: [])
    FileUtils.mkdir_p(home)
    env = unbundled_env.merge("GEM_HOME" => home, "GEM_PATH" => home)
    Dir.mktmpdir("nmax-local-gems-") do |local|
      FileUtils.cp(deps, local)
      out, status = BoundedCapture.capture2e(env, File.join(RbConfig::CONFIG["bindir"], "gem"), "install", "--local",
                                             "--no-document", "--install-dir", home, *flags, gem,
                                             chdir: local, unsetenv_others: true, limit: BoundedCapture::BUILD_LIMIT)
      raise "gem install --local #{File.basename(gem)} failed:\n#{out}" unless status.success?
    end
    home
  end

  # `bundle install --local` in `dir`/app of a Gemfile naming only
  # techycorp-nmax, against the gems installed in `home`, with Bundler's
  # home, config and cache inside `dir`: [output, status, the Gemfile.lock's
  # text or nil].
  def bundle_install_local(dir, home)
    app = File.join(dir, "app")
    FileUtils.mkdir_p([app, File.join(dir, "home")])
    File.write(File.join(app, "Gemfile"), "source \"https://rubygems.org\"\ngem \"techycorp-nmax\"\n")
    env = unbundled_env.merge("GEM_HOME" => home, "GEM_PATH" => home, "HOME" => File.join(dir, "home"),
                              "BUNDLE_USER_HOME" => File.join(dir, "bundle-user"),
                              "BUNDLE_APP_CONFIG" => File.join(dir, "bundle-config"))
    out, status = BoundedCapture.capture2e(env, File.join(RbConfig::CONFIG["bindir"], "bundle"), "install", "--local",
                                           chdir: app, unsetenv_others: true, limit: BoundedCapture::BUILD_LIMIT)
    lock = File.join(app, "Gemfile.lock")
    [out, status, File.exist?(lock) ? File.read(lock) : nil]
  end

  # The full names of the gems installed in `home`.
  def installed(home)
    Dir.children(File.join(home, "specifications")).map { |f| f.delete_suffix(".gemspec") }.sort
  end

  # The files an install compiled into `home`'s extensions dir.
  def compiled_extensions(home)
    Dir.glob(File.join(home, "extensions", "**", "*")).select { |f| File.file?(f) }
  end

  # A gem with a trivial C extension, built in `dir`; returns its path.
  def c_extension_fixture(dir)
    FileUtils.mkdir_p(File.join(dir, "ext", "cext"))
    File.write(File.join(dir, "ext", "cext", "extconf.rb"), "require \"mkmf\"\ncreate_makefile(\"cext\")\n")
    File.write(File.join(dir, "ext", "cext", "cext.c"), "void Init_cext(void) {}\n")
    spec = Gem::Specification.new do |s|
      s.name = "nmax-cext-fixture"
      s.version = "0.0.1"
      s.summary = "a trivial C extension"
      s.authors = ["nmax tests"]
      s.files = %w[ext/cext/extconf.rb ext/cext/cext.c]
      s.extensions = ["ext/cext/extconf.rb"]
    end
    Dir.chdir(dir) { File.join(dir, Gem::Package.build(spec)) }
  end
end
