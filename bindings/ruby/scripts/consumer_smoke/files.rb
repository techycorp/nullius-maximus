# frozen_string_literal: true

require "fileutils"

module ConsumerSmoke
  # The throwaway consumer's spec files: the README's toy geocoder with a
  # green claim and its red twin, a claim whose real tier asks the local
  # server named by SMOKE_URL, and tokio's source claim (the dogfood's quotes
  # at a pinned commit).
  module Files
    GEO = <<~RUBY
      module GeoSupport
        Geo = Struct.new(:kind) do
          def geocode(address)
            raise "connection refused" if kind == :down

            kind == :always_zero || address == "nowhere" ? "ZERO_RESULTS" : "OK"
          end
        end

        GEO = Nmax.subject(about: "toy:geocoder", real: -> { Geo.new(:faithful) }, unreachable: -> { Geo.new(:down) })
        FAITHFUL_GEO = Nmax.stand_in(GEO, :faithful_geo) { Geo.new(:faithful) }
        FAITHFUL_TOO = Nmax.stand_in(GEO, :faithful_too) { Geo.new(:faithful) }
        ALWAYS_ZERO_GEO = Nmax.stand_in(GEO, :always_zero_geo) { Geo.new(:always_zero) }
      end
    RUBY

    LOCAL = <<~RUBY
      require "net/http"

      module LocalSupport
        Status = Struct.new(:answer)
        LOCAL = Nmax.subject(about: "smoke:local-server",
                             real: -> { Status.new(Net::HTTP.get(URI(ENV.fetch("SMOKE_URL")))) },
                             unreachable: -> { Status.new("down") })
        UP = Nmax.stand_in(LOCAL, :up) { Status.new("up") }
        DOWN = Nmax.perturbation(LOCAL, :down) { |_real| Status.new("down") }
      end

      Nmax.claim(LocalSupport::LOCAL, :answers_up,
                 statement: "the local server answers up",
                 scope: "a server this smoke run spawned",
                 version: :any,
                 control: :none,
                 faithful: [LocalSupport::UP],
                 fails_if: [LocalSupport::DOWN]) do |s, t|
        t.asserting { expect(s.answer).to eq("up") }
      end
    RUBY

    SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74"
    SOURCE_CLAIM = <<~RUBY.freeze
      ONESHOT = "https://github.com/tokio-rs/tokio/blob/#{SHA}/tokio/src/sync/oneshot.rs"

      Nmax.source(:oneshot_sender_doc,
                  about: "github:tokio-rs/tokio",
                  statement: "a tokio oneshot Sender is the producer's handle, and send takes it by value",
                  scope: "tokio's source at one commit, quoted by a smoke consumer",
                  version: Nmax.exact("#{SHA}"),
                  sources: [
                    { url: ONESHOT, quote: "The `Sender` handle is used by the producer to send the value." },
                    { url: ONESHOT, quote: "pub fn send(mut self, t: T) -> Result<(), T> {" }
                  ])
    RUBY

    module_function

    def geo_claim(name, wrong)
      <<~RUBY
        Nmax.claim(GeoSupport::GEO, :#{name},
                   statement: "a known address returns OK",
                   scope: "a toy subject in this test process: no real subject",
                   version: :any,
                   control: :none,
                   faithful: [GeoSupport::FAITHFUL_GEO],
                   fails_if: [GeoSupport::#{wrong}]) do |g, t|
          status = g.geocode("1600 Amphitheatre Parkway")
          t.asserting { expect(status).to eq("OK") }
        end
      RUBY
    end

    def write(app)
      {
        ".rspec" => "--require spec_helper\n",
        "spec/spec_helper.rb" => "require \"nmax/rspec\"\nrequire_relative \"support/geo\"\n",
        "spec/support/geo.rb" => GEO,
        "spec/geo_spec.rb" => geo_claim(:known_address, "ALWAYS_ZERO_GEO"),
        "red/geo_red_spec.rb" => geo_claim(:known_address_red, "FAITHFUL_TOO"),
        "spec/local_real_spec.rb" => LOCAL,
        "spec/source_spec.rb" => SOURCE_CLAIM
      }.each do |path, text|
        FileUtils.mkdir_p(File.dirname(File.join(app, path)))
        File.write(File.join(app, path), text)
      end
    end
  end
end
