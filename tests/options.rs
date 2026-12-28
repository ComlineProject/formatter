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

#[test]
fn a_default_preset_alone_changes_nothing() {
    for rest in ["", "\nfields = aligned", "\nrules = {\n    colon = { space_after = 2 }\n}"] {
        let (named, without) = (settings(&format!("annotations = spaced\ncolons = after{rest}")), settings(rest));
        let rules = |settings: &Settings| settings.rules.iter().map(|r| (r.selector.clone(), r.before, r.after)).collect::<Vec<_>>();
        assert_eq!(rules(&named), rules(&without), "{rest}");
        // Everything else, without the rules: they say which line they're on.
        assert_eq!(Settings { rules: vec![], ..named }, Settings { rules: vec![], ..without }, "{rest}");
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

    /// Text for the rules below to change, and a config's formatting of it.
    fn formatted(path: &Path) -> String {
        let source = "@id = 3\nstruct User {\n    @validators = [Range(min = 1)]\n    name: string\n}\n";
        format_checked(source, Language::Schema, &Config::load(path).unwrap().settings()).unwrap()
    }

    #[test]
    fn a_file_that_only_extends_another_formats_as_it_does() {
        let dir = tempfile::tempdir().unwrap();
        // Each has a rule of its own over one of a preset's.
        for (name, base) in [
            ("a broader one", "annotations = tight\nrules = {\n    eq = { space_before = 2 space_after = 2 }\n}\n"),
            ("same selector", "colons = around\nrules = {\n    colon = { space_before = 0 space_after = 2 }\n}\n"),
            ("the other side", "colons = around\nrules = {\n    colon = { space_after = 2 }\n}\n"),
        ] {
            let base = write(dir.path(), &format!("{name}/format.idf"), base);
            let once = write(dir.path(), &format!("{name}/once/format.idf"), "extends = \"../format.idf\"\n");
            let twice = write(dir.path(), &format!("{name}/twice/{KDL_FILE}"), "extends \"../once/format.idf\"\n");
            let expected = formatted(&base);
            assert_ne!(expected, format_checked(&expected, Language::Schema, &Default::default()).unwrap(), "{name}");
            assert_eq!(formatted(&once), expected, "{name}");
            assert_eq!(formatted(&twice), expected, "{name}, twice");
        }
    }

    #[test]
    fn a_files_preset_and_rules_go_over_all_it_extends() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "format.idf", "rules = {\n    field::colon = { space_before = 3 space_after = 3 }\n}\n");
        let preset = write(dir.path(), "a/format.idf", "extends = \"../format.idf\"\ncolons = around\n");
        assert!(formatted(&preset).contains("name :   string"), "{}", formatted(&preset));
        let rule = write(dir.path(), "a/b/format.idf", "extends = \"../format.idf\"\nrules = {\n    colon = { space_before = 0 space_after = 2 }\n}\n");
        assert!(formatted(&rule).contains("name:  string"), "{}", formatted(&rule));
    }

    #[test]
    fn a_default_preset_goes_over_all_it_extends() {
        let dir = tempfile::tempdir().unwrap();
        let defaults = write(dir.path(), "defaults/format.idf", "");
        for (base, own, same_as) in [
            ("colons = around", "colons = after", ""),
            ("annotations = tight", "annotations = spaced", ""),
            // Rules, of a more specific selector or of the slot next to it.
            ("rules = {\n    field::colon = { space_before = 3 }\n}", "colons = after", ""),
            ("rules = {\n    field::name = { space_after = 3 }\n}", "colons = after", ""),
            ("rules = {\n    eq = { space_before = 2 space_after = 2 }\n}", "annotations = spaced", ""),
            // Only the gaps the preset is about.
            ("annotations = tight\ncolons = around", "colons = after", "annotations = tight"),
            (
                "rules = {\n    colon = { space_before = 2 space_after = 2 }\n}",
                "colons = after",
                "rules = {\n    colon = { space_after = 2 }\n}",
            ),
            // The file's own rule is still over its preset.
            (
                "colons = around",
                "colons = after\nrules = {\n    colon = { space_before = 2 }\n}",
                "rules = {\n    colon = { space_before = 2 }\n}",
            ),
        ] {
            let base_path = write(dir.path(), "format.idf", &format!("{base}\n"));
            let once = write(dir.path(), "once/format.idf", &format!("extends = \"../format.idf\"\n{own}\n"));
            let twice = write(dir.path(), &format!("twice/{KDL_FILE}"), "extends \"../once/format.idf\"\n");
            let expected = formatted(&write(dir.path(), "expected/format.idf", &format!("{same_as}\n")));
            assert_ne!(formatted(&base_path), formatted(&defaults), "{base}");
            assert_eq!(formatted(&once), expected, "{own}\nover\n{base}");
            assert_eq!(formatted(&twice), expected, "{own}\nover\n{base}, twice");
        }
    }

    #[test]
    fn fields_align_again_under_a_default_preset() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "format.idf", "fields = aligned\ncolons = around\n");
        let own = write(dir.path(), "a/format.idf", "extends = \"../format.idf\"\ncolons = after\n");
        let source = "struct A {\n    id: u64\n    nickname: string\n}\n";
        assert_eq!(
            format_checked(source, Language::Schema, &Config::load(&own).unwrap().settings()).unwrap(),
            "struct A {\n    id:       u64\n    nickname: string\n}\n"
        );
        // --print-config has both, and says which is whose.
        let described = Config::load(&own).unwrap().describe();
        let rules: Vec<&str> = described.lines().filter(|l| l.starts_with("rules.colon = ")).collect();
        assert_eq!(rules.len(), 2, "{described}");
        assert!(rules[0].starts_with("rules.colon = { space_before = 1 }") && rules[0].contains("// extended from "), "{described}");
        assert!(
            rules[1].starts_with("rules.colon = { space_before = style }") && rules[1].ends_with("// preset colons = after"),
            "{described}"
        );
    }

    #[test]
    fn a_rule_written_twice_is_about_the_file_it_is_in() {
        let dir = tempfile::tempdir().unwrap();
        // Places in this one that the file below doesn't have, or that are
        // inside a character of it.
        let base = "// \u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\ncolons = around\nrules = {\n    colon = { space_after = 2 }\n}\n";
        write(dir.path(), "format.idf", base);
        for padding in 0..4 {
            let text = format!("extends = \"../format.idf\"\n// {}{}\n", "x".repeat(padding), "\u{e9}".repeat(40));
            let extending = write(dir.path(), "a/format.idf", &text);
            assert!(Config::load(&extending).is_ok(), "{:?}", Config::load(&extending));
        }

        // The same selector as the other file's is fine, but not twice here.
        let twice = "extends = \"../format.idf\"\nrules = {\n    colon = { space_after = 1 }\n    colon = { space_after = 3 }\n}\n";
        let error = Config::load(&write(dir.path(), "a/format.idf", twice)).unwrap_err();
        assert_eq!(error.at, Some((4, 5)));
        assert!(error.message.ends_with("written twice; first on line 3"), "{error}");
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
