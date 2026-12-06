//! The token stream is lossless: every byte of a file lands in a token or a
//! gap, and nothing the formatter can't place is dropped.

use std::path::Path;

use comline_formatter::tokens::{lex, CommentStyle, Trivia};
use comline_formatter::{Language, SyntaxError};
use pretty_assertions::assert_eq;

#[test]
fn every_corpus_file_rebuilds_exactly() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut seen = 0;
    for entry in std::fs::read_dir(&corpus).unwrap() {
        let path = entry.unwrap().path();
        let language = Language::from_path(&path).unwrap();
        let source = std::fs::read_to_string(&path).unwrap();
        let tokens = lex(&source, language)
            .unwrap_or_else(|e| panic!("{} doesn't lex: {e:?}", path.display()));
        assert_eq!(tokens.source_text(), source, "{}", path.display());
        seen += 1;
    }
    assert!(seen > 0, "the corpus is empty");
}

#[test]
fn a_comment_stays_in_the_gap_it_was_written_in() {
    // Tree-sitter hoists the trailing comment out of the `use` declaration;
    // by position it's still between the path and the `struct`.
    let source = "use std::http // why\n\nstruct A {\n    b: u8\n}\n";
    let tokens = lex(source, Language::Schema).unwrap();
    let struct_at = tokens.tokens.iter().position(|t| tokens.text(&t.range) == "struct").unwrap();
    let gap = &tokens.gaps[struct_at];
    assert_eq!(
        gap.iter().map(|t| tokens.text(t.range())).collect::<Vec<_>>(),
        [" ", "// why", "\n\n"]
    );
    assert!(matches!(gap[2], Trivia::Whitespace { newlines: 2, .. }));
}

#[test]
fn block_comments_are_told_apart_in_both_languages() {
    let schema = lex("/* a */ struct A {\n    b: u8 // c\n}\n", Language::Schema).unwrap();
    let package = lex("congregation p /* a */\nx = 1 // c\n", Language::Package).unwrap();
    for tokens in [schema, package] {
        let styles: Vec<_> = tokens.gaps.iter().flatten().filter_map(|t| match t {
            Trivia::Comment { style, .. } => Some(*style),
            _ => None,
        }).collect();
        assert_eq!(styles, [CommentStyle::Block, CommentStyle::Line]);
    }
}

#[test]
fn crlf_line_breaks_are_counted_and_kept() {
    let source = "struct A {\r\n    b: u8\r\n\r\n}\r\n";
    let tokens = lex(source, Language::Schema).unwrap();
    assert_eq!(tokens.source_text(), source);
    let close = tokens.tokens.iter().position(|t| tokens.text(&t.range) == "}").unwrap();
    assert!(matches!(tokens.gaps[close][..], [Trivia::Whitespace { newlines: 2, .. }]));
}

#[test]
fn an_empty_file_is_one_empty_gap() {
    for source in ["", "\n\n", "// only a comment\n"] {
        let tokens = lex(source, Language::Schema).unwrap();
        assert!(tokens.tokens.is_empty());
        assert_eq!(tokens.gaps.len(), 1);
        assert_eq!(tokens.source_text(), source);
    }
}

#[test]
fn a_file_with_a_syntax_error_is_refused() {
    let error = lex("struct A {\n    b u8\n}\n", Language::Schema).unwrap_err();
    assert!(matches!(error, SyntaxError::Invalid { ranges } if !ranges.is_empty()));
}
