use super::*;

const RUST: Vocabulary = Vocabulary::RUST;
const TS: Vocabulary = Vocabulary::TS;

/// The names `cargo test -- --list --format terse` gives for its `: test`
/// lines, from `src/ratchet.rs`'s listing.
const NAMES: [&str; 4] = [
    "assumptions::quota_error::nmax_assumption",
    "assumptions::retry_after::nmax_assumption",
    "red::green::nmax_fast",
    "decoy::nmax_assumption_not",
];

#[test]
fn counts_only_names_ending_in_the_assumption_test_name() {
    assert_eq!(count(&NAMES, &RUST), Ok(2));
}

#[test]
fn typescript_counts_names_ending_in_its_own_assumption_test_name() {
    let names = [
        "quota_error > nmax_assumption",
        "retry_after > nmax_assumption",
        "red > nmax_fast",
        "decoy > nmax_assumption_not",
        "rust::nmax_assumption",
    ];
    assert_eq!(count(&names, &TS), Ok(2));
    assert_eq!(count(&names, &RUST), Ok(1));
}

#[test]
fn names_with_tests_but_no_assumption_count_zero() {
    assert_eq!(count(&["a::nmax_fast"], &RUST), Ok(0));
}

#[test]
fn no_name_at_all_is_refused_naming_the_lister() {
    let none: [&str; 0] = [];
    assert_eq!(count(&none, &RUST), Err(Problem::NoTests));
    assert_eq!(count(&none, &TS), Err(Problem::NoTests));
    assert_eq!(
        Problem::NoTests.message(&RUST),
        "cargo listed no test at all"
    );
    assert_eq!(
        Problem::NoTests.message(&TS),
        "vitest listed no test at all"
    );
}

#[test]
fn a_repeated_name_counts_each_time() {
    let names = ["a::nmax_assumption", "a::nmax_assumption"];
    assert_eq!(count(&names, &RUST), Ok(2));
}

/// Names and whether each is an assumption's test under Rust's and
/// TypeScript's vocabulary, written by hand.
const POOL: [(&str, bool, bool); 6] = [
    ("assumptions::quota_error::nmax_assumption", true, false),
    ("quota_error > nmax_assumption", false, true),
    ("red::green::nmax_fast", false, false),
    ("decoy::nmax_assumption_not", false, false),
    ("decoy > nmax_assumption_not", false, false),
    ("nmax_assumption", false, false),
];

/// Every sequence of up to `max` indices into the pool.
fn sequences(max: usize) -> Vec<Vec<usize>> {
    let mut all = vec![vec![]];
    let mut last = vec![vec![]];
    for _ in 0..max {
        let next: Vec<Vec<usize>> = last
            .iter()
            .flat_map(|s: &Vec<usize>| {
                (0..POOL.len()).map(move |i| {
                    let mut s = s.clone();
                    s.push(i);
                    s
                })
            })
            .collect();
        all.extend(next.iter().cloned());
        last = next;
    }
    all
}

#[test]
fn every_list_of_up_to_four_names_counts_its_assumptions_and_only_them() {
    let all = sequences(4);
    assert_eq!(all.len(), 1 + 6 + 36 + 216 + 1296);
    for seq in &all {
        let names: Vec<&str> = seq.iter().map(|&i| POOL[i].0).collect();
        for (v, pick) in [
            (
                &RUST,
                (|p: &(&str, bool, bool)| p.1) as fn(&(&str, bool, bool)) -> bool,
            ),
            (&TS, |p| p.2),
        ] {
            let got = count(&names, v);
            if names.is_empty() {
                assert_eq!(got, Err(Problem::NoTests));
                continue;
            }
            let want = seq.iter().filter(|&&i| pick(&POOL[i])).count();
            assert_eq!(got, Ok(want), "{names:?} under {}", v.lister);
            for (i, entry) in POOL.iter().enumerate() {
                let mut more = names.clone();
                more.push(POOL[i].0);
                let step = usize::from(pick(entry));
                assert_eq!(count(&more, v), Ok(want + step), "{more:?}");
            }
        }
    }
}

#[test]
fn a_missing_file_records_zero() {
    assert_eq!(recorded(COUNT_FILE, None), Ok(0));
}

#[test]
fn the_file_s_number_is_read_through_whitespace_and_blank_lines() {
    assert_eq!(recorded(COUNT_FILE, Some("\n  3 \n\n")), Ok(3));
}

#[test]
fn a_file_with_anything_but_one_number_is_refused() {
    for text in ["3 3", "3\n3", "three", "", "-1", "3.0"] {
        assert_eq!(
            recorded("f", Some(text)),
            Err(Problem::BadFile {
                file: "f".into(),
                text: text.trim().to_owned()
            }),
            "{text:?}"
        );
    }
}

#[test]
fn every_short_text_is_one_number_exactly_when_it_has_one_digit_word() {
    let alphabet = ['1', '0', ' ', '\n', '\r', 'x', '-'];
    let mut texts = vec![String::new()];
    let mut last = vec![String::new()];
    for _ in 0..5 {
        let next: Vec<String> = last
            .iter()
            .flat_map(|t| alphabet.iter().map(move |c| format!("{t}{c}")))
            .collect();
        texts.extend(next.iter().cloned());
        last = next;
    }
    assert_eq!(texts.len(), 1 + 7 + 49 + 343 + 2401 + 16807);
    let mut accepted = 0;
    for text in &texts {
        let words: Vec<&str> = text.split_whitespace().collect();
        let one = words.len() == 1 && words[0].bytes().all(|b| b.is_ascii_digit());
        match recorded("f", Some(text)) {
            Ok(n) => {
                assert!(one, "{text:?} read as {n}");
                assert_eq!(n, words[0].parse::<usize>().unwrap(), "{text:?}");
                accepted += 1;
            }
            Err(Problem::BadFile { file, .. }) => {
                assert!(!one, "{text:?} refused");
                assert_eq!(file, "f");
            }
            Err(p) => panic!("{text:?}: {p:?}"),
        }
    }
    assert!(accepted > 0);
}

#[test]
fn a_refused_file_is_named_with_its_text() {
    let p = judge(2, "nmax-assumptions", Some("2 2\n")).expect_err("2 2");
    for v in [&RUST, &TS] {
        assert_eq!(
            p.message(v),
            "nmax-assumptions must hold one number, not \"2 2\""
        );
    }
}

#[test]
fn equal_counts_pass_with_the_count() {
    assert_eq!(
        judge(2, COUNT_FILE, Some("2\n")),
        Ok("ok (2 assumptions)".to_owned())
    );
    assert_eq!(
        judge(1, COUNT_FILE, Some("1")),
        Ok("ok (1 assumption)".to_owned())
    );
    assert_eq!(
        judge(0, COUNT_FILE, Some("0")),
        Ok("ok (0 assumptions)".to_owned())
    );
    assert_eq!(
        judge(0, COUNT_FILE, None),
        Ok("ok (0 assumptions)".to_owned())
    );
}

#[test]
fn different_counts_are_refused_naming_both() {
    let p = judge(2, "f", Some("3")).expect_err("2 against 3");
    assert_eq!(
        p,
        Problem::Mismatch {
            declared: 2,
            file: "f".into(),
            recorded: 3
        }
    );
    for v in [&RUST, &TS] {
        assert_eq!(
            p.message(v),
            "2 assumptions declared, f says 3: set it to 2 in this change (each assumption \
             added raises it, each removed lowers it)"
        );
        assert_eq!(
            judge(1, "f", None).expect_err("1 against none").message(v),
            "1 assumption declared, f says 0: set it to 1 in this change (each assumption \
             added raises it, each removed lowers it)"
        );
    }
}

/// `n` with its noun, written out independently of [`assumptions`].
fn noun(n: usize) -> String {
    match n {
        1 => "1 assumption".to_owned(),
        n => format!("{n} assumptions"),
    }
}

#[test]
fn every_count_against_every_file_passes_exactly_when_they_are_equal() {
    let mut passed = 0;
    for declared in 0..=12usize {
        for recorded in 0..=12usize {
            for text in [
                format!("{recorded}"),
                format!("{recorded}\n"),
                format!("\n  {recorded} \n\n"),
                format!("{recorded:03}"),
            ] {
                let got = judge(declared, "f", Some(&text));
                if declared == recorded {
                    assert_eq!(got, Ok(format!("ok ({})", noun(declared))), "{text:?}");
                    passed += 1;
                } else {
                    let p = got.expect_err("unequal");
                    assert_eq!(
                        p,
                        Problem::Mismatch {
                            declared,
                            file: "f".into(),
                            recorded
                        }
                    );
                    assert_eq!(
                        p.message(&RUST),
                        format!(
                            "{} declared, f says {recorded}: set it to {declared} in this \
                             change (each assumption added raises it, each removed lowers it)",
                            noun(declared)
                        )
                    );
                }
            }
        }
    }
    assert_eq!(passed, 13 * 4);
}

#[test]
fn an_assumption_added_or_removed_passes_only_with_the_file_changed_with_it() {
    for n in 0..=12usize {
        let (before, after) = (n.to_string(), (n + 1).to_string());
        assert!(judge(n, "f", Some(&before)).is_ok(), "{n} as recorded");
        assert!(
            judge(n + 1, "f", Some(&before)).is_err(),
            "{n} added, file kept"
        );
        assert!(
            judge(n + 1, "f", Some(&after)).is_ok(),
            "{n} added, file raised"
        );
        assert!(
            judge(n, "f", Some(&after)).is_err(),
            "{n} removed, file kept"
        );
    }
}

#[test]
fn the_noun_agrees_with_the_number() {
    assert_eq!(assumptions(0), "0 assumptions");
    assert_eq!(assumptions(1), "1 assumption");
    assert_eq!(assumptions(2), "2 assumptions");
}

#[test]
fn each_vocabulary_names_its_lister_and_assumption_test() {
    assert_eq!(
        (RUST.lister, RUST.assumption_test),
        ("cargo", "::nmax_assumption")
    );
    assert_eq!(
        (TS.lister, TS.assumption_test),
        ("vitest", " > nmax_assumption")
    );
}
