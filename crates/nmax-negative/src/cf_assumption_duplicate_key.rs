//! A key given twice.
// expect-at: 9:5
// expect-text: nmax::assumption: `about` given twice

nmax::assumption!(
    duplicate_key,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    about = "toy:other",
    context = "seen in a log"
);
