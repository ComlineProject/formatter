//! A formatter for Comline schemas (`.ids`) and package configs (`.idp`).
//!
//! See `docs/design.md` for how it works and `docs/plan.md` for what's next.

pub mod align;
pub mod config;
pub mod doc;
pub mod gap;
pub mod layout;
pub mod package;
pub mod rules;
pub mod schema;
pub mod settings;
pub mod syntax;
pub mod tokens;
pub mod verify;

use std::fmt;

pub use rules::RuleConflict;
pub use settings::Settings;
pub use syntax::{Language, SyntaxError};

/// Why a file wasn't formatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// It doesn't parse.
    Syntax(SyntaxError),
    /// Two rules set one of its gaps differently, neither winning.
    Rules(RuleConflict),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Syntax(error) => write!(f, "{error:?}"),
            Error::Rules(conflict) => write!(f, "{conflict}"),
        }
    }
}

impl From<SyntaxError> for Error {
    fn from(error: SyntaxError) -> Self {
        Error::Syntax(error)
    }
}

impl From<RuleConflict> for Error {
    fn from(conflict: RuleConflict) -> Self {
        Error::Rules(conflict)
    }
}

/// A place where a rule or an option gave way to something above it
/// (`docs/design.md`, "Rule priority"), and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    /// The byte offset it's about.
    pub at: usize,
    pub message: String,
}

/// The 1-based line and column of byte offset `at` in `source`.
pub fn line_column(source: &str, at: usize) -> (usize, usize) {
    let before = &source[..at.min(source.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, column)
}

/// Format `source`, written in `language`. A file with a syntax error is
/// refused, and so is one where two rules disagree about a gap.
pub fn format(source: &str, language: Language, settings: &Settings) -> Result<String, Error> {
    let (doc, _) = layout_of(source, language, settings)?;
    Ok(doc::print(&doc, settings))
}

/// Where formatting `source` gives way: each place a rule or an option
/// didn't apply, and why. What `--explain` shows.
pub fn explain(source: &str, language: Language, settings: &Settings) -> Result<Vec<Explanation>, Error> {
    let (_, mut explanations) = layout_of(source, language, settings)?;
    explanations.sort_by_key(|e| e.at);
    Ok(explanations)
}

fn layout_of(source: &str, language: Language, settings: &Settings) -> Result<(doc::Doc, Vec<Explanation>), Error> {
    let tokens = tokens::lex(source, language)?;
    let spaces = rules::spaces(&tokens, &settings.rules)?;
    let mut explanations = vec![];
    let doc = match language {
        Language::Schema => schema::build(&tokens, settings, &spaces, &mut explanations),
        Language::Package => package::build(&tokens, settings, &spaces, &mut explanations),
    };
    Ok((doc, explanations))
}
