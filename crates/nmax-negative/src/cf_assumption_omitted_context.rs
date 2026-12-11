//! An assumption without a context.
// expect-at: 6:5
// expect-text: nmax::assumption: `context` is required

nmax::assumption!(
    omitted_context,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT"
);
