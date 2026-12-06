//! The invariants every output is held to (`docs/design.md`,
//! "Invariants"): it parses, it has the input's tokens and comments, and
//! formatting it again changes nothing.
//!
//! Whitespace at the end of a token or comment counts only where the
//! output doesn't end a line with it: a `///` line or a `//` comment runs to
//! the end of its line, `\r` of a CRLF file included, and the printer trims
//! line ends. Inside a line it's text, like the space ending ` must be at `
//! in an f-string.

use crate::settings::Settings;
use crate::syntax::{Language, SyntaxError};
use crate::tokens::{lex, Tokens, Trivia};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    /// The input wasn't formatted (it doesn't parse, or rules disagree),
    /// so there is nothing to hold the output to.
    Input(crate::Error),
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
    let twice = crate::format(&once, language, settings).map_err(|error| match error {
        crate::Error::Syntax(error) => Violation::Unparsable(error),
        other => Violation::Input(other),
    })?;
    if twice != once {
        return Err(Violation::NotIdempotent { once, twice });
    }
    Ok(once)
}

/// Whether `output` parses and has `input`'s tokens and comments.
pub fn check(input: &str, output: &str, language: Language) -> Result<(), Violation> {
    let before = lex(input, language).map_err(|e| Violation::Input(e.into()))?;
    let after = lex(output, language).map_err(Violation::Unparsable)?;

    for (index, (a, b)) in before.tokens.iter().zip(&after.tokens).enumerate() {
        let (a_text, b_text) = (before.text(&a.range), after.text(&b.range));
        let ends_line = output[b.range.end..].starts_with(['\n', '\r']) || b.range.end == output.len();
        let same_text = a_text == b_text || (ends_line && a_text.trim_end() == b_text.trim_end());
        if !same_text || a.kind != b.kind || a.field != b.field || a.path != b.path {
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
    fn whitespace_inside_a_string_is_text() {
        let source = "validator V for u8 {\n    validate {\n        assert(value > 1, f\"at least {value.name}\")\n    }\n}\n";
        let output = source.replace("least {", "least{");
        let error = check(source, &output, Language::Schema).unwrap_err();
        assert!(matches!(error, Violation::TokenChanged { .. }), "{error:?}");
    }

    #[test]
    fn a_changed_token_is_caught() {
        let error = check(SOURCE, "struct A {\n    b: u16[max 3] // c\n}\n", Language::Schema).unwrap_err();
        assert!(matches!(error, Violation::TokenChanged { index: 5, .. }), "{error:?}");
    }
}
