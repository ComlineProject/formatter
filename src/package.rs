//! The default style for package configs (`.idp`).
//!
//! `congregation name`, then one `key = value` a line. A dictionary or a list
//! is laid out the way its author chose: broken one entry a line if a line
//! break follows its opening bracket, a group otherwise, flat when it fits
//! and broken when it doesn't. A group broken for width comes out with that
//! line break, so it stays broken: formatting again changes nothing.
//! Flat, a dictionary is padded (`{ a = 1 }`) and a list isn't (`[a, b]`).
//!
//! [`crate::layout`] does the rest, comments included.

use crate::doc::Doc;
use crate::gap::Gap;
use crate::layout::{self, Bracket, Sep};
use crate::rules;
use crate::settings::Settings;
use crate::tokens::Tokens;

/// What the tree says about each token, by index.
struct Marks {
    item_start: Vec<bool>,
    open: Vec<Option<Bracket>>,
    close: Vec<Option<Bracket>>,
    /// The innermost bracket around each token, if any: whether a separator
    /// between entries breaks.
    around: Vec<Option<Bracket>>,
}

impl Marks {
    fn of(tokens: &Tokens<'_>) -> Marks {
        let n = tokens.tokens.len();
        let mut marks = Marks { item_start: vec![false; n], open: vec![None; n], close: vec![None; n], around: vec![None; n] };

        let mut cursor = tokens.tree.walk();
        loop {
            let node = cursor.node();
            let within = tokens.within(node.byte_range());
            if !within.is_empty() {
                let (first, last) = (within.start, within.end - 1);
                match node.kind() {
                    "Assignment" => marks.item_start[first] = true,
                    "Dictionary" | "List" => {
                        let padded = node.kind() == "Dictionary";
                        let bracket = if broken_after(tokens, first) {
                            Bracket::Block
                        } else {
                            Bracket::Group { padded }
                        };
                        marks.open[first] = Some(bracket);
                        marks.close[last] = Some(bracket);
                    }
                    _ => {}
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
                    marks.fill_around();
                    return marks;
                }
            }
        }
    }

    fn fill_around(&mut self) {
        let mut stack: Vec<Bracket> = vec![];
        for i in 0..self.open.len() {
            if self.close[i].is_some() {
                stack.pop();
            }
            self.around[i] = stack.last().copied();
            if let Some(bracket) = self.open[i] {
                stack.push(bracket);
            }
        }
    }
}

/// Whether the author put a line break right after the bracket `open`
/// opens, before its first entry or comment.
fn broken_after(tokens: &Tokens<'_>, open: usize) -> bool {
    let gap = Gap::at(tokens, open + 1);
    let first = gap.comments.first().map_or(gap.before_token, |comment| comment.before);
    first.breaks > 0
}

/// The style's rule for the gap before token `next`.
fn separator(tokens: &Tokens<'_>, settings: &Settings, marks: &Marks, next: usize) -> Sep {
    let prev = next - 1;
    let in_block = !matches!(marks.around[next], Some(Bracket::Group { .. }));
    match (marks.open[prev], marks.close[next]) {
        (Some(Bracket::Block), Some(Bracket::Block)) => return crate::schema::empty_block(settings),
        (Some(_), Some(_)) => return Sep::None,
        (Some(Bracket::Block), _) | (_, Some(Bracket::Block)) => return Sep::Break { keep_blank_lines: false },
        (Some(Bracket::Group { padded }), _) | (_, Some(Bracket::Group { padded })) => {
            return if padded { Sep::Line } else { Sep::SoftLine };
        }
        _ => {}
    }
    let (p, n) = (text(tokens, prev), text(tokens, next));
    match (p, n) {
        // Entries of a dictionary, or the file's.
        _ if marks.item_start[next] => {
            if in_block {
                Sep::Break { keep_blank_lines: true }
            } else {
                Sep::Line
            }
        }
        (_, ",") => Sep::None,
        // Elements of a list.
        (",", _) if in_block => Sep::Break { keep_blank_lines: true },
        (",", _) => Sep::Line,
        _ => Sep::Space,
    }
}

fn text<'s>(tokens: &Tokens<'s>, index: usize) -> &'s str {
    tokens.text(&tokens.tokens[index].range)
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
    let seps = rules::separators(tokens, &settings.rules, spaces, style, explain);
    layout::build(tokens, settings, &marks.open, &marks.close, |next| seps[next])
}
