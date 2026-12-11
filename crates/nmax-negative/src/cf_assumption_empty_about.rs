//! An assumption's about empty.
// expect-at: 7:13
// expect-text: nmax::assumption: an assumption's `about` is empty

nmax::assumption!(
    empty_about,
    about = "",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    context = "seen in a log"
);
