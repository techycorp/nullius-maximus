//! A value that is not a string literal.
// expect-at: 9:15
// expect-text: expected string literal

nmax::assumption!(
    non_literal,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    context = concat!("seen in ", "a log")
);
