//! Any text, formatted with a drawn config: the output holds to every
//! invariant (`verify`: it parses, has the same tokens and comments, and
//! formatting it again changes nothing), and nothing panics.
//!
//! The first byte picks the language (`.ids` or `.idp`), the next
//! [`draw::BYTES`] the config ([`draw`]), and the rest is the file.

#![no_main]

use comline_formatter::config::{idf, Config, IDF_FILE};
use comline_formatter::verify::{format_checked, Violation};
use comline_formatter::Language;
use comline_formatter_fuzz::draw;
use libfuzzer_sys::fuzz_target;
use std::path::Path;

fuzz_target!(|data: &[u8]| {
    let Some((&language, rest)) = data.split_first() else { return };
    let language = if language & 1 == 0 { Language::Schema } else { Language::Package };
    let (config, source) = rest.split_at(rest.len().min(draw::BYTES));
    let Ok(source) = std::str::from_utf8(source) else { return };

    let text = draw::draw(config).idf();
    let path = Path::new(IDF_FILE);
    let settings = idf::entries(path, &text)
        .and_then(|entries| Config::resolve(path, &text, &entries, None))
        .unwrap_or_else(|e| panic!("a drawn config doesn't read:\n{text}\n{e}"))
        .settings();

    match format_checked(source, language, &settings) {
        // A file that doesn't parse, or rules that disagree, is refused.
        Ok(_) | Err(Violation::Input(_)) => {}
        Err(violation) => panic!("with\n{text}\n{violation:#?}"),
    }
});
