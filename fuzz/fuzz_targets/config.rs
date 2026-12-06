//! Any text as a config file: reading it never panics, an error points
//! inside the file (on character boundaries, at the line and column it
//! names), and a config that reads formats a file without panicking.
//!
//! The first byte picks the format (`format.idf` or `comline-format.kdl`),
//! and the rest is the file.

#![no_main]

use comline_formatter::config::{idf, kdl, Config, ConfigError, IDF_FILE, KDL_FILE};
use comline_formatter::Language;
use libfuzzer_sys::fuzz_target;
use std::path::Path;

/// What a config is tried on: blocks, fields, annotations and a docstring.
const SCHEMA: &str = "/// A thing.\n@id(1)\nstruct Thing {\n    name: string\n    @max(3) tags: u8[]\n}\nenum Empty {\n    A\n}\n";

fuzz_target!(|data: &[u8]| {
    let Some((&format, rest)) = data.split_first() else { return };
    let Ok(text) = std::str::from_utf8(rest) else { return };
    let (name, entries): (_, fn(&Path, &str) -> _) =
        if format & 1 == 0 { (IDF_FILE, idf::entries) } else { (KDL_FILE, kdl::entries) };
    let path = Path::new(name);

    match entries(path, text).and_then(|entries| Config::resolve(path, text, &entries, None)) {
        Err(error) => check_error(text, &error),
        Ok(config) => {
            let _ = config.describe();
            let _ = comline_formatter::format(SCHEMA, Language::Schema, &config.settings());
        }
    }
});

fn check_error(text: &str, error: &ConfigError) {
    let Some(span) = &error.span else { return };
    assert!(span.start <= span.end && span.end <= text.len(), "{error}: span {span:?} in {} bytes", text.len());
    assert!(
        text.is_char_boundary(span.start) && text.is_char_boundary(span.end),
        "{error}: span {span:?} splits a character"
    );
    let (line, column) = error.at.expect("a span has a line and column");
    let before = &text[..span.start];
    assert_eq!(line, before.matches('\n').count() + 1, "{error}");
    assert_eq!(column, before.rsplit('\n').next().unwrap().chars().count() + 1, "{error}");
}
