//! `comline-format.kdl`: the config in KDL 2.0, one node a setting.
//!
//! ```text
//! // Formatting for the acme schemas.
//! style_edition 1
//! indent tabs
//! max_width 120
//! ```

use std::path::Path;

use kdl::{KdlDocument, KdlValue};

use super::{ConfigError, Entry, Value};

pub fn entries(path: &Path, source: &str) -> Result<Vec<Entry>, ConfigError> {
    let document: KdlDocument = source.parse().map_err(|error: kdl::KdlError| {
        let span = error.diagnostics.first().map(|d| d.span.offset()..d.span.offset() + d.span.len());
        ConfigError::new(path, source, span, "this isn't KDL 2.0")
    })?;

    document
        .nodes()
        .iter()
        .map(|node| {
            let span = node.span().offset()..node.span().offset() + node.span().len();
            let key = node.name().value().to_string();
            let one = || ConfigError::new(path, source, Some(span.clone()), format!("`{key}` takes one value"));
            if node.children().is_some() || node.entries().len() != 1 || node.entries()[0].name().is_some() {
                return Err(one());
            }
            let value = match node.entries()[0].value() {
                KdlValue::String(s) => Value::Name(s.clone()),
                KdlValue::Integer(n) => i64::try_from(*n).map_or(Value::Other("a number too large"), Value::Integer),
                KdlValue::Bool(b) => Value::Bool(*b),
                KdlValue::Float(_) => Value::Other("a fraction"),
                KdlValue::Null => Value::Other("#null"),
            };
            Ok(Entry { key, value, span })
        })
        .collect()
}
