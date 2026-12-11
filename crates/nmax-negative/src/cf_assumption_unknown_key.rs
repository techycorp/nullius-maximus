//! An unknown key.
// expect-at: 9:5
// expect-text: nmax::assumption: unknown key; expected about, statement or context

nmax::assumption!(
    unknown_key,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    evidence = "a log",
    context = "seen in a log"
);
