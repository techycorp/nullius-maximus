# frozen_string_literal: true

require "tmpdir"
require_relative "../support/raw_server"
require_relative "../support/test_bundle"

TestBundle.load!

# A source claim's real tier through the binding (RB9; TS T7's
# source-real.test.ts), against a spawned local HTTP server, by the test
# bundle's `source_real_local`, which runs `source_real`'s code (its two
# steps with the GVL released) with a local fetcher: http allowed, no proxy,
# GitHub raw fetches moved to the server. The sequencing is the Rust claim's
# (`nmax-source`). Called with plain data, not through `Nmax.source`.
RSpec.describe "NmaxTest::Native.source_real_local", :test_bundle do
  sha = "d64421a1fcd56d17b6a6347935246fbd22052b74"
  header = "quota exhaustion is refused\n  scope: a toy page served in this test process\n  version: any"
  docs = {
    "/o/r/#{sha}/src/x.rs" => { status: 200, type: "text/plain; charset=utf-8", body: "one\ntwo three\nfour\nfive" },
    "/docs" => { status: 200, type: "text/html; charset=utf-8",
                 body: "<html><body><p>over your quota</p></body></html>" },
    "/moved" => { status: 302, location: "/docs" }
  }
  define_method(:sha) { sha }
  define_method(:header) { header }
  define_method(:docs) { docs }

  def claim_of(id, sources)
    { id: id, about: "toy:docs",
      header: { stated: { kind: :statement, statement: "quota exhaustion is refused" },
                scope: "a toy page served in this test process", version: { kind: :any }, depends_on: [] },
      sources: sources }
  end

  # A directory in no git repository, so no own repo refuses anything.
  around do |example|
    Dir.mktmpdir("nmax-rb9-") do |dir|
      @dir = dir
      example.run
    ensure
      @server&.stop
    end
  end

  def serve(routes)
    @server = RawServer.start(routes)
  end

  it "prints the block: each URL as written, fetched and redirected, its quote, and a GitHub file's lines as a " \
     "#L anchor" do
    site = serve(docs)
    blob = "https://github.com/o/r/blob/#{sha}/src/x.rs"
    claim = claim_of("geo_docs", [{ url: blob, quote: "three four" },
                                  { url: site.url("/moved"), quote: "over your quota" }])
    judged = NmaxTest::Native.source_real_local(claim, @dir, site.url(""))
    expect(judged[:block]).to eq(
      ["nmax: geo_docs: #{header}",
       "  source 1: #{blob}",
       "    fetched as #{site.url("/o/r/#{sha}/src/x.rs")}",
       '    quote: "three four"',
       "    found once, at #{blob}#L2-L3",
       "  source 2: #{site.url('/moved')}",
       "    redirected to #{site.url('/docs')}",
       '    quote: "over your quota"',
       "    found once"].join("\n")
    )
    expect([judged[:green], judged[:failure]]).to eq([true, nil])
  end

  it "is red with the header and each failing source's reason when a quote isn't on its page" do
    site = serve(docs)
    claim = claim_of("geo_docs", [{ url: site.url("/docs"), quote: "over your quota" },
                                  { url: site.url("/docs"), quote: "under your quota" }])
    judged = NmaxTest::Native.source_real_local(claim, @dir, site.url(""))
    expect(judged[:green]).to be(false)
    expect(judged[:failure]).to eq(
      "#{header}\nthe claim's evidence doesn't hold:\n  the real system: needs a pass, got an assertion failure " \
      "(#{site.url('/docs')}: quote not found: \"under your quota\")"
    )
    expect(judged[:block]).to include("  source 2: #{site.url('/docs')}\n    quote: \"under your quota\"\n    " \
                                      "quote not found")
  end

  it "fetches a URL once per process, across claims" do
    site = serve("/once" => { status: 200, type: "text/plain", body: "the words, once" })
    first = NmaxTest::Native.source_real_local(claim_of("first", [{ url: site.url("/once"), quote: "the words" }]),
                                               @dir, site.url(""))
    second = NmaxTest::Native.source_real_local(claim_of("second", [{ url: site.url("/once"), quote: "once" }]),
                                                @dir, site.url(""))
    expect([first[:green], second[:green]]).to eq([true, true])
    expect(site.stop).to eq("/once" => 1)
  end

  it "raises NmaxTest::Error with read.rs's text for a claim missing a key" do
    expect { NmaxTest::Native.source_real_local({ id: "x" }, @dir, "http://127.0.0.1:1") }
      .to raise_error(NmaxTest::Error, "nmax: source_claim: missing key :about")
  end
end
