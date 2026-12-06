//! The config file: both formats read to the same configuration, values in
//! layers, errors that say where, and the search for the file.

use std::path::Path;

use comline_formatter::config::{self, Config, IndentKind, Layer, IDF_FILE, KDL_FILE};
use comline_formatter::settings::{Braces, EmptyBlocks, Fields, Indent, Newline};
use comline_formatter::{format, Language, Settings};
use pretty_assertions::assert_eq;

const IDF: &str = "// Formatting for the acme schemas.
style_edition = 1
indent = tabs
blank_lines = collapse
max_blank_lines = 2
max_width = 120
newline = \"crlf\"
empty_blocks = open
";

const KDL: &str = "// Formatting for the acme schemas.
style_edition 1
indent tabs
blank_lines collapse
max_blank_lines 2
max_width 120
newline crlf
empty_blocks open
";

fn load(name: &str, text: &str) -> Result<Config, config::ConfigError> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    Config::load(&path).map_err(|mut e| {
        e.path = Path::new(name).to_path_buf();
        e
    })
}

#[test]
fn no_file_is_the_editions_defaults() {
    assert_eq!(Config::default().settings(), Settings::default());
}

#[test]
fn both_formats_read_to_the_same_configuration() {
    let (idf, kdl) = (load(IDF_FILE, IDF).unwrap(), load(KDL_FILE, KDL).unwrap());
    assert_eq!(idf, kdl);
    assert_eq!(
        idf.settings(),
        Settings {
            indent: Indent::Tabs,
            tab_width: 4,
            max_width: 120,
            newline: Newline::Crlf,
            max_blank_lines: 2,
            empty_blocks: EmptyBlocks::Open,
            braces: Braces::SameLine,
            fields: Fields::Plain,
            rules: vec![],
        }
    );
}

#[test]
fn each_value_keeps_the_layer_it_came_from() {
    let config = load(IDF_FILE, IDF).unwrap();
    assert_eq!(config.indent.value, IndentKind::Tabs);
    assert_eq!(config.indent.from, Layer::Preset { group: "indent", member: "tabs" });
    // The preset said 0; the file's own setting is the layer above it.
    assert_eq!(config.max_blank_lines.from, Layer::File);
    assert!(matches!(config.tab_width.from, Layer::Edition(_)));
    assert_eq!(
        config.describe(),
        "style_edition = 1   // the config file
indent = tabs       // preset indent = tabs
indent_width = 4    // style edition 1
tab_width = 4       // style edition 1
max_width = 120     // the config file
newline = crlf      // the config file
max_blank_lines = 2 // the config file
empty_blocks = open // preset empty_blocks = open
braces = same_line  // style edition 1
fields = plain      // style edition 1
"
    );
}

#[test]
fn a_mistake_is_told_with_its_line_and_column() {
    let cases = [
        (IDF_FILE, "indent = tabs\nmax_witdh = 120\n", "format.idf:2:1: unknown setting `max_witdh`"),
        (KDL_FILE, "indent tabs\nmax_witdh 120\n", "comline-format.kdl:2:1: unknown setting `max_witdh`"),
        (IDF_FILE, "indent = tab\n", "format.idf:1:1: `indent` has no preset `tab`: it has `spaces`, `tabs`"),
        (IDF_FILE, "max_width = 120\nmax_width = 80\n", "format.idf:2:1: `max_width` is set twice; first on line 1"),
        (IDF_FILE, "max_width = 5\n", "format.idf:1:1: `max_width` is from 20 to 1000, not 5"),
        (IDF_FILE, "style_edition = 9\n", "format.idf:1:1: style edition 9 isn't one this formatter knows (it knows 1)"),
        (IDF_FILE, "tab_width = \"wide\"\n", "format.idf:1:1: `tab_width` is a number, not `wide`"),
        (IDF_FILE, "indent = { a = 1 }\n", "format.idf:1:1: `indent` names a preset (`spaces`, `tabs`), not a dictionary"),
        (KDL_FILE, "max_width 100 120\n", "comline-format.kdl:1:1: `max_width` takes one value"),
        (IDF_FILE, "indent tabs\n", "format.idf:1:"),
        (KDL_FILE, "indent {\n", "comline-format.kdl:1:"),
    ];
    for (name, text, expected) in cases {
        let error = load(name, text).unwrap_err().to_string();
        assert!(error.starts_with(expected), "{text:?}: {error}");
    }
}

#[test]
fn the_nearest_file_is_the_whole_configuration() {
    let root = tempfile::tempdir().unwrap();
    let deep = root.path().join("a/b/c");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(root.path().join(IDF_FILE), "indent = tabs\nmax_width = 80\n").unwrap();
    std::fs::write(root.path().join("a").join(KDL_FILE), "max_width 120\n").unwrap();

    assert_eq!(config::find(&deep).unwrap(), Some(root.path().join("a").join(KDL_FILE)));
    // Nothing merges in from the file further up.
    let config = config::for_dir(&deep).unwrap();
    assert_eq!((config.indent.value, config.max_width.value), (IndentKind::Spaces, 120));

    std::fs::write(root.path().join("a").join(IDF_FILE), "").unwrap();
    let error = config::find(&deep).unwrap_err().to_string();
    assert!(error.contains("has both format.idf and comline-format.kdl"), "{error}");
}

#[test]
fn the_settings_reach_the_output() {
    let settings = load(IDF_FILE, "indent = tabs\nempty_blocks = open\n").unwrap().settings();
    assert_eq!(
        format("struct A { b: u8 }\nstruct E {}\n", Language::Schema, &settings).unwrap(),
        "struct A {\n\tb: u8\n}\nstruct E {\n}\n"
    );
    assert_eq!(
        format("congregation p\na = {\n}\n", Language::Package, &settings).unwrap(),
        "congregation p\na = {\n}\n"
    );
}
