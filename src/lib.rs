//! A formatter for Comline schemas (`.ids`) and package configs (`.idp`).
//!
//! See `docs/design.md` for how it works and `docs/plan.md` for what's next.

pub mod baseline;
pub mod doc;
pub mod gap;
pub mod schema;
pub mod settings;
pub mod syntax;
pub mod tokens;
pub mod verify;

pub use settings::Settings;
pub use syntax::{Language, SyntaxError};

/// Format `source`, written in `language`. A file with a syntax error is
/// refused.
pub fn format(source: &str, language: Language, settings: &Settings) -> Result<String, SyntaxError> {
    let tokens = tokens::lex(source, language)?;
    let doc = match language {
        Language::Schema => schema::build(&tokens, settings),
        // The package grammar's own style is M3.
        Language::Package => baseline::build(&tokens, settings),
    };
    Ok(doc::print(&doc, settings))
}
