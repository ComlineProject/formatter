//! `format.idf`: the config in Comline's own syntax, read with core's
//! package grammar.
//!
//! The file holds only `key = value` lines: the grammar's `congregation`
//! header is put in front of it before parsing, and taken off every span
//! after.
//!
//! ```text
//! // Formatting for the acme schemas.
//! style_edition = 1
//! indent = tabs
//! max_width = 120
//!
//! rules = {
//!     struct::name = { space_before = 3 }
//!     annotation::eq = { space_before = 0 space_after = 0 }
//! }
//! ```

use std::path::Path;

use comline_core::package::config::idl::grammar::{self, BooleanLiteral, Value as IdpValue};

use super::{ConfigError, Entry, RuleEntry, Value};
use crate::syntax::{self, Language, SyntaxError};

const HEADER: &str = "congregation format\n";

pub fn entries(path: &Path, source: &str) -> Result<Vec<Entry>, ConfigError> {
    let text = format!("{HEADER}{source}");
    let shift = |at: usize| at.saturating_sub(HEADER.len());

    if let Err(SyntaxError::Invalid { ranges }) = syntax::parse(&text, Language::Package) {
        let span = ranges.first().map(|r| shift(r.start)..shift(r.end));
        return Err(ConfigError::new(path, source, span, "this isn't `key = value` lines"));
    }
    let congregation = grammar::parse(&text)
        .map_err(|_| ConfigError::new(path, source, None, "this isn't `key = value` lines"))?;

    congregation
        .assignments
        .iter()
        .map(|assignment| {
            let key = assignment.value.key.text();
            let value = match (key.as_str(), &assignment.value.value) {
                ("rules", IdpValue::Dictionary(rules)) => Value::Rules(
                    rules
                        .assignments
                        .iter()
                        .map(|rule| {
                            let span = shift(rule.span.0)..shift(rule.span.1);
                            let IdpValue::Dictionary(settings) = &rule.value.value else {
                                let message = "a rule is `selector = { space_before = n }`";
                                return Err(ConfigError::new(path, source, Some(span), message));
                            };
                            let settings = settings
                                .assignments
                                .iter()
                                .map(|setting| (setting.value.key.text(), value(&setting.value.value)))
                                .collect();
                            Ok(RuleEntry { selector: rule.value.key.text(), settings, span })
                        })
                        .collect::<Result<_, _>>()?,
                ),
                (_, other) => value(other),
            };
            Ok(Entry { key, value, span: shift(assignment.span.0)..shift(assignment.span.1) })
        })
        .collect()
}

fn value(value: &IdpValue) -> Value {
    match value {
        IdpValue::Identifier(id) => Value::Name(id.value.clone()),
        IdpValue::String(s) => Value::Name(unquote(&s.value)),
        IdpValue::Number(n) => n.value.parse().map_or(Value::Other("a number too large"), Value::Integer),
        IdpValue::Boolean(b) => Value::Bool(matches!(b, BooleanLiteral::True)),
        IdpValue::List(_) => Value::Other("a list"),
        IdpValue::Dictionary(_) => Value::Other("a dictionary"),
        // Paths, and whatever the grammar adds: none is a setting.
        _ => Value::Other("a path"),
    }
}

/// A string literal's text: its quotes off, its escapes read.
fn unquote(literal: &str) -> String {
    let inner = literal.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(literal);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}
