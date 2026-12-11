// The two assumptions red.test.ts's claims and stand-ins depend on
// (crates/nmax-negative/src/assumptions.rs's): declared in a test file of
// their own, so they register here only.
import { assumption } from "../src/index.js";

export const QUOTA_ERROR = assumption("quota_error", {
  about: "toy:geocoder",
  statement: "quota exhaustion returns OVER_QUERY_LIMIT",
  context: "seen in the toy's logs on 2026-12-05\nno test or page states it",
});

export const RETRY_AFTER = assumption("retry_after", {
  about: "toy:geocoder",
  statement: "a 429 carries Retry-After in seconds",
  context: "seen once in a manual run, 2026-12-05",
});
