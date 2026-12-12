# frozen_string_literal: true

# The spec files that apply to one OS only, left out on the other by design
# (the archive's linux-gate plan, "The Linux CI gate"), each with its reason.
# .rspec adds the other OS's files to its exclude pattern (ERB, read before
# rspec gathers the files), never replacing it (row 28); paths are relative to
# spec/, as the pattern's are. spec/unit/one_os_spec.rb holds the list.
module OneOs
  FILES = [
    { file: "integration/bundle_checks_spec.rb", os: "darwin",
      reason: "Mach-O checks (otool, -mmacosx-version-min) on the local build and fixture dylibs" },
    { file: "integration/elf_checks_spec.rb", os: "linux",
      reason: "the ELF checks on the local build, lib/nmax/nmax.so, which only Linux compiles" }
  ].freeze

  module_function

  # The files of `list` kept to an OS other than `host_os` (Gem::Platform's os).
  def left_out(list, host_os)
    list.reject { |e| e[:os] == host_os }.map { |e| e[:file] }
  end

  # `pattern` with `files` added, comma-separated as rspec reads it.
  def with_left_out(pattern, files)
    [pattern, *files].reject(&:empty?).join(", ")
  end
end
