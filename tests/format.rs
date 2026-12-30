//! The formatter's output, held to the invariants over the corpus, and the
//! baseline layout's normalisations.

use std::path::Path;

use comline_formatter::settings::{Indent, Newline};
use comline_formatter::verify::format_checked;
use comline_formatter::{Language, Settings};
use pretty_assertions::assert_eq;

fn corpus() -> Vec<(String, Language, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, Language::from_path(&path).unwrap(), std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

#[test]
fn every_corpus_file_formats_within_the_invariants() {
    let settings = [
        Settings::default(),
        Settings { indent: Indent::Tabs, newline: Newline::Crlf, max_blank_lines: 0, ..Settings::default() },
        Settings { indent: Indent::Spaces(2), max_blank_lines: 3, ..Settings::default() },
    ];
    for (name, language, source) in corpus() {
        for settings in &settings {
            if let Err(violation) = format_checked(&source, language, settings) {
                panic!("{name} with {settings:?}: {violation:#?}");
            }
        }
    }
}

#[test]
fn crlf_sources_format_like_lf_ones() {
    for (name, language, source) in corpus() {
        let crlf = source.replace('\n', "\r\n");
        let settings = Settings::default();
        assert_eq!(
            format_checked(&crlf, language, &settings).unwrap(),
            format_checked(&source, language, &settings).unwrap(),
            "{name}"
        );
    }
}

fn format(source: &str) -> String {
    format_checked(source, Language::Schema, &Settings::default()).unwrap()
}

fn format_package(source: &str) -> String {
    format_checked(source, Language::Package, &Settings::default()).unwrap()
}

#[test]
fn a_block_holds_one_item_a_line_whatever_the_source_did() {
    assert_eq!(
        format("struct   A {   b:    u8[max   3]  c :string }"),
        "struct A {\n    b: u8[max 3]\n    c: string\n}\n"
    );
    assert_eq!(format("enum E { X Y }\nstruct Empty {\n}\n"), "enum E {\n    X\n    Y\n}\nstruct Empty {}\n");
}

#[test]
fn blank_lines_are_kept_between_items_capped_and_dropped_inside_braces() {
    assert_eq!(
        format("\n\n\nstruct A {\n\n\n    b: u8\n\n\n    c: u8\n\n}\n\n\n\nstruct C {\n    d: u8\n}\n\n\n"),
        "struct A {\n    b: u8\n\n    c: u8\n}\n\nstruct C {\n    d: u8\n}\n"
    );
}

#[test]
fn docstrings_and_annotations_each_take_a_line_except_on_an_argument() {
    assert_eq!(
        format("/// A.\n/// B.\n@deprecated = \"no\" @id = 3 struct A { @validators = [V(min = 1,max = 2)] b: u8 }\n"),
        "/// A.\n/// B.\n@deprecated = \"no\"\n@id = 3\nstruct A {\n    @validators = [V(min = 1, max = 2)]\n    b: u8\n}\n"
    );
    assert_eq!(
        format("protocol P { function f( @unverified(bounded_size = \"x\") note : string ,b: u8 )->( ) ! E , F ; }"),
        "protocol P {\n    function f(@unverified(bounded_size = \"x\") note: string, b: u8) -> () ! E, F;\n}\n"
    );
}

#[test]
fn a_group_breaks_one_element_a_line_when_it_doesnt_fit() {
    let long = "protocol P {\n    function send(subject: string, body: string, recipients: char[max 64][max 16], sent_at: u64) -> u64;\n}\n";
    assert_eq!(
        format(long),
        "protocol P {\n    function send(\n        subject: string,\n        body: string,\n        recipients: char[max 64][max 16],\n        sent_at: u64\n    ) -> u64;\n}\n"
    );
    // And joins back up when it does.
    assert_eq!(format("use a::{\n    B,\n    C\n}\n"), "use a::{B, C}\n");
}

#[test]
fn dictionaries_are_padded_and_unions_space_their_members() {
    assert_eq!(
        format("@unverified = {schema_agreement = \"x\"}\nprotocol P {\n    function f() -> union( u8   string );\n}\n"),
        "@unverified = { schema_agreement = \"x\" }\nprotocol P {\n    function f() -> union(u8 string);\n}\n"
    );
}

#[test]
fn a_constants_item_is_laid_out_as_a_dictionary() {
    assert_eq!(
        format("const   A:Registry={  }\nconst B : Registry = {uri=\"https://r.test\"}\n"),
        "const A: Registry = {}\nconst B: Registry = { uri = \"https://r.test\" }\n"
    );
    let long = "https://registry.example.com/a/path/long/enough/that/the/whole/item/does/not/fit/on/one/line";
    assert_eq!(
        format(&format!("const C: Registry = {{ uri = \"{long}\" }}\n")),
        format!("const C: Registry = {{\n    uri = \"{long}\"\n}}\n")
    );
}

#[test]
fn an_f_string_is_text() {
    let source = "validator V for u8 {\n    validate {\n        assert(value > 1, f\"{value.name}  is  {params.min} \")\n    }\n}\n";
    assert_eq!(format(source), source);
}

#[test]
fn comments_keep_their_line_and_take_the_indentation() {
    assert_eq!(
        format("// head\nstruct A {   // why\n      // lead\n  b: u8   /* inline */\n        // last\n}"),
        "// head\nstruct A { // why\n    // lead\n    b: u8 /* inline */\n    // last\n}\n"
    );
}

#[test]
fn a_line_comment_breaks_a_group_and_a_block_comment_stays_inline() {
    assert_eq!(
        format("protocol P {\n    function f(a: u8, // why\n b: u8);\n}\n"),
        "protocol P {\n    function f(\n        a: u8, // why\n        b: u8\n    );\n}\n"
    );
    assert_eq!(format("struct A /* x */ {\n    b: u8\n}\n"), "struct A /* x */ {\n    b: u8\n}\n");
}

#[test]
fn trailing_whitespace_goes_even_inside_comments() {
    assert_eq!(format("/// Doc.   \n// c  \nstruct A {\n    b: u8\n}\n"), "/// Doc.\n// c\nstruct A {\n    b: u8\n}\n");
}

#[test]
fn an_empty_file_stays_empty() {
    assert_eq!(format(""), "");
    assert_eq!(format("\n\n  \n"), "");
}

#[test]
fn a_package_has_one_entry_a_line() {
    assert_eq!(
        format_package("\ncongregation   p\nx  =  1   y=2\n\n\n\nz = \"a\"\n"),
        "congregation p\nx = 1\ny = 2\n\nz = \"a\"\n"
    );
}

#[test]
fn a_dictionary_or_list_stays_broken_where_its_author_broke_it() {
    let source = "congregation p\na = {\n    b = { c = 1   d = [1,2] }\n}\ne = [\n    \"x\" ,\n\n    \"y\"\n]\n";
    assert_eq!(
        format_package(source),
        "congregation p\na = {\n    b = { c = 1 d = [1, 2] }\n}\ne = [\n    \"x\",\n\n    \"y\"\n]\n"
    );
    assert_eq!(format_package("congregation p\na = { b = {\n} }\n"), "congregation p\na = { b = {} }\n");
}

#[test]
fn a_dictionary_that_doesnt_fit_breaks_and_then_stays_broken() {
    let long = "congregation p\nmap = { rust = { type = \"comline_runtime::handshake::v2::Handshake2\" package = \"comline-runtime\" } typescript = { type = \"Handshake2\" package = \"@comline/runtime\" } }\n";
    let broken = "congregation p\nmap = {\n    rust = { type = \"comline_runtime::handshake::v2::Handshake2\" package = \"comline-runtime\" }\n    typescript = { type = \"Handshake2\" package = \"@comline/runtime\" }\n}\n";
    assert_eq!(format_package(long), broken);
    assert_eq!(format_package(broken), broken);
}
