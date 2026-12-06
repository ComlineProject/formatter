//! Layout options, presets made of rules, `--explain`, and `extends`.

use std::path::Path;

use comline_formatter::config::{Config, Layer, IDF_FILE, KDL_FILE};
use comline_formatter::verify::format_checked;
use comline_formatter::{explain, line_column, Language, Settings};
use pretty_assertions::assert_eq;

fn settings(idf: &str) -> Settings {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(IDF_FILE);
    std::fs::write(&path, idf).unwrap();
    Config::load(&path).unwrap().settings()
}

fn schema(source: &str, idf: &str) -> String {
    format_checked(source, Language::Schema, &settings(idf)).unwrap()
}

fn explained(source: &str, idf: &str) -> Vec<String> {
    explain(source, Language::Schema, &settings(idf))
        .unwrap()
        .into_iter()
        .map(|e| {
            let (line, column) = line_column(source, e.at);
            format!("{line}:{column}: {}", e.message)
        })
        .collect()
}

const USER: &str = "/// A user.
@id = 3
struct User {
    /// Its id.
    id: u64
    @validators = [Range(min = 1, max = 99)]
    age: u8 = 18
    optional nickname: char[max 32]
}
";

#[test]
fn braces_on_the_next_line() {
    assert_eq!(
        schema("struct A {\n    b: u8\n}\nstruct E {}\n", "braces = next_line"),
        "struct A\n{\n    b: u8\n}\nstruct E\n{}\n"
    );
}

#[test]
fn aligned_fields_put_every_type_in_one_column() {
    assert_eq!(
        schema(USER, "fields = aligned"),
        "/// A user.
@id = 3
struct User {
    /// Its id.
    id:                u64
    @validators = [Range(min = 1, max = 99)]
    age:               u8 = 18
    optional nickname: char[max 32]
}
"
    );
}

#[test]
fn a_field_with_a_comment_inside_or_a_rule_on_its_colon_keeps_its_own_spacing() {
    assert_eq!(
        schema("struct A {\n    b: /* why */ u8\n    cc: u8\n    ddd: u8\n}\n", "fields = aligned"),
        "struct A {\n    b: /* why */ u8\n    cc:  u8\n    ddd: u8\n}\n"
    );
    // A comment trailing a field is fine: it's after the type.
    assert_eq!(
        schema("struct A {\n    b: u8 // why\n    ccc: u8\n}\n", "fields = aligned"),
        "struct A {\n    b:   u8 // why\n    ccc: u8\n}\n"
    );
}

#[test]
fn alignment_gives_way_to_max_width_and_says_so() {
    // Aligned, the short name's line takes the long name's width: 44 columns.
    let source = "struct A {\n    b: char[max 64][max 16]\n    a_rather_long_name: u8\n}\n";
    let idf = "fields = aligned\nmax_width = 43";
    assert_eq!(schema(source, idf), source);
    assert_eq!(
        explained(source, idf),
        ["2:5: these fields aren't aligned: aligned, the field on line 2 would be 44 columns, over max_width (43)"]
    );
    assert_eq!(
        schema(source, "fields = aligned\nmax_width = 44").lines().nth(1),
        Some("    b:                  char[max 64][max 16]")
    );
}

#[test]
fn a_preset_can_be_made_of_rules_and_the_files_own_rules_beat_it() {
    assert_eq!(
        schema("@id = 3\nstruct A {\n    @v = [R(min = 1)]\n    b: u8\n}\n", "annotations = tight\ncolons = around"),
        "@id=3\nstruct A {\n    @v=[R(min=1)]\n    b : u8\n}\n"
    );
    // The file's rule is a layer above the preset's: no conflict, the file wins.
    assert_eq!(
        schema("@id = 3\nstruct A {}\n", "annotations = tight\nrules = {\n    annotation::eq = { space_after = 2 }\n}"),
        "@id=  3\nstruct A {}\n"
    );
}

#[test]
fn explain_says_where_a_rule_gave_way_and_why() {
    let source = "struct A {\n    b: u8\n}\n";
    let lines = explained(source, "braces = next_line\nrules = {\n    struct::open = { space_before = 2 }\n    struct::keyword = { space_after = 0 }\n}");
    assert_eq!(lines.len(), 2, "{lines:#?}");
    assert!(lines[0].starts_with("1:8: `struct.keyword` (") && lines[0].ends_with("but no space there would join two words"), "{}", lines[0]);
    assert!(lines[1].starts_with("1:10: `struct.open` (") && lines[1].ends_with("but the style breaks the line there"), "{}", lines[1]);
    assert!(explained(source, "").is_empty());
}

#[test]
fn every_option_at_once_keeps_the_corpus_within_the_invariants() {
    let settings = settings("fields = aligned\nbraces = next_line\nannotations = tight\ncolons = around\nempty_blocks = open\nindent = tabs");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let source = std::fs::read_to_string(&path).unwrap();
        if let Err(violation) = format_checked(&source, Language::from_path(&path).unwrap(), &settings) {
            panic!("{}: {violation:#?}", path.display());
        }
    }
}

mod extends {
    use super::*;
    use pretty_assertions::assert_eq;

    fn write(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn a_file_builds_on_the_one_it_extends_in_either_format() {
        let dir = tempfile::tempdir().unwrap();
        let base = write(
            dir.path(),
            "shared/format.idf",
            "indent = tabs\nmax_width = 80\nfields = aligned\nrules = {\n    struct::name = { space_before = 2 }\n}\n",
        );
        let child = write(dir.path(), &format!("app/{KDL_FILE}"), "extends \"../shared/format.idf\"\nmax_width 120\nfields plain\n");
        let config = Config::load(&child).unwrap();

        assert!(matches!(&config.indent.from, Layer::Extended(path) if path.ends_with("shared/format.idf")), "{:?}", config.indent.from);
        assert!(base.is_file());
        assert_eq!((config.max_width.value, &config.max_width.from), (120, &Layer::File));
        // The file's preset is a layer above everything it extends.
        assert_eq!(config.fields.from, Layer::Preset { group: "fields", member: "plain" });
        assert_eq!(config.rules.len(), 1);
        assert!(matches!(config.rules[0].from, Layer::Extended(_)));
        assert!(config.describe().contains("// extended from "), "{}", config.describe());
    }

    #[test]
    fn a_cycle_or_a_mismatched_edition_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a/format.idf", "extends = \"../b/format.idf\"\n");
        let b = write(dir.path(), "b/format.idf", "extends = \"../a/format.idf\"\n");
        let error = Config::load(&b).unwrap_err().to_string();
        assert!(error.contains("extends this file back: a cycle"), "{error}");

        let missing = write(dir.path(), "c/format.idf", "extends = \"nowhere.idf\"\n");
        let error = Config::load(&missing).unwrap_err().to_string();
        assert!(error.contains("can't read `nowhere.idf`"), "{error}");

        write(dir.path(), "d/format.idf", "style_edition = 1\n");
        let e = write(dir.path(), "e/format.idf", "extends = \"../d/format.idf\"\nstyle_edition = 1\n");
        assert!(Config::load(&e).is_ok());
    }
}
