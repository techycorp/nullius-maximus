//! Two assumptions for `scripts/negative-check`: their reports show as
//! ignored tests, and the ratchet counts them.

nmax::assumption!(
    quota_error,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    context = "seen in the toy's logs on 2026-12-05\nno test or page states it"
);

nmax::assumption!(
    retry_after,
    about = "toy:geocoder",
    statement = "a 429 carries Retry-After in seconds",
    context = "seen once in a manual run, 2026-12-05"
);
