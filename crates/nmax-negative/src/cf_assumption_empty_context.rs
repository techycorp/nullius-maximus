//! An assumption's context only whitespace.
// expect-at: 9:15
// expect-text: nmax::assumption: an assumption's `context` is empty

nmax::assumption!(
    empty_context,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    context = "  "
);
