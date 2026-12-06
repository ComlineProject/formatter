//! Format a file and print the result, checked against the invariants:
//! `cargo run --example fmt -- path/to/file.ids`.

use comline_formatter::verify::format_checked;
use comline_formatter::{Language, Settings};

fn main() {
    let path = std::env::args().nth(1).expect("usage: fmt <file.ids|file.idp>");
    let path = std::path::Path::new(&path);
    let language = Language::from_path(path).expect("a .ids or .idp file");
    let source = std::fs::read_to_string(path).expect("the file reads");
    match format_checked(&source, language, &Settings::default()) {
        Ok(formatted) => print!("{formatted}"),
        Err(violation) => {
            eprintln!("{violation:#?}");
            std::process::exit(1);
        }
    }
}
