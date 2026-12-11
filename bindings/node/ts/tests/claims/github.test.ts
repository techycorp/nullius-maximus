// nmax's own source claim in TypeScript (T7's dogfood): the tokio
// `oneshot.rs` quotes the Rust suite's `github::oneshot_sender_doc` checks,
// through the binding, so a TS source claim fetches with the Rust claim's
// HTTP client, TLS stack, HTML text and own-repo rule. `nmax_fast` (the URL
// rules, and git asked whether tokio is this repo) runs in the gate;
// `nmax_real` fetches from GitHub in `just real` (vitest.real.config.ts,
// under nmax-real-guard).
// Imported from the committed ts/dist, as a consumer runs it.
import { exact, source } from "../../dist/index.js";

const SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74";
const ONESHOT = `https://github.com/tokio-rs/tokio/blob/${SHA}/tokio/src/sync/oneshot.rs`;

source("oneshot_sender_doc", {
  about: "github:tokio-rs/tokio",
  statement: "a tokio oneshot Sender is the producer's handle, and send takes it by value, so it sends at most once",
  scope: "tokio's source at one commit, quoted as an example of a code source claim; nmax runs no tokio",
  version: exact(SHA),
  sources: [
    { url: ONESHOT, quote: "The `Sender` handle is used by the producer to send the value." },
    { url: ONESHOT, quote: "pub fn send(mut self, t: T) -> Result<(), T> {" },
  ],
  // One page, fetched once: at most 60 s with redirects (nmax-fetch's limit).
  timeout: 90_000,
});
