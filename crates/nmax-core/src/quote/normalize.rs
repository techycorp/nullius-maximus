//! Normalization and matching (Decision 19, Decision 30, R4 plan): the
//! same steps on page text and quote, then an exact, case-sensitive count
//! of overlapping occurrences.

use std::fmt;

use unicode_normalization::UnicodeNormalization;

/// Removed before anything else: soft hyphen and the zero-width
/// characters.
const REMOVED: [char; 6] = [
    '\u{AD}', '\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}', '\u{FEFF}',
];

/// Normalized text and, per character, the byte offset in the input of
/// the text it came from (the start of its word, after NFC).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Normalized {
    pub text: String,
    /// One entry per `char` of `text`.
    pub offsets: Vec<usize>,
}

fn flush(word: &mut String, start: usize, text: &mut String, offsets: &mut Vec<usize>) {
    for c in word.nfc() {
        text.push(c);
        offsets.push(start);
    }
    word.clear();
}

/// Removes [`REMOVED`], maps no-break space to space, applies NFC, then
/// collapses runs of ASCII whitespace to one space and trims.
///
/// Removing before NFC keeps it idempotent: `e`, U+200B, U+0301 composes to
/// `é` only once the U+200B is gone. NFC runs per word: ASCII whitespace
/// never composes with a neighbour, so NFC of the whole equals NFC of the
/// words with their whitespace between, and each word keeps its offset.
pub fn normalize(input: &str) -> Normalized {
    let mut text = String::new();
    let mut offsets = Vec::new();
    let mut word = String::new();
    let mut word_start = 0;
    let mut space_pending = false;
    for (i, c) in input.char_indices() {
        if REMOVED.contains(&c) {
            continue;
        }
        let c = if c == '\u{A0}' { ' ' } else { c };
        if c.is_ascii_whitespace() {
            if !word.is_empty() {
                flush(&mut word, word_start, &mut text, &mut offsets);
            }
            space_pending = !text.is_empty();
            continue;
        }
        if word.is_empty() {
            if space_pending {
                text.push(' ');
                offsets.push(i);
                space_pending = false;
            }
            word_start = i;
        }
        word.push(c);
    }
    if !word.is_empty() {
        flush(&mut word, word_start, &mut text, &mut offsets);
    }
    Normalized { text, offsets }
}

/// Why a quote didn't match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuoteError {
    /// The quote is empty after normalization.
    Empty,
    NotFound,
    /// Found more than once.
    Ambiguous {
        count: usize,
    },
    /// Found once, but more than once when case is ignored, as browser
    /// find counts.
    AmbiguousIgnoringCase {
        count: usize,
    },
}

impl fmt::Display for QuoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the quote is empty after normalization"),
            Self::NotFound => f.write_str("quote not found"),
            Self::Ambiguous { count } => write!(f, "quote found {count} times, not once"),
            Self::AmbiguousIgnoringCase { count } => write!(
                f,
                "quote found once, but {count} times ignoring case (browser find ignores case)"
            ),
        }
    }
}

/// Where a quote matched, as byte offsets into the page's text before
/// normalization: the starts of the first and last words it touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub first: usize,
    pub last: usize,
}

/// Overlapping occurrences of `needle` in `hay` (both non-empty).
fn count(hay: &str, needle: &str) -> (usize, Option<usize>) {
    let mut n = 0;
    let mut first = None;
    let mut from = 0;
    while let Some(i) = hay[from..].find(needle) {
        let at = from + i;
        first.get_or_insert(at);
        n += 1;
        from = at + hay[at..].chars().next().map_or(1, char::len_utf8);
    }
    (n, first)
}

/// Simple lowercase mapping, char by char (one char to one char, no
/// context). `char::to_lowercase` is the full mapping, which differs only
/// for U+0130 (İ to `i` plus U+0307); its simple mapping is `i`.
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{130}' => 'i',
            c => {
                let mut lower = c.to_lowercase();
                match (lower.next(), lower.next()) {
                    (Some(l), None) => l,
                    _ => c,
                }
            }
        })
        .collect()
}

/// Checks `quote` occurs exactly once in `page` (already normalized), and
/// exactly once ignoring case.
pub fn find(page: &Normalized, quote: &str) -> Result<Found, QuoteError> {
    let quote = normalize(quote).text;
    if quote.is_empty() {
        return Err(QuoteError::Empty);
    }
    let (n, first) = count(&page.text, &quote);
    match n {
        0 => return Err(QuoteError::NotFound),
        1 => {}
        count => return Err(QuoteError::Ambiguous { count }),
    }
    let (folded, _) = count(&fold(&page.text), &fold(&quote));
    if folded > 1 {
        return Err(QuoteError::AmbiguousIgnoringCase { count: folded });
    }
    let start = first.expect("found once");
    let start_char = page.text[..start].chars().count();
    let last_char = start_char + quote.chars().count() - 1;
    Ok(Found {
        first: page.offsets[start_char],
        last: page.offsets[last_char],
    })
}

/// The 1-based lines of `text` holding byte offsets `found.first` and
/// `found.last`.
pub fn lines(text: &str, found: Found) -> (usize, usize) {
    let line = |at: usize| text[..at].bytes().filter(|b| *b == b'\n').count() + 1;
    (line(found.first), line(found.last))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(s: &str) -> String {
        normalize(s).text
    }

    fn found(page: &str, quote: &str) -> Result<Found, QuoteError> {
        find(&normalize(page), quote)
    }

    #[test]
    fn whitespace_collapses_and_trims() {
        assert_eq!(n("  a \t\n b\r\n\x0Cc  "), "a b c");
        assert_eq!(n("a\u{A0}\u{A0}b"), "a b");
        assert_eq!(n(""), "");
        assert_eq!(n(" \n "), "");
    }

    #[test]
    fn other_unicode_spaces_are_kept() {
        assert_eq!(n("a\u{2003}b"), "a\u{2003}b");
    }

    #[test]
    fn soft_hyphens_and_zero_width_characters_are_removed() {
        assert_eq!(
            n("in\u{AD}ter\u{200B}na\u{200C}tion\u{200D}al\u{2060}\u{FEFF}"),
            "international"
        );
    }

    #[test]
    fn nfc_applies_after_removal() {
        assert_eq!(n("e\u{301}"), "\u{E9}");
        assert_eq!(n("e\u{200B}\u{301}"), "\u{E9}");
        assert_eq!(n("cafe\u{200B}\u{301}"), "caf\u{E9}");
    }

    #[test]
    fn a_word_keeps_the_offset_of_its_start() {
        let x = normalize("ab  c\u{200B}d\ne");
        assert_eq!(x.text, "ab cd e");
        assert_eq!(x.offsets, vec![0, 0, 4, 4, 4, 10, 10]);
    }

    /// Every string up to 4 characters over an alphabet holding each
    /// special class: normalizing twice gives what normalizing once does.
    #[test]
    fn normalize_is_idempotent() {
        let alphabet = [
            'a', 'e', ' ', '\n', '\u{A0}', '\u{AD}', '\u{200B}', '\u{301}', '\u{308}', '\u{E9}',
            '\u{1100}', '\u{1161}',
        ];
        let mut strings = vec![String::new()];
        let mut cases = 0;
        for _ in 0..4 {
            let mut next = Vec::new();
            for s in &strings {
                for c in alphabet {
                    let mut t = s.clone();
                    t.push(c);
                    let once = n(&t);
                    assert_eq!(n(&once), once, "not idempotent on {t:?}");
                    cases += 1;
                    next.push(t);
                }
            }
            strings = next;
        }
        assert_eq!(cases, 12 + 144 + 1728 + 20736);
    }

    #[test]
    fn a_quote_found_once_is_found() {
        assert!(found("the quick brown fox", "quick  brown").is_ok());
        assert!(found("Only <3.0 is supported; 4.x is not.", "<3.0").is_ok());
    }

    #[test]
    fn a_missing_quote_is_not_found() {
        assert_eq!(
            found("the quick brown fox", "slow"),
            Err(QuoteError::NotFound)
        );
        assert_eq!(
            found("the quick brown fox", "Quick"),
            Err(QuoteError::NotFound)
        );
    }

    #[test]
    fn a_quote_found_twice_is_ambiguous() {
        assert_eq!(
            found("requires <3.0; tested on <3.0", "<3.0"),
            Err(QuoteError::Ambiguous { count: 2 })
        );
    }

    #[test]
    fn overlapping_occurrences_count() {
        assert_eq!(found("aaa", "aa"), Err(QuoteError::Ambiguous { count: 2 }));
        assert_eq!(
            found("\u{E9}\u{E9}\u{E9}", "\u{E9}\u{E9}"),
            Err(QuoteError::Ambiguous { count: 2 })
        );
    }

    #[test]
    fn case_folds_one_char_to_one_char() {
        assert_eq!(fold("İSTANBUL"), "istanbul");
        assert_eq!(fold("ΟΔΟΣ"), "οδοσ");
        assert_eq!(fold("ẞ"), "ß");
        let page = normalize("İstanbul and istanbul");
        assert_eq!(
            find(&page, "İstanbul"),
            Err(QuoteError::AmbiguousIgnoringCase { count: 2 })
        );
    }

    #[test]
    fn a_second_hit_ignoring_case_is_ambiguous() {
        assert_eq!(
            found("Retry later. retry later.", "Retry later."),
            Err(QuoteError::AmbiguousIgnoringCase { count: 2 })
        );
    }

    #[test]
    fn an_empty_quote_is_refused() {
        assert_eq!(found("abc", ""), Err(QuoteError::Empty));
        assert_eq!(found("abc", " \u{200B} "), Err(QuoteError::Empty));
    }

    #[test]
    fn the_quote_is_normalized_like_the_page() {
        assert!(found("caf\u{E9} ole", "cafe\u{301}\u{A0}ole").is_ok());
    }

    #[test]
    fn lines_locate_the_match_in_the_raw_text() {
        let text = "line one\nline two\n  third   line\nfour";
        let f = found(text, "two third").unwrap();
        assert_eq!(lines(text, f), (2, 3));
        let g = found(text, "four").unwrap();
        assert_eq!(lines(text, g), (4, 4));
    }
}
