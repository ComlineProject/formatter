//! A formatter for Comline schemas (`.ids`) and package configs (`.idp`).
//!
//! See `docs/design.md` for how it works and `docs/plan.md` for what's next.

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

/// Format `source`, written in `language`. A file with a syntax error is
/// refused, and so is one where two rules disagree about a gap.
pub fn format(source: &str, language: Language, settings: &Settings) -> Result<String, Error> {
    let tokens = tokens::lex(source, language)?;
    let spaces = rules::spaces(&tokens, &settings.rules)?;
    let doc = match language {
        Language::Schema => schema::build(&tokens, settings, &spaces),
        Language::Package => package::build(&tokens, settings, &spaces),
    };
    Ok(doc::print(&doc, settings))
}
