//! `fields = aligned`: the fields of a block with their types in one column.
//!
//! ```text
//! struct User {
//!     id:       u64
//!     nickname: string
//! }
//! ```
//!
//! A field takes part if it's on one line of its own: no comment inside it
//! and no line break the style puts there. What it's aligned to is measured
//! from its tokens and the separators between them, never from how the
//! source was laid out, so formatting again aligns the same way. Alignment
//! gives way to `max_width`: a block where an aligned line would be too
//! wide isn't aligned at all, and `explain` says so. A rule on a field's
//! `:` beats alignment for that field.

use rust_sitter::tree_sitter::Node;

use crate::doc::width;
use crate::gap::Gap;
use crate::layout::{Bracket, Sep};
use crate::rules::Applied;
use crate::settings::{Indent, Settings};
use crate::tokens::Tokens;
use crate::Explanation;

/// Blocks whose items are fields, and the kind of those items.
const BLOCKS: &[(&str, &str)] = &[("Struct", "Field"), ("Error", "Field"), ("Validator", "ValidatorProperty")];

/// One field: its line's first token, its `:`, its last token.
struct Line {
    head: usize,
    colon: usize,
    last: usize,
}

pub fn fields(
    tokens: &Tokens<'_>,
    settings: &Settings,
    open: &[Option<Bracket>],
    close: &[Option<Bracket>],
    spaces: &[Option<Applied>],
    seps: &mut [Sep],
    explain: &mut Vec<Explanation>,
) {
    let depth = depths(open, close);
    let mut cursor = tokens.tree.walk();
    loop {
        let node = cursor.node();
        if let Some((_, item)) = BLOCKS.iter().find(|(block, _)| *block == node.kind()) {
            let lines: Vec<Line> = items(node, item)
                .into_iter()
                .filter_map(|field| line(tokens, field))
                .filter(|line| spaces[line.colon + 1].is_none() && on_one_line(tokens, seps, line))
                .collect();
            align(tokens, settings, &depth, &lines, seps, explain);
        }
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

/// The nodes of kind `item` below `block`, not inside a nested block.
fn items<'t>(block: Node<'t>, item: &str) -> Vec<Node<'t>> {
    let mut found = vec![];
    let mut stack = vec![block];
    while let Some(node) = stack.pop() {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == item {
                found.push(child);
            } else if !BLOCKS.iter().any(|(block, _)| *block == child.kind()) {
                stack.push(child);
            }
        }
    }
    found.sort_by_key(|n| n.start_byte());
    found
}

/// A field's line: from the first token after its docstring and annotations
/// to its last, and its `:`.
fn line(tokens: &Tokens<'_>, field: Node<'_>) -> Option<Line> {
    let mut cursor = field.walk();
    let mut head = None;
    let mut colon = None;
    for child in field.children(&mut cursor) {
        let within = tokens.within(child.byte_range());
        if within.is_empty() || matches!(child.kind(), "Docstring" | "Annotations") {
            continue;
        }
        head.get_or_insert(within.start);
        if child.kind().ends_with("__colon") {
            colon = Some(within.start);
        }
    }
    let last = tokens.within(field.byte_range()).end.checked_sub(1)?;
    Some(Line { head: head?, colon: colon?, last })
}

/// Whether a field's line is one line of its own: no comment inside it, and
/// no line break between its tokens.
fn on_one_line(tokens: &Tokens<'_>, seps: &[Sep], line: &Line) -> bool {
    (line.head + 1..=line.last).all(|i| {
        Gap::at(tokens, i).comments.is_empty() && flat_width(seps[i]).is_some()
    })
}

/// A separator's width on one line, or `None` if it breaks the line.
fn flat_width(sep: Sep) -> Option<usize> {
    match sep {
        Sep::None | Sep::SoftLine => Some(0),
        Sep::Space | Sep::Line => Some(1),
        Sep::Spaces(n) => Some(n),
        Sep::Break { .. } | Sep::Verbatim => None,
    }
}

/// The width of tokens `from..=to` with the separators between them.
fn span_width(tokens: &Tokens<'_>, seps: &[Sep], from: usize, to: usize, tab_width: usize) -> usize {
    (from..=to)
        .map(|i| {
            let text = tokens.text(&tokens.tokens[i].range).trim_end();
            let gap = if i > from { flat_width(seps[i]).unwrap_or(0) } else { 0 };
            gap + width(text, tab_width)
        })
        .sum()
}

fn align(
    tokens: &Tokens<'_>,
    settings: &Settings,
    depth: &[usize],
    lines: &[Line],
    seps: &mut [Sep],
    explain: &mut Vec<Explanation>,
) {
    if lines.len() < 2 {
        return;
    }
    let tab = settings.tab_width;
    let heads: Vec<usize> = lines.iter().map(|l| span_width(tokens, seps, l.head, l.colon, tab)).collect();
    let column = heads.iter().copied().max().unwrap_or(0);
    let indent = |level: usize| match settings.indent {
        Indent::Spaces(n) => n * level,
        Indent::Tabs => tab * level,
    };

    for line in lines {
        let rest = span_width(tokens, seps, line.colon + 1, line.last, tab);
        // A comment trailing the field is on its line too.
        let trailing = trailing_width(tokens, line.last, tab);
        let aligned = indent(depth[line.head]) + column + 1 + rest + trailing;
        if aligned > settings.max_width {
            let (row, _) = crate::line_column(tokens.source, tokens.tokens[line.head].range.start);
            explain.push(Explanation {
                at: tokens.tokens[lines[0].head].range.start,
                message: format!(
                    "these fields aren't aligned: aligned, the field on line {row} would be {aligned} columns, over max_width ({})",
                    settings.max_width
                ),
            });
            return;
        }
    }
    for (line, head) in lines.iter().zip(heads) {
        seps[line.colon + 1] = match column - head + 1 {
            1 => Sep::Space,
            n => Sep::Spaces(n),
        };
    }
}

fn trailing_width(tokens: &Tokens<'_>, last: usize, tab_width: usize) -> usize {
    if last + 1 > tokens.tokens.len() {
        return 0;
    }
    let gap = Gap::at(tokens, last + 1);
    let trailing = gap.trailing(true);
    gap.comments[..trailing].iter().map(|c| 1 + width(c.text.trim_end(), tab_width)).sum()
}

/// How many brackets are open around each token: its indentation level.
fn depths(open: &[Option<Bracket>], close: &[Option<Bracket>]) -> Vec<usize> {
    let mut depth = 0usize;
    let mut out = vec![0; open.len()];
    for i in 0..open.len() {
        if close[i].is_some() {
            depth = depth.saturating_sub(1);
        }
        out[i] = depth;
        if open[i].is_some() {
            depth += 1;
        }
    }
    out
}
