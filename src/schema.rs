//! The default style for schemas (`.ids`).
//!
//! The layout comes from two things:
//! - [`Marks`]: what the tree says about each token. Does it start an item
//!   (a declaration, a field, a function, ...), end a line prefix (a `///`
//!   line, an annotation), open or close a block (`struct A { ... }`, always
//!   broken) or a group (`f(a, b)`, broken only when it doesn't fit)?
//! - [`separator`]: what goes between two tokens, from those marks and the
//!   tokens' text. This is the style's rule table; `docs/config.md` is where
//!   it becomes configurable.
//!
//! [`crate::layout`] does the rest, comments included.

use crate::doc::Doc;
use crate::layout::{self, Bracket, Sep};
use crate::rules;
use crate::settings::{Braces, EmptyBlocks, Fields, Settings};
use crate::tokens::Tokens;

/// Nodes that each start on a line of their own, inside a block or at the
/// top of the file.
const ITEMS: &[&str] = &[
    "Declaration",
    "Field",
    "EnumVariant",
    "Function",
    "ValidatorProperty",
    "ValidateBlock",
    "AssertCall",
    "Setting",
    "ErrorMessage",
];

/// Owners of a `{ ... }` that holds items: always broken, one item a line.
const BLOCKS: &[&str] = &["Struct", "Enum", "Protocol", "Error", "Validator", "ValidateBlock", "Settings"];

/// Owners of brackets around an inline list: flat when it fits, one element a
/// line when it doesn't. Padded ones have a space inside the brackets when
/// flat: `{ a = 1 }`, but `f(a)` and `use a::{B, C}`.
const GROUPS: &[(&str, bool)] = &[
    ("Function", false),
    ("AssertCall", false),
    ("AnnotationCallArgs", false),
    ("AnnotationList", false),
    ("AnnotationDict", true),
    ("MultiPath", false),
    ("UnionType", false),
];

/// What the tree says about each token, by index.
struct Marks {
    item_start: Vec<bool>,
    /// The last token of a line prefix: a `///` line, or an annotation
    /// anywhere but on an argument.
    prefix_end: Vec<bool>,
    open: Vec<Option<Bracket>>,
    close: Vec<Option<Bracket>>,
    /// The gap before this token is inside an f-string, where it's text.
    in_string: Vec<bool>,
    /// The first token of a `union(...)` member.
    union_member: Vec<bool>,
    /// A `[` or `]` of an array type: `u8[max 3]`.
    array_bracket: Vec<bool>,
}

impl Marks {
    fn of(tokens: &Tokens<'_>) -> Marks {
        let n = tokens.tokens.len();
        let mut marks = Marks {
            item_start: vec![false; n],
            prefix_end: vec![false; n],
            open: vec![None; n],
            close: vec![None; n],
            in_string: vec![false; n],
            union_member: vec![false; n],
            array_bracket: vec![false; n],
        };

        let mut cursor = tokens.tree.walk();
        loop {
            let node = cursor.node();
            let within = tokens.within(node.byte_range());
            if !within.is_empty() {
                let (first, last) = (within.start, within.end - 1);
                let kind = node.kind();
                if ITEMS.contains(&kind) {
                    marks.item_start[first] = true;
                }
                match kind {
                    "DocLine" => marks.prefix_end[last] = true,
                    "Annotation" if !on_an_argument(node) => marks.prefix_end[last] = true,
                    "FString" => marks.in_string[first + 1..=last].iter_mut().for_each(|m| *m = true),
                    "UnionType_members_vec_contents" => {
                        let mut members = node.walk();
                        for member in node.named_children(&mut members).filter(|m| !m.is_extra()) {
                            let member = tokens.within(member.byte_range());
                            if !member.is_empty() {
                                marks.union_member[member.start] = true;
                            }
                        }
                    }
                    "ArrayType__open" | "ArrayType__close" => marks.array_bracket[first] = true,
                    _ => {}
                }
                if let Some((owner, side)) = kind.rsplit_once("__") {
                    let bracket = if BLOCKS.contains(&owner) {
                        Some(Bracket::Block)
                    } else {
                        GROUPS.iter().find(|(o, _)| *o == owner).map(|(_, padded)| Bracket::Group { padded: *padded })
                    };
                    match side {
                        "open" => marks.open[first] = bracket,
                        "close" => marks.close[first] = bracket,
                        _ => {}
                    }
                }
            }

            if cursor.goto_first_child() {
                continue;
            }
            loop {
                if cursor.goto_next_sibling() {
                    break;
                }
                if !cursor.goto_parent() {
                    return marks;
                }
            }
        }
    }
}

/// Whether an `Annotation` is on a function's argument, where it stays on
/// the argument's line: `f(@unverified note: string)`.
fn on_an_argument(annotation: rust_sitter::tree_sitter::Node<'_>) -> bool {
    let mut node = annotation;
    while let Some(parent) = node.parent() {
        if parent.kind() == "Annotations" {
            return parent.parent().is_some_and(|owner| owner.kind() == "Argument");
        }
        node = parent;
    }
    false
}

/// The style's rule for the gap before token `next`.
fn separator(tokens: &Tokens<'_>, settings: &Settings, marks: &Marks, next: usize) -> Sep {
    let prev = next - 1;
    if marks.in_string[next] {
        return Sep::Verbatim;
    }
    if marks.prefix_end[prev] {
        return Sep::Break { keep_blank_lines: false };
    }
    match (marks.open[prev], marks.close[next]) {
        (Some(Bracket::Block), Some(Bracket::Block)) => return empty_block(settings),
        (Some(Bracket::Block), _) | (_, Some(Bracket::Block)) => {
            return Sep::Break { keep_blank_lines: false }
        }
        _ => {}
    }
    if marks.item_start[next] {
        return Sep::Break { keep_blank_lines: true };
    }
    if marks.open[next] == Some(Bracket::Block) && settings.braces == Braces::NextLine {
        return Sep::Break { keep_blank_lines: false };
    }
    match (marks.open[prev], marks.close[next]) {
        (Some(Bracket::Group { .. }), Some(Bracket::Group { .. })) => return Sep::None,
        (Some(Bracket::Group { padded }), _) | (_, Some(Bracket::Group { padded })) => {
            return if padded { Sep::Line } else { Sep::SoftLine };
        }
        _ => {}
    }
    if marks.union_member[next] {
        return Sep::Line;
    }

    let (p, n) = (text(tokens, prev), text(tokens, next));
    let sep = match (p, n) {
        ("->", _) | (_, "->") => Sep::Space,
        (_, "," | ";" | ":") => Sep::None,
        (",", _) => Sep::Line,
        (":", _) => Sep::Space,
        ("@", _) => Sep::None,
        (".", _) | (_, ".") | ("::", _) | (_, "::") => Sep::None,
        (_, "(") | ("(", _) | (_, ")") => Sep::None,
        _ if marks.array_bracket[next] || (marks.array_bracket[prev] && p == "[") => Sep::None,
        _ => Sep::Space,
    };
    // Never let two words run together: `optional` `name` is two tokens only
    // while something separates them.
    if sep == Sep::None && ends_in_word(p) && starts_with_word(n) {
        Sep::Space
    } else {
        sep
    }
}

/// What goes between the brackets of a block with nothing in it.
pub(crate) fn empty_block(settings: &Settings) -> Sep {
    match settings.empty_blocks {
        EmptyBlocks::Closed => Sep::None,
        EmptyBlocks::Open => Sep::Break { keep_blank_lines: false },
    }
}

/// A token's text for the rules to match: without the line end a `///` line
/// runs to.
fn text<'s>(tokens: &Tokens<'s>, index: usize) -> &'s str {
    tokens.text(&tokens.tokens[index].range).trim_end()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn ends_in_word(text: &str) -> bool {
    text.chars().last().is_some_and(is_word)
}

fn starts_with_word(text: &str) -> bool {
    text.chars().next().is_some_and(is_word)
}

/// Lay `tokens` out; `spaces` are the rules' ([`crate::rules::spaces`]).
pub fn build(
    tokens: &Tokens<'_>,
    settings: &Settings,
    spaces: &[Option<rules::Applied>],
    explain: &mut Vec<crate::Explanation>,
) -> Doc {
    let marks = Marks::of(tokens);
    let style = |next| separator(tokens, settings, &marks, next);
    let mut seps = rules::separators(tokens, &settings.rules, spaces, style, explain);
    if settings.fields == Fields::Aligned {
        crate::align::fields(tokens, settings, &marks.open, &marks.close, spaces, &mut seps, explain);
    }
    layout::build(tokens, settings, &marks.open, &marks.close, |next| seps[next])
}
