//! `comline-format.kdl`: the config in KDL 2.0, one node a setting.
//!
//! ```text
//! // Formatting for the acme schemas.
//! style_edition 1
//! indent tabs
//! max_width 120
//!
//! rules {
//!     struct.name space_before=3
//!     annotation.eq space_before=0 space_after=0
//! }
//! ```

use std::path::Path;

use kdl::{KdlDocument, KdlNode, KdlValue};

use super::{ConfigError, Entry, RuleEntry, Value};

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
            if key == "rules" {
                let rules = node.children().map(|c| c.nodes()).unwrap_or_default();
                if !node.entries().is_empty() || node.children().is_none() {
                    let message = "`rules` holds its rules in braces: `rules { struct.name space_before=3 }`";
                    return Err(ConfigError::new(path, source, Some(span), message));
                }
                let rules = rules.iter().map(|rule| rule_entry(path, source, rule)).collect::<Result<_, _>>()?;
                return Ok(Entry { key, value: Value::Rules(rules), span });
            }
            let one = || ConfigError::new(path, source, Some(span.clone()), format!("`{key}` takes one value"));
            if node.children().is_some() || node.entries().len() != 1 || node.entries()[0].name().is_some() {
                return Err(one());
            }
            Ok(Entry { key, value: value(node.entries()[0].value()), span })
        })
        .collect()
}

fn value(value: &KdlValue) -> Value {
    match value {
        KdlValue::String(s) => Value::Name(s.clone()),
        KdlValue::Integer(n) => i64::try_from(*n).map_or(Value::Other("a number too large"), Value::Integer),
        KdlValue::Bool(b) => Value::Bool(*b),
        KdlValue::Float(_) => Value::Other("a fraction"),
        KdlValue::Null => Value::Other("#null"),
    }
}

/// `struct.name space_before=3`: the node's name is the selector, its
/// properties the settings.
fn rule_entry(path: &Path, source: &str, node: &KdlNode) -> Result<RuleEntry, ConfigError> {
    let span = node.span().offset()..node.span().offset() + node.span().len();
    let mut settings = vec![];
    for entry in node.entries() {
        let Some(name) = entry.name() else {
            let message = "a rule's settings are named: `struct.name space_before=3`";
            return Err(ConfigError::new(path, source, Some(span), message));
        };
        settings.push((name.value().to_string(), value(entry.value())));
    }
    if node.children().is_some() {
        return Err(ConfigError::new(path, source, Some(span), "a rule holds no nodes"));
    }
    Ok(RuleEntry { selector: node.name().value().to_string(), settings, span })
}
