//! A config drawn from bytes, written out as both `format.idf` and
//! `comline-format.kdl`: every setting and preset, each set or left out, and
//! up to four rules on selectors from the grammars' vocabulary. Only valid
//! configs are drawn; the `config` fuzz target is the one for invalid text.
//!
//! Shared by the `format` fuzz target and `tests/random_configs.rs`, which
//! includes this file.

use comline_formatter::rules;

/// The bytes a draw reads: fewer are read as zeros, so any input draws.
pub const BYTES: usize = 32;

/// A config, as its entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draw {
    entries: Vec<(&'static str, Setting)>,
    rules: Vec<(String, Option<u8>, Option<u8>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Setting {
    Name(&'static str),
    Integer(u64),
}

/// The presets and their members (`config::PRESETS`).
const PRESETS: &[(&str, &[&str])] = &[
    ("indent", &["spaces", "tabs"]),
    ("blank_lines", &["keep", "collapse"]),
    ("empty_blocks", &["closed", "open"]),
    ("braces", &["same_line", "next_line"]),
    ("fields", &["plain", "aligned"]),
    ("annotations", &["spaced", "tight"]),
    ("colons", &["after", "around"]),
];

/// The settings a file sets itself, and the values drawn for each: within
/// `config::SETTINGS`' ranges, and around where layouts change.
const SETTINGS: &[(&str, u64, u64)] = &[
    ("indent_width", 1, 16),
    ("tab_width", 1, 16),
    ("max_width", 20, 160),
    ("max_blank_lines", 0, 3),
];

struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bytes<'_> {
    fn next(&mut self) -> u8 {
        let byte = self.data.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        byte
    }

    /// One of `n` choices.
    fn below(&mut self, n: usize) -> usize {
        usize::from(self.next()) % n
    }

    fn flip(&mut self) -> bool {
        self.next() & 1 == 1
    }
}

/// The config the first [`BYTES`] of `data` draw.
pub fn draw(data: &[u8]) -> Draw {
    let mut bytes = Bytes { data: &data[..data.len().min(BYTES)], at: 0 };
    let mut entries = vec![];
    if bytes.flip() {
        entries.push(("style_edition", Setting::Integer(1)));
    }
    for (group, members) in PRESETS {
        if bytes.flip() {
            entries.push((*group, Setting::Name(members[bytes.below(members.len())])));
        }
    }
    for (key, low, high) in SETTINGS {
        if bytes.flip() {
            let span = (high - low + 1) as usize;
            entries.push((*key, Setting::Integer(low + bytes.below(span) as u64)));
        }
    }
    if bytes.flip() {
        entries.push(("newline", Setting::Name(["lf", "crlf"][bytes.below(2)])));
    }

    let kinds: Vec<&str> = rules::selector_kinds().collect();
    let slots: Vec<&str> = rules::selector_slots().collect();
    let mut drawn: Vec<(String, Option<u8>, Option<u8>)> = vec![];
    for _ in 0..bytes.below(5) {
        let slot = slots[bytes.below(slots.len())];
        let selector = if bytes.flip() { format!("{}.{slot}", kinds[bytes.below(kinds.len())]) } else { slot.to_string() };
        let spaces = |bytes: &mut Bytes| bytes.flip().then(|| bytes.next() % 4);
        let (before, after) = match (spaces(&mut bytes), spaces(&mut bytes)) {
            (None, None) => (Some(0), None),
            both => both,
        };
        if !drawn.iter().any(|(s, ..)| *s == selector) {
            drawn.push((selector, before, after));
        }
    }
    Draw { entries, rules: drawn }
}

impl Draw {
    /// As `format.idf`.
    pub fn idf(&self) -> String {
        let mut out = String::new();
        for (key, value) in &self.entries {
            match value {
                Setting::Name(name) => out.push_str(&format!("{key} = {name}\n")),
                Setting::Integer(n) => out.push_str(&format!("{key} = {n}\n")),
            }
        }
        if !self.rules.is_empty() {
            out.push_str("rules = {\n");
            for (selector, before, after) in &self.rules {
                let mut settings = vec![];
                settings.extend(before.map(|n| format!("space_before = {n}")));
                settings.extend(after.map(|n| format!("space_after = {n}")));
                out.push_str(&format!("    {} = {{ {} }}\n", selector.replace('.', "::"), settings.join(" ")));
            }
            out.push_str("}\n");
        }
        out
    }

    /// As `comline-format.kdl`.
    pub fn kdl(&self) -> String {
        let mut out = String::new();
        for (key, value) in &self.entries {
            match value {
                Setting::Name(name) => out.push_str(&format!("{key} {name}\n")),
                Setting::Integer(n) => out.push_str(&format!("{key} {n}\n")),
            }
        }
        if !self.rules.is_empty() {
            out.push_str("rules {\n");
            for (selector, before, after) in &self.rules {
                let mut settings = vec![];
                settings.extend(before.map(|n| format!(" space_before={n}")));
                settings.extend(after.map(|n| format!(" space_after={n}")));
                out.push_str(&format!("    {selector}{}\n", settings.concat()));
            }
            out.push_str("}\n");
        }
        out
    }
}
