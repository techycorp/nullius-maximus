# frozen_string_literal: true

# The native-library checks of scripts/release/artifact-check (P2's plan,
# 2.8), with the gem build's own readers: an ELF file through scripts/elf.rb
# (the libraries it links, its glibc floor and its machine), a Mach-O file
# through GemBuild.bundle_problems (otool: system libraries only, and its
# minos). Each argument names one file:
#   elf:<machine>:<glibc floor>:<path>   (machine x86_64 or aarch64)
#   macho:<minos>:<path>
# Prints each problem on stderr; exit 1 if there is any, 2 on a bad argument.
#
# Usage: ruby bindings/ruby/scripts/native_check.rb SPEC...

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

  ELF = /\Aelf:(?<machine>x86_64|aarch64):(?<floor>\d+\.\d+):(?<path>.+)\z/
  MACHO = /\Amacho:(?<minos>\d+\.\d+):(?<path>.+)\z/

  def problems(spec)
    if (elf = ELF.match(spec))
      elf_problems(elf[:machine], elf[:floor], elf[:path])
    elsif (macho = MACHO.match(spec))
      GemBuild.bundle_problems(macho[:path], macho[:minos])
    else
      usage!("#{spec}: not elf:<machine>:<floor>:<path> or macho:<minos>:<path>")
    end
  end
end

if $PROGRAM_NAME == __FILE__
  NativeCheck.usage!("usage: native_check.rb SPEC...") if ARGV.empty?
  found = ARGV.flat_map { |spec| NativeCheck.problems(spec) }
  found.each { |p| warn p }
  exit(found.empty? ? 0 : 1)
end
