# frozen_string_literal: true

# Writes minimal ELF64 little-endian shared objects for the ELF checks' specs:
# section headers only (no program headers or code), holding what the checks
# read: .dynstr, .dynamic (DT_NEEDED entries) and .gnu.version_r (the versions
# needed of each library). Enough for a reader that walks the section headers,
# as the checks do; not loadable.
module ElfFixture
  SHT_STRTAB = 3
  SHT_DYNAMIC = 6
  SHT_GNU_VERNEED = 0x6ffffffe
  DT_NEEDED = 1
  HEADER = 64
  SECTION = 64

  module_function

  # The bytes of an ELF linking `needed` (sonames), with `versions` (soname =>
  # version names, e.g. "libc.so.6" => ["GLIBC_2.17"]) in .gnu.version_r.
  def bytes(needed:, versions: {}, machine: 62)
    strings = StringTable.new
    dynamic = needed.map { |name| [DT_NEEDED, strings.add(name)].pack("q<Q<") }.join + [0, 0].pack("q<Q<")
    verneed = verneed_bytes(versions, strings)
    sections = [["", 0, "", 0, 0], [".dynstr", SHT_STRTAB, strings.bytes, 0, 0],
                [".dynamic", SHT_DYNAMIC, dynamic, 1, 0],
                [".gnu.version_r", SHT_GNU_VERNEED, verneed, 1, versions.size]]
    layout(sections, machine)
  end

  def verneed_bytes(versions, strings)
    versions.each_with_index.map do |(file, names), i|
      last_need = i == versions.size - 1
      need = [1, names.size, strings.add(file), 16, last_need ? 0 : 16 + (16 * names.size)].pack("S<S<L<L<L<")
      auxes = names.each_with_index.map do |name, j|
        [0, 0, 0, strings.add(name), j == names.size - 1 ? 0 : 16].pack("L<S<S<L<L<")
      end
      need + auxes.join
    end.join
  end

  # The file: header, then each section's data, then .shstrtab, then the section headers.
  def layout(sections, machine)
    names = StringTable.new
    body = +""
    placed = sections.map do |name, type, data, link, info|
      offset = HEADER + body.bytesize
      body << data
      [names.add(name), type, offset, data.bytesize, link, info]
    end
    shstrtab_name = names.add(".shstrtab")
    placed << [shstrtab_name, SHT_STRTAB, HEADER + body.bytesize, names.bytes.bytesize, 0, 0]
    body << names.bytes
    shoff = HEADER + body.bytesize
    header(shoff, placed.size, placed.size - 1, machine) + body + placed.map { |s| section_header(s) }.join
  end

  # e_machine `machine`: 62 x86_64, 183 aarch64.
  def header(shoff, shnum, shstrndx, machine)
    ident = "\x7FELF".b + [2, 1, 1, 0].pack("C4") + ("\0" * 8)
    ident + [3, machine, 1, 0, 0, shoff, 0, HEADER, 0, 0, SECTION, shnum, shstrndx].pack("S<S<L<Q<Q<Q<L<S<S<S<S<S<S<")
  end

  # One section header from [name offset, type, file offset, size, link, info].
  def section_header(section)
    name, type, offset, size, link, info = section
    [name, type, 0, 0, offset, size, link, info, 1, 0].pack("L<L<Q<Q<Q<Q<L<L<Q<Q<")
  end

  # A string table: offset 0 holds the empty string; `add` returns a string's offset.
  class StringTable
    def initialize
      @bytes = +"\0"
      @offsets = { "" => 0 }
    end

    def add(string)
      @offsets[string] ||= @bytes.bytesize.tap { @bytes << string << "\0" }
    end

    attr_reader :bytes
  end
end
