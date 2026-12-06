//! Granular rules: spaces before and after named slots, over the style's.

use comline_formatter::config::{Config, IDF_FILE, KDL_FILE};
use comline_formatter::verify::format_checked;
use comline_formatter::{format, Error, Language, Settings};
use pretty_assertions::assert_eq;

fn config(name: &str, text: &str) -> Result<Config, String> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    Config::load(&path).map_err(|e| e.message)
}

fn settings(rules: &str) -> Settings {
    config(IDF_FILE, &format!("rules = {{\n{rules}\n}}\n")).unwrap().settings()
}

fn schema(source: &str, rules: &str) -> String {
    format_checked(source, Language::Schema, &settings(rules)).unwrap()
}

#[test]
fn a_rule_sets_the_spaces_before_or_after_a_slot() {
    assert_eq!(
        schema("struct User {\n    id: u64\n}\n", "struct::name = { space_before = 3 }\nfield::colon = { space_before = 1 }"),
        "struct   User {\n    id : u64\n}\n"
    );
    // `=` of an annotation belongs to `AnnotationAssignment`, a part of `Annotation`.
    assert_eq!(
        schema("@id = 3\nstruct A {\n    b: u8 = 1\n}\n", "annotation::eq = { space_before = 0 space_after = 0 }"),
        "@id=3\nstruct A {\n    b: u8 = 1\n}\n"
    );
    let package = format("congregation p\nx = 1\n", Language::Package, &settings("assignment::equals = { space_before = 0 }"));
    assert_eq!(package.unwrap(), "congregation p\nx= 1\n");
}

#[test]
fn the_more_specific_selector_wins() {
    assert_eq!(
        schema(
            "const MAX: u32 = 1\nstruct A {\n    b: u8\n}\n",
            "colon = { space_after = 2 }\nfield::colon = { space_after = 1 }"
        ),
        "const MAX:  u32 = 1\nstruct A {\n    b: u8\n}\n"
    );
}

#[test]
fn two_rules_that_disagree_and_neither_wins_are_an_error() {
    let source = "struct A {\n    b: u8\n}\n";
    let error = format(source, Language::Schema, &settings("field::colon = { space_after = 0 }\nfield::type = { space_before = 2 }"))
        .unwrap_err();
    let Error::Rules(conflict) = error else { panic!("{error:?}") };
    assert_eq!(conflict.at, source.find("u8").unwrap());
    let message = conflict.to_string();
    assert!(message.contains("`field.colon` (") && message.contains("`field.type` ("), "{message}");
    assert!(message.contains("format.idf:2:"), "names where each is written: {message}");

    // Agreeing is no conflict.
    assert_eq!(schema(source, "field::colon = { space_after = 2 }\nfield::type = { space_before = 2 }"), "struct A {\n    b:  u8\n}\n");
}

#[test]
fn a_rule_never_joins_two_words_or_moves_a_line_break() {
    assert_eq!(
        schema("struct A {\n    b: u8\n}\n", "struct::keyword = { space_after = 0 }\nstruct::open = { space_after = 3 }"),
        "struct A {\n    b: u8\n}\n"
    );
}

#[test]
fn both_formats_read_the_same_rules() {
    let idf = "rules = {\n    struct::name = { space_before = 3 }\n    \"annotation.eq\" = { space_after = 0 }\n}\n";
    let kdl = "rules {\n    struct.name space_before=3\n    annotation.eq space_after=0\n}\n";
    let (idf, kdl) = (config(IDF_FILE, idf).unwrap(), config(KDL_FILE, kdl).unwrap());
    assert_eq!(idf.settings().rules.len(), 2);
    let selectors = |c: &Config| c.rules.iter().map(|r| (r.selector.to_string(), r.space_before, r.space_after)).collect::<Vec<_>>();
    assert_eq!(selectors(&idf), selectors(&kdl));
    let line = idf.describe().lines().find(|l| l.starts_with("rules.struct.name")).map(str::to_string);
    let line = line.expect("--print-config lists the rule");
    assert!(line.starts_with("rules.struct.name = { space_before = 3 }") && line.ends_with("// the config file"), "{line}");
}

#[test]
fn a_mistake_in_a_rule_is_told() {
    let cases = [
        ("strcut::name = { space_before = 3 }", "no construct is called `strcut`; did you mean `struct`?"),
        ("struct::nmae = { space_before = 3 }", "no slot is called `nmae`; did you mean"),
        ("struct::name = { space_before = 9 }", "`space_before` is a number of spaces from 0 to 8, not 9"),
        ("struct::name = { indent = 3 }", "a rule sets `space_before` or `space_after`, not `indent`"),
        ("struct::name = {}", "the rule for `struct.name` sets nothing"),
        ("struct::name = { space_before = 1 }\n\"struct.name\" = { space_after = 1 }", "the rule for `struct.name` is written twice; first on line 2"),
        ("struct::name = 3", "a rule is `selector = { space_before = n }`"),
    ];
    for (rules, expected) in cases {
        let error = config(IDF_FILE, &format!("rules = {{\n{rules}\n}}\n")).unwrap_err();
        assert!(error.starts_with(expected), "{rules}: {error}");
    }
    let error = config(KDL_FILE, "rules {\n    struct.name 3\n}\n").unwrap_err();
    assert!(error.starts_with("a rule's settings are named"), "{error}");
}

#[test]
fn the_corpus_with_rules_formats_within_the_invariants() {
    let settings = settings(
        "annotation::eq = { space_before = 0 space_after = 0 }\ncolon = { space_before = 1 }\nstruct::name = { space_before = 3 }\nassignment::equals = { space_after = 2 }",
    );
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let source = std::fs::read_to_string(&path).unwrap();
        if let Err(violation) = format_checked(&source, Language::from_path(&path).unwrap(), &settings) {
            panic!("{}: {violation:#?}", path.display());
        }
    }
}
