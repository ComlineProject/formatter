//! Comments and line breaks in every gap of every corpus file, one at a
//! time: each output has to hold to the invariants (`verify`), wherever the
//! style's rules didn't expect anything.

use std::path::Path;

use comline_formatter::tokens::lex;
use comline_formatter::verify::format_checked;
use comline_formatter::{Language, Settings};

const INSERTS: &[&str] = &[" /* c */ ", " // c\n", "\n\n\n", "/*c*/"];

/// Every gap with one insert each, taking turns through [`INSERTS`].
#[test]
fn anything_in_any_gap_formats_within_the_invariants() {
    assert!(check(|gap, insert| gap % INSERTS.len() == insert) > 2000);
}

/// Every gap with every insert: four times the cases. Run with
/// `cargo test --release -- --ignored`.
#[test]
#[ignore]
fn everything_in_every_gap_formats_within_the_invariants() {
    assert!(check(|_, _| true) > 9000);
}

/// Format each corpus file with each insert `chosen` (by gap and insert
/// index) put before one of its tokens, and return how many were checked.
fn check(chosen: impl Fn(usize, usize) -> bool) -> usize {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let settings = Settings::default();
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let language = Language::from_path(&path).unwrap();
        let source = std::fs::read_to_string(&path).unwrap();
        let tokens = lex(&source, language).unwrap();
        for (gap, token) in tokens.tokens.iter().enumerate().skip(1) {
            for (i, insert) in INSERTS.iter().enumerate().filter(|(i, _)| chosen(gap, *i)) {
                let at = token.range.start;
                let edited = format!("{}{insert}{}", &source[..at], &source[at..]);
                // An insert that changes what the file says (inside an
                // f-string, a comment is text) isn't the formatter's to keep.
                let Ok(before) = lex(&edited, language) else { continue };
                if before.tokens.len() != tokens.tokens.len() {
                    continue;
                }
                if let Err(violation) = format_checked(&edited, language, &settings) {
                    panic!("{} with {insert:?} ({i}) before byte {at}:\n{edited}\n{violation:#?}", path.display());
                }
                checked += 1;
            }
        }
    }
    checked
}
