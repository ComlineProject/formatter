//! The invariants every output is held to (`docs/design.md`,
//! "Invariants"): it parses, it has the input's tokens and comments, and
//! formatting it again changes nothing.
//!
//! Whitespace at the end of a token or comment doesn't count: a `///` line
//! or a `//` comment runs to the end of its line, `\r` of a CRLF file
//! included, and the formatter trims it.

use crate::settings::Settings;
use crate::syntax::{Language, SyntaxError};
use crate::tokens::{lex, Tokens, Trivia};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    /// The input doesn't parse, so there is nothing to hold the output to.
    Input(SyntaxError),
    /// The output doesn't parse.
    Unparsable(SyntaxError),
    /// The `index`th token differs: its text, kind or place in the tree.
    TokenChanged { index: usize, input: String, output: String },
    /// The output has more or fewer tokens than the input.
    TokenCount { input: usize, output: usize },
    CommentsChanged { input: Vec<String>, output: Vec<String> },
    /// Formatting the output again changes it.
    NotIdempotent { once: String, twice: String },
}

/// Format `source` and check the output against every invariant.
pub fn format_checked(source: &str, language: Language, settings: &Settings) -> Result<String, Violation> {
    let once = crate::format(source, language, settings).map_err(Violation::Input)?;
    check(source, &once, language)?;
    let twice = crate::format(&once, language, settings).map_err(Violation::Unparsable)?;
    if twice != once {
        return Err(Violation::NotIdempotent { once, twice });
    }
    Ok(once)
}

/// Whether `output` parses and has `input`'s tokens and comments.
pub fn check(input: &str, output: &str, language: Language) -> Result<(), Violation> {
    let before = lex(input, language).map_err(Violation::Input)?;
    let after = lex(output, language).map_err(Violation::Unparsable)?;

    for (index, (a, b)) in before.tokens.iter().zip(&after.tokens).enumerate() {
        let (a_text, b_text) = (before.text(&a.range).trim_end(), after.text(&b.range).trim_end());
        if a_text != b_text || a.kind != b.kind || a.field != b.field || a.path != b.path {
            return Err(Violation::TokenChanged {
                index,
                input: describe(a_text, a.kind),
                output: describe(b_text, b.kind),
            });
        }
    }
    if before.tokens.len() != after.tokens.len() {
        return Err(Violation::TokenCount { input: before.tokens.len(), output: after.tokens.len() });
    }

    let (a, b) = (comments(&before), comments(&after));
    if a != b {
        return Err(Violation::CommentsChanged { input: a, output: b });
    }
    Ok(())
}

fn describe(text: &str, kind: &str) -> String {
    format!("{text:?} ({kind})")
}

/// Every comment's text, each line's trailing whitespace dropped.
fn comments(tokens: &Tokens<'_>) -> Vec<String> {
    tokens
        .gaps
        .iter()
        .flatten()
        .filter_map(|trivia| match trivia {
            Trivia::Comment { range, .. } => Some(
                tokens.text(range).split('\n').map(str::trim_end).collect::<Vec<_>>().join("\n"),
            ),
            Trivia::Whitespace { .. } => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "struct A {\n    b: u8[max 3] // c\n}\n";

    #[test]
    fn whitespace_changes_pass() {
        assert_eq!(check(SOURCE, "struct A { b: u8[max 3] // c\n}", Language::Schema), Ok(()));
    }

    #[test]
    fn merging_two_tokens_is_caught() {
        let error = check(SOURCE, "struct A {\n    b: u8[max3] // c\n}\n", Language::Schema).unwrap_err();
        assert!(matches!(error, Violation::TokenChanged { .. } | Violation::Unparsable(_)), "{error:?}");
    }

    #[test]
    fn a_lost_or_changed_comment_is_caught() {
        for output in ["struct A {\n    b: u8[max 3]\n}\n", "struct A {\n    b: u8[max 3] // C\n}\n"] {
            let error = check(SOURCE, output, Language::Schema).unwrap_err();
            assert!(matches!(error, Violation::CommentsChanged { .. }), "{error:?}");
        }
    }

    #[test]
    fn a_changed_token_is_caught() {
        let error = check(SOURCE, "struct A {\n    b: u16[max 3] // c\n}\n", Language::Schema).unwrap_err();
        assert!(matches!(error, Violation::TokenChanged { index: 5, .. }), "{error:?}");
    }
}
