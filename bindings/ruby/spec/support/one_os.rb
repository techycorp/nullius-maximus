# frozen_string_literal: true

# The spec files that apply to one OS only, left out on the other by design
# (the archive's linux-gate plan, "The Linux CI gate"), each with its reason.
# .rspec adds the other OS's files to its exclude pattern (ERB, read before
# rspec gathers the files), never replacing it (row 28); paths are relative to
# spec/, as the pattern's are. spec/unit/one_os_spec.rb holds the list.
module OneOs
  FILES = [
    { file: "integration/gem_files_spec.rb", os: "darwin",
      reason: "builds the darwin gem (nmax.bundle); the Linux platform gems come with P2 (rb-sys-dock)" },
    { file: "integration/bundle_checks_spec.rb", os: "darwin",
      reason: "Mach-O checks (otool, -mmacosx-version-min); the ELF checks (readelf, NEEDED) come with P2" }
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
