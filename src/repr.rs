//! Quotes text for messages the way Python's `repr` quotes a string, so
//! messages read the same as the Python checker's.

/// Single quotes, or double quotes when the text holds a single quote and no
/// double one. Backslashes, the chosen quote and control characters are escaped.
pub fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

#[cfg(test)]
mod tests {
    use super::repr;

    #[test]
    fn quotes_in_single_quotes() {
        assert_eq!(repr("a fact"), "'a fact'");
        assert_eq!(repr(""), "''");
    }

    #[test]
    fn switches_to_double_quotes_around_a_single_quote() {
        assert_eq!(repr("the fake's claim"), "\"the fake's claim\"");
    }

    #[test]
    fn escapes_a_single_quote_when_both_quotes_appear() {
        assert_eq!(repr("it's \"x\""), "'it\\'s \"x\"'");
    }

    #[test]
    fn keeps_double_quotes_inside_single_quotes() {
        assert_eq!(
            repr("status.message \"Invalid\""),
            "'status.message \"Invalid\"'"
        );
    }

    #[test]
    fn escapes_backslashes_and_control_characters() {
        assert_eq!(repr("a\\b\nc\td\re\u{1}"), "'a\\\\b\\nc\\td\\re\\x01'");
    }

    #[test]
    fn keeps_non_ascii_text() {
        assert_eq!(repr("¬C café"), "'¬C café'");
    }
}
