# frozen_string_literal: true

require "fileutils"
require "open3"
require "rbconfig"
require "rubygems/package"
require "tmpdir"

# Installs and inspects gems in throwaway GEM_HOMEs, each in a spawned `gem`
# outside this run's Bundler. Used by gem_files_spec.rb.
module GemChecks
  module_function

  # The environment from before this run's Bundler, if Bundler is loaded.
  def unbundled_env
    defined?(Bundler) ? Bundler.unbundled_env : ENV.to_h
  end

  # The cached .gem files of this run's rspec-support and rspec-core, in that
  # order: the gem's runtime dependency and its own.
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
  # `home`.
  def local_install(gem, home, deps: rspec_core_gems)
    FileUtils.mkdir_p(home)
    env = unbundled_env.merge("GEM_HOME" => home, "GEM_PATH" => home)
    Dir.mktmpdir("nmax-local-gems-") do |local|
      FileUtils.cp(deps, local)
      out, status = Open3.capture2e(env, File.join(RbConfig::CONFIG["bindir"], "gem"), "install", "--local",
                                    "--no-document", "--install-dir", home, gem, chdir: local, unsetenv_others: true)
      raise "gem install --local #{File.basename(gem)} failed:\n#{out}" unless status.success?
    end
    home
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
