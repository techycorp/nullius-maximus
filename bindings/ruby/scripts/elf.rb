# frozen_string_literal: true

# The Linux bundle's checks (P2's plan, 2.5), read from the ELF file itself
# (no readelf): the libraries it links (DT_NEEDED in .dynamic) are only
# glibc's own (Rust's linux-gnu std links librt and libutil too) and
# libgcc_s, and the symbol versions it needs from them
# (.gnu.version_r) are at or below the glibc floor of the image it was built
# in. Reads 64-bit little-endian ELF only (x86_64 and aarch64), through the
# section headers.
module Elf
  SYSTEM = /\A(libc\.so\.6|libm\.so\.6|libpthread\.so\.0|libdl\.so\.2|librt\.so\.1|libutil\.so\.1|
              libgcc_s\.so\.1|ld-linux-(x86-64|aarch64)\.so\.[12])\z/x
  SYSTEM_NAMES = "libc, libm, libpthread, libdl, librt, libutil, libgcc_s and ld-linux"
  MACHINES = { 62 => "x86_64", 183 => "aarch64" }.freeze
  SHT_DYNAMIC = 6
  SHT_GNU_VERNEED = 0x6ffffffe
  DT_NEEDED = 1

  module_function

  def elf64le?(bytes)
    bytes.bytesize >= 64 && bytes.byteslice(0, 4) == "\x7FELF".b && bytes.getbyte(4) == 2 && bytes.getbyte(5) == 1
  end

  # e_machine by name: x86_64 (62) or aarch64 (183), else "machine <n>".
  def machine(bytes)
    number = bytes.unpack1("@18S<")
    MACHINES.fetch(number, "machine #{number}")
  end

  # Each section header as { type:, offset:, size:, link:, info: }.
  def sections(bytes)
    shoff, = bytes.unpack("@40Q<")
    shentsize, shnum = bytes.unpack("@58S<S<")
    (0...shnum).map do |i|
      _name, type, _flags, _addr, offset, size, link, info = bytes.unpack("@#{shoff + (i * shentsize)}L<L<Q<Q<Q<Q<L<L<")
      { type: type, offset: offset, size: size, link: link, info: info }
    end
  end

  # The NUL-terminated string at `index` in the string table `table`.
  def string(bytes, table, index)
    bytes.byteslice(table[:offset] + index, table[:size] - index).unpack1("Z*")
  end

  # The DT_NEEDED libraries, in order.
  def needed(bytes)
    all = sections(bytes)
    all.select { |s| s[:type] == SHT_DYNAMIC }.flat_map do |dynamic|
      (0...(dynamic[:size] / 16)).filter_map do |i|
        tag, value = bytes.unpack("@#{dynamic[:offset] + (i * 16)}q<Q<")
        string(bytes, all[dynamic[:link]], value) if tag == DT_NEEDED
      end
    end
  end

  # Every version name needed from any library (.gnu.version_r), in order.
  def versions(bytes)
    all = sections(bytes)
    all.select { |s| s[:type] == SHT_GNU_VERNEED }.flat_map do |verneed|
      need_versions(bytes, verneed, all[verneed[:link]])
    end
  end

  def need_versions(bytes, verneed, strings)
    at = verneed[:offset]
    (0...verneed[:info]).flat_map do
      _version, count, _file, aux, nxt = bytes.unpack("@#{at}S<S<L<L<L<")
      names = aux_names(bytes, at + aux, count, strings)
      at += nxt
      names
    end
  end

  def aux_names(bytes, offset, count, strings)
    (0...count).map do
      _hash, _flags, _other, name, nxt = bytes.unpack("@#{offset}L<S<S<L<L<")
      offset += nxt
      string(bytes, strings, name)
    end
  end

  # Why the ELF bundle at `path` can't ship: a library outside the system's, or
  # a glibc version above `glibc_floor`. Empty when it can.
  def problems(path, glibc_floor:)
    bytes = File.binread(path)
    return ["#{path} isn't a 64-bit little-endian ELF file"] unless elf64le?(bytes)

    foreign = needed(bytes).grep_v(SYSTEM).map { |lib| "#{path} links #{lib}, outside #{SYSTEM_NAMES}" }
    highest = versions(bytes).grep(/\AGLIBC_\d/).max_by { |v| Gem::Version.new(v.delete_prefix("GLIBC_")) }
    if highest && Gem::Version.new(highest.delete_prefix("GLIBC_")) > Gem::Version.new(glibc_floor)
      foreign << "#{path} needs #{highest}, above the floor #{glibc_floor}"
    end
    foreign
  end
end
