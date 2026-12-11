//! Test ids (`path::test name`) and finding a named test in a source file.

use regex::{Regex, escape};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Python,
    Ruby,
    JavaScript,
    Rust,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestId<'a> {
    pub path: &'a str,
    pub name: &'a str,
}

/// Splits `path::name` at the first `::`. None without a separator or a name.
pub fn parse(id: &str) -> Option<TestId<'_>> {
    let (path, name) = id.split_once("::")?;
    (!name.is_empty()).then_some(TestId { path, name })
}

/// The file's last extension with its dot (`.ts` for `a.test.ts`), or empty.
/// A leading dot alone (`.bashrc`) or a trailing dot is no extension.
pub fn suffix(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => &name[i..],
        _ => "",
    }
}

pub fn language(suffix: &str) -> Option<Language> {
    match suffix {
        ".py" => Some(Language::Python),
        ".rb" => Some(Language::Ruby),
        ".rs" => Some(Language::Rust),
        ".js" | ".jsx" | ".mjs" | ".cjs" | ".ts" | ".tsx" | ".mts" | ".cts" => {
            Some(Language::JavaScript)
        }
        _ => None,
    }
}

/// Whether `source` defines a test called `name` in `language`.
pub fn defines(language: Language, source: &str, name: &str) -> Result<bool, String> {
    Regex::new(&pattern(language, name))
        .map(|re| {
            let code = code_positions(language, source);
            re.find_iter(source).any(|m| {
                let start = m.start() + source[m.start()..m.end()].len()
                    - source[m.start()..m.end()].trim_start().len();
                code[start]
            })
        })
        .map_err(|e| e.to_string())
}

// Keep offsets intact: a match must begin in code, not a comment or literal.
fn code_positions(language: Language, source: &str) -> Vec<bool> {
    let bytes = source.as_bytes();
    let mut code = vec![true; bytes.len() + 1];
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let hash = matches!(language, Language::Python | Language::Ruby);
        if (hash && bytes[i] == b'#') || (!hash && bytes[i..].starts_with(b"//")) {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if !hash && bytes[i..].starts_with(b"/*") {
            i += 2;
            let mut depth = 1;
            while i < bytes.len() && depth > 0 {
                if bytes[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else if language == Language::Rust && bytes[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else if matches!(bytes[i], b'\'' | b'"' | b'`') {
            let quote = bytes[i];
            // Rust lifetimes are not character literals.
            if language == Language::Rust
                && quote == b'\''
                && bytes.get(i + 2) != Some(&b'\'')
                && bytes.get(i + 1) != Some(&b'\\')
            {
                i += 1;
                continue;
            }
            let triple = language == Language::Python
                && bytes.get(i..i + 3).is_some_and(|s| s == [quote; 3]);
            let width = if triple { 3 } else { 1 };
            i += width;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes
                    .get(i..i + width)
                    .is_some_and(|s| s.iter().all(|b| *b == quote))
                {
                    i += width;
                    break;
                } else {
                    i += 1;
                }
            }
        } else {
            i += 1;
            continue;
        }
        code[start..i].fill(false);
    }
    code
}

fn pattern(language: Language, name: &str) -> String {
    let n = escape(name);
    match language {
        Language::Python => format!(r"(?m)^\s*(?:async\s+)?def\s+{n}\s*\("),
        Language::Ruby => format!(
            r#"(?m)\b(?:it|test|specify|scenario|example)\s*\(?\s*(?:"{n}"|'{n}')|^\s*def\s+{n}\b"#
        ),
        Language::JavaScript => {
            format!(r#"(?m)\b(?:it|test)(?:\.\w+)?\s*\(\s*(?:"{n}"|'{n}'|`{n}`)"#)
        }
        Language::Rust => format!(r"(?m)\bfn\s+{n}\s*[<(]"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(language: Language, source: &str, name: &str) -> bool {
        defines(language, source, name).unwrap()
    }

    #[test]
    fn ignores_comments_and_string_contents() {
        for (language, source, name) in [
            (Language::JavaScript, "// test(\"gone\", () => {});", "gone"),
            (
                Language::JavaScript,
                "/* test('gone', () => {}); */",
                "gone",
            ),
            (
                Language::JavaScript,
                "const s = `test('gone', () => {});`;",
                "gone",
            ),
            (Language::Python, "\"\"\"\ndef gone(): pass\n\"\"\"", "gone"),
            (Language::Ruby, "# it 'gone' do", "gone"),
            (Language::Rust, "// fn gone() {}", "gone"),
        ] {
            assert!(!found(language, source, name), "{source}");
        }
        assert!(found(
            Language::JavaScript,
            "// test('gone')\ntest('live', () => {});",
            "live"
        ));
    }

    #[test]
    fn parses_a_path_and_a_name() {
        assert_eq!(
            parse("spec/a_spec.rb::does a thing"),
            Some(TestId {
                path: "spec/a_spec.rb",
                name: "does a thing"
            })
        );
    }

    #[test]
    fn splits_at_the_first_separator() {
        assert_eq!(
            parse("a.rs::mod::test"),
            Some(TestId {
                path: "a.rs",
                name: "mod::test"
            })
        );
    }

    #[test]
    fn refuses_an_id_without_a_separator_or_a_name() {
        assert_eq!(parse("spec/a_spec.rb"), None);
        assert_eq!(parse("spec/a_spec.rb::"), None);
    }

    #[test]
    fn takes_the_last_extension_as_the_suffix() {
        assert_eq!(suffix("tests/vendor/carto.test.ts"), ".ts");
        assert_eq!(suffix("spec/a_spec.rb"), ".rb");
        assert_eq!(suffix("a.b/Makefile"), "");
        assert_eq!(suffix("tests/.hidden"), "");
        assert_eq!(suffix("tests/trailing."), "");
    }

    #[test]
    fn knows_each_language_by_its_suffix() {
        assert_eq!(language(".py"), Some(Language::Python));
        assert_eq!(language(".rb"), Some(Language::Ruby));
        assert_eq!(language(".rs"), Some(Language::Rust));
        for js in [".js", ".jsx", ".mjs", ".cjs", ".ts", ".tsx", ".mts", ".cts"] {
            assert_eq!(language(js), Some(Language::JavaScript), "{js}");
        }
        assert_eq!(language(".go"), None);
        assert_eq!(language(""), None);
    }

    #[test]
    fn finds_python_tests_sync_and_async() {
        let source = "def test_zero():\n    pass\n\nclass T:\n    async def test_quota(self):\n        pass\n";
        assert!(found(Language::Python, source, "test_zero"));
        assert!(found(Language::Python, source, "test_quota"));
        assert!(!found(Language::Python, source, "test_zer"));
        assert!(!found(
            Language::Python,
            "x = 1  # def test_zero(",
            "test_zero"
        ));
    }

    #[test]
    fn finds_ruby_examples_by_their_description() {
        let source = "describe 'Geo' do\n  it 'answers false' do\n  end\n  specify(\"keeps bytes\") { }\n  scenario 'retries once' do\n  end\nend\n";
        assert!(found(Language::Ruby, source, "answers false"));
        assert!(found(Language::Ruby, source, "keeps bytes"));
        assert!(found(Language::Ruby, source, "retries once"));
        assert!(!found(Language::Ruby, source, "answers"));
    }

    #[test]
    fn finds_minitest_methods_in_ruby() {
        assert!(found(
            Language::Ruby,
            "class T\n  def test_zero\n  end\nend\n",
            "test_zero"
        ));
        assert!(!found(
            Language::Ruby,
            "def test_zero_more\nend\n",
            "test_zero"
        ));
    }

    #[test]
    fn requires_matching_quotes_around_the_name() {
        assert!(!found(
            Language::Ruby,
            "it \"answers false' do",
            "answers false"
        ));
        assert!(!found(
            Language::JavaScript,
            "test('serves a tile\")",
            "serves a tile"
        ));
    }

    #[test]
    fn finds_javascript_tests_in_any_quote_and_with_modifiers() {
        let source = "test('serves a tile', async () => {})\nit(\"refuses a key\", () => {})\ntest.skip(`lists labels`, () => {})\n";
        assert!(found(Language::JavaScript, source, "serves a tile"));
        assert!(found(Language::JavaScript, source, "refuses a key"));
        assert!(found(Language::JavaScript, source, "lists labels"));
        assert!(!found(
            Language::JavaScript,
            "describe('serves a tile', () => {})",
            "serves a tile"
        ));
    }

    #[test]
    fn finds_rust_tests_including_generic_ones() {
        let source = "#[test]\nfn restarts_three_times() {}\nfn generic<T>() {}\n";
        assert!(found(Language::Rust, source, "restarts_three_times"));
        assert!(found(Language::Rust, source, "generic"));
        assert!(!found(Language::Rust, source, "restarts"));
    }

    #[test]
    fn matches_names_with_regex_characters_literally() {
        let source = "it 'answers 404 (not 403) for a.b' do\nend\n";
        assert!(found(
            Language::Ruby,
            source,
            "answers 404 (not 403) for a.b"
        ));
        assert!(!found(
            Language::Ruby,
            "it 'answers 404 (not 403) for aXb' do",
            "answers 404 (not 403) for a.b"
        ));
    }
}
