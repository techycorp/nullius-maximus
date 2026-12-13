# frozen_string_literal: true

# The native-library checks of scripts/release/artifact-check (P2's plan,
# 2.8), with the gem build's own readers: an ELF file through scripts/elf.rb
# (the libraries it links, its glibc floor and its machine), a Mach-O file
# through the gem build's otool readers (GemBuild.foreign_libraries and
# GemBuild.minos: system libraries only, minos at most <minos>) and lipo (its
# architectures, exactly <arch>). No path scan, unlike
# GemBuild.bundle_problems: artifact-check runs scripts/path-check itself,
# with every build root. Each argument names
# one file:
#   elf:<machine>:<glibc floor>:<path>   (machine x86_64 or aarch64)
#   macho:<arch>:<minos>:<path>          (arch arm64 or x86_64)
# Prints each problem on stderr; exit 1 if there is any, 2 on a bad argument.
#
# Usage: ruby bindings/ruby/scripts/native_check.rb SPEC...

require "open3"
require_relative "elf"
require_relative "gem_build"

module NativeCheck
  module_function

  def usage!(message)
    warn "native-check: #{message}"
    exit 2
  end

  def elf_problems(machine, floor, path)
    problems = Elf.problems(path, glibc_floor: floor)
    bytes = File.binread(path)
    return problems unless Elf.elf64le?(bytes)

    built = Elf.machine(bytes)
    built == machine ? problems : problems + ["#{path} is built for #{built}, not #{machine}"]
  end

  def macho_problems(minos, path)
    foreign = GemBuild.foreign_libraries(path).map { |lib| "#{path} links #{lib}, outside /usr/lib/ and /System/" }
    found = GemBuild.minos(path)
    return foreign + ["#{path} has no LC_BUILD_VERSION minos"] if found.nil?
    return foreign unless Gem::Version.new(found) > Gem::Version.new(minos)

    foreign + ["#{path} needs macOS #{found} (minos), above #{minos}"]
  end

  def arch_problems(arch, path)
    archs, status = Open3.capture2e("lipo", "-archs", path)
    return ["#{path}: lipo can't read its architectures: #{archs.strip}"] unless status.success?

    archs.strip == arch ? [] : ["#{path} is built for #{archs.strip}, not #{arch}"]
  end

  ELF = /\Aelf:(?<machine>x86_64|aarch64):(?<floor>\d+\.\d+):(?<path>.+)\z/
  MACHO = /\Amacho:(?<arch>arm64|x86_64):(?<minos>\d+\.\d+):(?<path>.+)\z/

  def problems(spec)
    if (elf = ELF.match(spec))
      elf_problems(elf[:machine], elf[:floor], elf[:path])
    elsif (macho = MACHO.match(spec))
      macho_problems(macho[:minos], macho[:path]) + arch_problems(macho[:arch], macho[:path])
    else
      usage!("#{spec}: not elf:<machine>:<floor>:<path> or macho:<arch>:<minos>:<path>")
    end
  end
end

if $PROGRAM_NAME == __FILE__
  NativeCheck.usage!("usage: native_check.rb SPEC...") if ARGV.empty?
  found = ARGV.flat_map { |spec| NativeCheck.problems(spec) }
  found.each { |p| warn p }
  exit(found.empty? ? 0 : 1)
end
