//! A formatter for Comline schemas (`.ids`) and package configs (`.idp`).
//!
//! See `docs/design.md` for how it works and `docs/plan.md` for what's next.

pub mod syntax;
pub mod tokens;

pub use syntax::{Language, SyntaxError};
