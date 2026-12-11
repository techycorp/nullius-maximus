# frozen_string_literal: true

# nmax's own source claim in Ruby (RB9's dogfood; TS T7's github.test.ts and
# the Rust suite's `github::oneshot_sender_doc`): the tokio `oneshot.rs`
# quotes, through the binding, so a Ruby source claim fetches with the Rust
# claim's HTTP client, TLS stack, HTML text and own-repo rule. `nmax_fast`
# (the URL rules, and git asked whether tokio is this repo) runs in the gate's
# `rspec spec/claims`; `nmax_real` fetches from GitHub in `just real`, under
# nmax-real-guard.
require_relative "../../lib/nmax/rspec"

module GithubClaims
  SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74"
  ONESHOT = "https://github.com/tokio-rs/tokio/blob/#{SHA}/tokio/src/sync/oneshot.rs".freeze

  ONESHOT_SENDER_DOC = Nmax.source(
    :oneshot_sender_doc,
    about: "github:tokio-rs/tokio",
    statement: "a tokio oneshot Sender is the producer's handle, and send takes it by value, so it sends at most " \
               "once",
    scope: "tokio's source at one commit, quoted as an example of a code source claim; nmax runs no tokio",
    version: Nmax.exact(SHA),
    sources: [
      { url: ONESHOT, quote: "The `Sender` handle is used by the producer to send the value." },
      { url: ONESHOT, quote: "pub fn send(mut self, t: T) -> Result<(), T> {" }
    ]
  )
end
