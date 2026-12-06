//! Parsing a file into tree-sitter's tree, with core's own grammars.
//!
//! The formatter reads the raw tree rather than core's typed AST: the typed
//! AST drops the `extras` (whitespace and comments), and a formatter that
//! loses a comment is wrong whatever else it gets right.

use std::ops::Range;
use std::path::Path;

use comline_core::package::config::idl::grammar as package_grammar;
use comline_core::schema::idl::grammar as schema_grammar;
use rust_sitter::tree_sitter::{Node, Parser, Tree};

/// Which of Comline's two languages a file is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// A schema, `.ids`.
    Schema,
    /// A package config, `.idp`.
    Package,
}

impl Language {
    /// The language a path's extension names, if it names one.
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "ids" => Some(Self::Schema),
            "idp" => Some(Self::Package),
            _ => None,
        }
    }

    pub(crate) fn tree_sitter(self) -> rust_sitter::tree_sitter::Language {
        match self {
            Self::Schema => schema_grammar::language(),
            Self::Package => package_grammar::language(),
        }
    }
}

/// Why a file can't be formatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyntaxError {
    /// The file doesn't parse. The ranges are the erroneous or missing
    /// pieces tree-sitter recovered around. A file with one is never
    /// formatted: rewriting around a guess risks changing what it says.
    Invalid { ranges: Vec<Range<usize>> },
    /// Text that is neither a token, a comment nor whitespace: something the
    /// tree has that the formatter doesn't know where to put. Refused rather
    /// than dropped.
    Unaccounted { range: Range<usize> },
}

/// Parse `source` as `language`, refusing a file with any syntax error.
pub fn parse(source: &str, language: Language) -> Result<Tree, SyntaxError> {
    let mut parser = Parser::new();
    parser
        .set_language(&language.tree_sitter())
        .expect("core's grammars load");
    let tree = parser
        .parse(source, None)
        .expect("a parser with a language and no timeout always returns a tree");

    let root = tree.root_node();
    if root.has_error() {
        return Err(SyntaxError::Invalid { ranges: error_ranges(root) });
    }
    Ok(tree)
}

/// Every `ERROR` and missing node below `root`, in document order, found
/// without recursing.
fn error_ranges(root: Node<'_>) -> Vec<Range<usize>> {
    let mut ranges = vec![];
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node.is_error() || node.is_missing() {
            ranges.push(node.byte_range());
        } else if node.has_error() && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return ranges;
            }
        }
    }
}
