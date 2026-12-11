# frozen_string_literal: true

require "monitor"
require_relative "errors"
require_relative "records"
require_relative "shape"

module Nmax
  # Where a declaration is evaluated, and what that makes it
  # (the archive's ruby-wrapper plan, "Registration"). Every
  # declaration is keyed by its site (the first frame outside nmax, by its
  # file's realpath, and the line), its kind and its ID. A second evaluation
  # from the same key with the same plain data and blocks from the same
  # places gives the first object back; with others it is refused. A site
  # with no real file is refused. Under nmax/rspec (`Registration.rspec`),
  # declarations are also refused while an example runs and after loading
  # ended, and a claim, source claim or assumption defines its top-level
  # group when first declared.
  module Registration
    # nmax's own lib/: frames here aren't a declaration's site.
    LIB = "#{File.expand_path('..', __dir__)}/".freeze

    # A declaration's site: its path as evaluated, the file's realpath and the line.
    class Site
      attr_reader :path, :realpath, :line

      def initialize(path, realpath, line)
        @path = path
        @realpath = realpath
        @line = line
        freeze
      end

      def to_s
        "#{path}:#{line}"
      end
    end

    # A registered declaration.
    Entry = Struct.new(:fingerprint, :made, :kind, :site, :label)

    # The kinds that define an RSpec group: something runs them, so each
    # needs nmax/rspec or nmax/runner.
    GROUPED = %i[claim source assumption].freeze

    @entries = {}
    @lock = Monitor.new
    @rspec = nil
    @runner = false
    @unclaimed = []

    class << self
      # The RSpec side (nmax/rspec): `refusal(label)` gives why no
      # declaration may be made now, or nil; `define(kind, record, site,
      # label)` defines a claim's, source claim's or assumption's group.
      attr_reader :rspec

      # Installs the RSpec side, defining the groups of the declarations
      # made before it, in their order.
      def attach(rspec)
        @lock.synchronize do
          @rspec = rspec
          @unclaimed.clear
          @entries.each_value { |e| rspec.define(e.kind, e.made, e.site, e.label) if GROUPED.include?(e.kind) }
        end
      end

      # Whether nmax/runner is loaded, so `Nmax.run_claim` can run a claim
      # declared without nmax/rspec.
      attr_accessor :runner

      # The site of the declaration whose frames are `locations`, once
      # nothing refuses a declaration being made now, there.
      def site(label, locations)
        refusal = rspec&.refusal(label)
        raise DeclarationError, refusal if refusal

        frame = locations.find { |l| !(l.absolute_path || l.path).start_with?(LIB) }
        path = frame.absolute_path || frame.path
        unless File.file?(path)
          raise DeclarationError,
                "#{label}: declared at #{path}:#{frame.lineno}, which isn't a file; declare it in a file"
        end

        Site.new(path, File.realpath(path), frame.lineno)
      end

      # The object declared at `site` as `kind` `id` with this fingerprint:
      # the first one made there, or a new one from the block.
      def enter(site, kind, id, fingerprint, label)
        key = [site.realpath, site.line, kind, id]
        @lock.synchronize do
          if (entry = @entries[key])
            return entry.made if entry.fingerprint == fingerprint

            raise DeclarationError, "#{label}: #{site} declared it before with other options or blocks; one ID " \
                                    "from one line declares one thing (give each its own ID)"
          end
          unclaimed(label, site) if GROUPED.include?(kind) && !rspec && !runner
          made = yield
          rspec&.define(kind, made, site, label) if GROUPED.include?(kind)
          @entries[key] = Entry.new(fingerprint, made, kind, site, label)
          made
        end
      end

      # A claim, source claim or assumption declared with neither nmax/rspec
      # nor nmax/runner loaded: nothing would run it (RB3's gap). Under
      # RSpec, before its suite starts, the run is refused in a
      # `before(:suite)` hook unless nmax/rspec loads by then and attaches
      # it, naming only nmax/rspec (under RSpec, nmax/runner would leave the
      # claim unrun); elsewhere the declaration is refused here.
      def unclaimed(label, site)
        unless defined?(::RSpec::Core) && !::RSpec.current_example
          raise DeclarationError, "#{label}: declared at #{site} with neither nmax/rspec nor nmax/runner loaded, " \
                                  "so nothing would run it; require \"nmax/rspec\" in spec_helper (RSpec runs it) " \
                                  "or \"nmax/runner\" (Nmax.run_claim runs it) first"
        end

        ::RSpec.configure { |c| c.before(:suite) { Registration.refuse_unclaimed! } } if @unclaimed.empty?
        @unclaimed << "#{label}: declared at #{site} with nmax/rspec not loaded, so RSpec would never run it; " \
                      "require \"nmax/rspec\" in spec_helper, before the spec files load"
      end

      def refuse_unclaimed!
        raise DeclarationError, @unclaimed.join("\n") unless @unclaimed.empty?
      end

      # What makes two evaluations of a declaration the same: its plain
      # data, each block by where it was written, each declaration it names
      # by its key, and any other object by its class and its instance
      # variables' fingerprints (a service object configured alike is the
      # same; an object reached again inside itself is marked, not followed).
      def fingerprint(value, seen = [])
        case value
        when Hash then [:hash, value.map { |k, v| [fingerprint(k, seen), fingerprint(v, seen)] }]
        when Array then [:array, value.map { |v| fingerprint(v, seen) }]
        when Proc then [:proc, written_at(value.source_location), value.lambda?]
        when Method then [:method, value.owner, value.name, object(value.receiver, seen)]
        when Exact then [:exact, value.values]
        when Subject, StandIn, OwnStandIn, Perturbation, Claim, Assumption, SourceClaim then [:declared, value.key]
        when String, Symbol, Integer, Float, NilClass, TrueClass, FalseClass then value
        else object(value, seen)
        end
      end

      # A block's source location, its file by realpath, as sites are keyed.
      def written_at(location)
        path, *rest = location
        [path && File.file?(path) ? File.realpath(path) : path, *rest]
      end

      KERNEL_IVARS = Kernel.instance_method(:instance_variables)
      KERNEL_IVAR = Kernel.instance_method(:instance_variable_get)
      KERNEL_ID = Kernel.instance_method(:object_id)

      # An object by its class and its instance variables, read without
      # calling its own methods; a Module is itself; a BasicObject is its identity.
      def object(value, seen)
        return [:object, BasicObject, value.__id__] unless Kernel === value # rubocop:disable Style/CaseEquality
        return value if Module === value # rubocop:disable Style/CaseEquality

        id = KERNEL_ID.bind_call(value)
        return [:seen, seen.index(id)] if seen.include?(id)

        inside = seen + [id]
        ivars = KERNEL_IVARS.bind_call(value).sort.map { |n| [n, fingerprint(KERNEL_IVAR.bind_call(value, n), inside)] }
        [:object, Shape::KERNEL_CLASS.bind_call(value), ivars]
      end
    end
  end
end
