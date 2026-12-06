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
//! Comments go where they were written, whatever the rule says: one on the
//! previous token's line stays there, one on its own line keeps its line,
//! and a line comment always ends its line ([`Builder::gap`]).

use crate::doc::Doc;
use crate::gap::{Comment, Gap, Spacing};
use crate::settings::Settings;
use crate::tokens::{CommentStyle, Tokens};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bracket {
    Block,
    Group { padded: bool },
}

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

/// What goes between two tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sep {
    None,
    Space,
    /// A space, or a line break when the group breaks.
    Line,
    /// Nothing, or a line break when the group breaks.
    SoftLine,
    /// A line break, with the blank lines the author wrote (capped) when
    /// `keep_blank_lines`.
    Break { keep_blank_lines: bool },
    /// The gap as written: inside an f-string, where it's text.
    Verbatim,
}

/// The style's rule for the gap before token `next`.
fn separator(tokens: &Tokens<'_>, marks: &Marks, next: usize) -> Sep {
    let prev = next - 1;
    if marks.in_string[next] {
        return Sep::Verbatim;
    }
    if marks.prefix_end[prev] {
        return Sep::Break { keep_blank_lines: false };
    }
    match (marks.open[prev], marks.close[next]) {
        (Some(Bracket::Block), Some(Bracket::Block)) => return Sep::None,
        (Some(Bracket::Block), _) | (_, Some(Bracket::Block)) => {
            return Sep::Break { keep_blank_lines: false }
        }
        _ => {}
    }
    if marks.item_start[next] {
        return Sep::Break { keep_blank_lines: true };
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

pub fn build(tokens: &Tokens<'_>, settings: &Settings) -> Doc {
    let marks = Marks::of(tokens);
    let mut builder = Builder { tokens, settings, frames: vec![Frame { bracket: None, docs: vec![] }] };

    for index in 0..tokens.tokens.len() {
        let gap = Gap::at(tokens, index);
        if index == 0 {
            builder.leading(&gap.comments, true);
            if !gap.comments.is_empty() {
                let forced = gap.comments.last().is_some_and(|c| c.style == CommentStyle::Line);
                builder.before_token(gap.before_token, forced, Sep::Break { keep_blank_lines: true });
            }
        } else {
            let sep = separator(tokens, &marks, index);
            let closes = marks.close[index].filter(|_| builder.frames.len() > 1);
            builder.gap(&gap, sep, index, closes.is_some());
        }
        // A `///` line's text runs to the end of its line, which is trimmed
        // like any; every other token is written as it is.
        let token = &tokens.tokens[index];
        let written = tokens.text(&token.range);
        builder.push(if token.kind == "DocLine_text" { Doc::text(written) } else { Doc::verbatim(written) });
        if let Some(bracket) = marks.open[index] {
            builder.frames.push(Frame { bracket: Some(bracket), docs: vec![] });
        }
    }

    let end = Gap::at(tokens, tokens.tokens.len());
    let after = if tokens.tokens.is_empty() { 0 } else { end.trailing(true) };
    builder.trailing(&end.comments[..after]);
    builder.leading(&end.comments[after..], tokens.tokens.is_empty());
    while builder.frames.len() > 1 {
        builder.close(vec![]);
    }
    let mut file = builder.frames.pop().map(|f| f.docs).unwrap_or_default();
    if !file.is_empty() {
        file.push(Doc::HardLine);
    }
    Doc::Concat(file)
}

struct Frame {
    /// `None` for the file.
    bracket: Option<Bracket>,
    docs: Vec<Doc>,
}

struct Builder<'t, 's> {
    tokens: &'t Tokens<'s>,
    settings: &'t Settings,
    /// The open brackets, innermost last; the first is the file.
    frames: Vec<Frame>,
}

impl Builder<'_, '_> {
    fn push(&mut self, doc: Doc) {
        self.frames.last_mut().expect("the file's frame is never closed").docs.push(doc);
    }

    /// Lay out the gap before token `index` for `sep`, with its comments.
    /// When the token closes a bracket, the comments stay inside it and only
    /// the last separator goes outside.
    fn gap(&mut self, gap: &Gap<'_>, sep: Sep, index: usize, closes: bool) {
        if sep == Sep::Verbatim {
            let start = self.tokens.tokens[index - 1].range.end;
            let end = self.tokens.tokens[index].range.start;
            self.push(Doc::verbatim(&self.tokens.source[start..end]));
            return;
        }

        let trailing = gap.trailing(true);
        self.trailing(&gap.comments[..trailing]);
        self.leading(&gap.comments[trailing..], false);
        let forced = gap.comments.last().is_some_and(|c| c.style == CommentStyle::Line);

        if closes {
            // The break before the closing bracket is the bracket's own.
            let inner = self.frames.pop().expect("a closing bracket closes a frame");
            let mut close = vec![Doc::indent(Doc::Concat(inner.docs))];
            let bracket = inner.bracket;
            self.frames.push(Frame { bracket, docs: vec![] });
            if gap.comments.is_empty() {
                self.separator(sep, gap.before_token);
            } else {
                self.before_token(gap.before_token, forced, sep);
            }
            close.extend(self.frames.pop().map(|f| f.docs).unwrap_or_default());
            self.close_into(bracket, close);
        } else if gap.comments.is_empty() {
            self.separator(sep, gap.before_token);
        } else {
            self.before_token(gap.before_token, forced, sep);
        }
    }

    /// Wrap a closed bracket's docs (its indented contents, then the break
    /// before the closing token) into the frame around it.
    fn close_into(&mut self, bracket: Option<Bracket>, docs: Vec<Doc>) {
        let doc = Doc::Concat(docs);
        match bracket {
            Some(Bracket::Group { .. }) => self.push(Doc::group(doc)),
            _ => self.push(doc),
        }
    }

    /// Close the innermost bracket with `after` as what precedes its closing
    /// token; only for a file that ends inside one, which parses never do.
    fn close(&mut self, after: Vec<Doc>) {
        let inner = self.frames.pop().expect("a bracket to close");
        let mut docs = vec![Doc::indent(Doc::Concat(inner.docs))];
        docs.extend(after);
        self.close_into(inner.bracket, docs);
    }

    /// Comments on the previous token's line: after it, a space apart.
    fn trailing(&mut self, comments: &[Comment<'_>]) {
        for comment in comments {
            self.push(Doc::text(" "));
            self.push(Doc::text(comment.text));
        }
    }

    /// Comments before the next token, each on the line it was written on:
    /// its own, or the line of the comment before it.
    fn leading(&mut self, comments: &[Comment<'_>], file_start: bool) {
        let mut after_line_comment = false;
        for (i, comment) in comments.iter().enumerate() {
            if file_start && i == 0 {
            } else if comment.before.breaks > 0 || after_line_comment {
                self.breaks(comment.before, true);
            } else {
                self.push(Doc::text(" "));
            }
            self.push(Doc::text(comment.text));
            after_line_comment = comment.style == CommentStyle::Line;
        }
    }

    /// What goes before the token after a gap's comments: a line break if
    /// the author put one there or a line comment needs one, else `sep`.
    fn before_token(&mut self, spacing: Spacing, forced: bool, sep: Sep) {
        if forced || spacing.breaks > 0 {
            let keep = matches!(sep, Sep::Break { keep_blank_lines: true });
            self.breaks(spacing, keep);
        } else {
            match sep {
                Sep::None | Sep::SoftLine => self.push(Doc::text(" ")),
                _ => self.separator(sep, spacing),
            }
        }
    }

    fn separator(&mut self, sep: Sep, spacing: Spacing) {
        let in_group = matches!(self.frames.last().and_then(|f| f.bracket), Some(Bracket::Group { .. }));
        match sep {
            Sep::None | Sep::Verbatim => {}
            Sep::Space => self.push(Doc::text(" ")),
            Sep::Line if in_group => self.push(Doc::Line),
            Sep::Line => self.push(Doc::text(" ")),
            Sep::SoftLine if in_group => self.push(Doc::SoftLine),
            Sep::SoftLine => {}
            Sep::Break { keep_blank_lines } => self.breaks(spacing, keep_blank_lines),
        }
    }

    /// One line break, and the blank lines `spacing` held when `keep` (at
    /// most `max_blank_lines`).
    fn breaks(&mut self, spacing: Spacing, keep: bool) {
        let blank = if keep { spacing.blank_lines().min(self.settings.max_blank_lines) } else { 0 };
        for _ in 0..=blank {
            self.push(Doc::HardLine);
        }
    }
}
