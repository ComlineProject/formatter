//! The formatter's output, held to the invariants over the corpus, and the
//! baseline layout's normalisations.

use std::path::Path;

use comline_formatter::settings::{Indent, Newline};
use comline_formatter::verify::format_checked;
use comline_formatter::{Language, Settings};
use pretty_assertions::assert_eq;

fn corpus() -> Vec<(String, Language, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, Language::from_path(&path).unwrap(), std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

#[test]
fn every_corpus_file_formats_within_the_invariants() {
    let settings = [
        Settings::default(),
        Settings { indent: Indent::Tabs, newline: Newline::Crlf, max_blank_lines: 0, ..Settings::default() },
        Settings { indent: Indent::Spaces(2), max_blank_lines: 3, ..Settings::default() },
    ];
    for (name, language, source) in corpus() {
        for settings in &settings {
            if let Err(violation) = format_checked(&source, language, settings) {
                panic!("{name} with {settings:?}: {violation:#?}");
            }
        }
    }
}

#[test]
fn crlf_sources_format_like_lf_ones() {
    for (name, language, source) in corpus() {
        let crlf = source.replace('\n', "\r\n");
        let settings = Settings::default();
        assert_eq!(
            format_checked(&crlf, language, &settings).unwrap(),
            format_checked(&source, language, &settings).unwrap(),
            "{name}"
        );
    }
}

fn format(source: &str) -> String {
    format_checked(source, Language::Schema, &Settings::default()).unwrap()
}

#[test]
fn indentation_follows_the_brackets() {
    assert_eq!(
        format("struct A {\nb: u8\n        c: string\n  }\n"),
        "struct A {\n    b: u8\n    c: string\n}\n"
    );
}

#[test]
fn spaces_collapse_and_never_vanish() {
    assert_eq!(format("struct   A {   b:    u8[max   3]   }"), "struct A { b: u8[max 3] }\n");
}

#[test]
fn blank_lines_are_capped_and_trimmed_at_the_ends() {
    assert_eq!(
        format("\n\n\nstruct A {\n\n\n    b: u8\n}\n\n\n\nstruct C {\n    d: u8\n}\n\n\n"),
        "struct A {\n\n    b: u8\n}\n\nstruct C {\n    d: u8\n}\n"
    );
}

#[test]
fn comments_keep_their_line_and_take_the_indentation() {
    assert_eq!(
        format("// head\nstruct A {   // why\n      // lead\n  b: u8   /* inline */\n        // last\n}"),
        "// head\nstruct A { // why\n    // lead\n    b: u8 /* inline */\n    // last\n}\n"
    );
}

#[test]
fn trailing_whitespace_goes_even_inside_comments() {
    assert_eq!(format("/// Doc.   \n// c  \nstruct A {\n    b: u8\n}\n"), "/// Doc.\n// c\nstruct A {\n    b: u8\n}\n");
}

#[test]
fn an_empty_file_stays_empty() {
    assert_eq!(format(""), "");
    assert_eq!(format("\n\n  \n"), "");
}
