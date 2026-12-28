//! Granular rules: how many spaces go before or after a named part of the
//! file, over what the style would put there.
//!
//! A rule names a **slot**: a part of a construct, `kind.slot`
//! (`struct.name`, `field.colon`), or `slot` alone for that slot of any
//! construct (`colon`). A construct whose name extends its parent's is part
//! of it: `AnnotationAssignment`'s `=` is `annotation.eq` too, and
//! `ArgumentName`'s `:` is `argument.colon`. Kinds are the grammar's node kinds in snake_case;
//! slots are its field names, with three normalisations ([`slot_name`]): an
//! alphabetic literal is `keyword`, a leading `_` goes, and the five names of
//! a type slot are `type`. `space_before` is the gap before the slot's first
//! token, `space_after` the gap after its last.
//!
//! A rule changes a gap the style keeps on one line; a line break or a
//! breakable gap is the layout's (`docs/design.md`, "Rule priority"). It
//! never puts two words together: `optional` `name` keep a space whatever a
//! rule says.
//!
//! Which rule wins a gap: a higher layer's (the config file over a preset),
//! then the more specific selector (`kind.slot` over `slot`). Two rules left
//! after that which disagree are an error naming both: the file has to say
//! which it means, rather than the order it's written in deciding.
//!
//! A preset that is the style's own spacing asks for that ([`Spaces::Style`]):
//! it wins a gap as any rule does, and the gap is then as if no rule set it.

use std::collections::BTreeSet;
use std::fmt;

use crate::layout::Sep;
use crate::syntax::Language;
use crate::tokens::Tokens;

/// The most spaces a rule may ask for.
pub const MAX_SPACES: usize = 8;

/// A selector: `kind.slot` or `slot`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    pub kind: Option<String>,
    pub slot: String,
}

impl Selector {
    /// Read `text`, which may separate its parts with `.` or `::`, and check
    /// both against the grammars' vocabulary.
    pub fn parse(text: &str) -> Result<Selector, String> {
        let text = text.replace("::", ".");
        let parts: Vec<&str> = text.split('.').collect();
        let (kind, slot) = match parts.as_slice() {
            [slot] => (None, *slot),
            [kind, slot] => (Some(*kind), *slot),
            _ => return Err(format!("`{text}` isn't `kind.slot` or `slot`")),
        };
        let vocabulary = Vocabulary::get();
        if let Some(kind) = kind {
            if !vocabulary.kinds.contains(kind) {
                return Err(format!("no construct is called `{kind}`{}", suggest(kind, &vocabulary.kinds)));
            }
        }
        if !vocabulary.slots.contains(slot) {
            return Err(format!("no slot is called `{slot}`{}", suggest(slot, &vocabulary.slots)));
        }
        Ok(Selector { kind: kind.map(str::to_string), slot: slot.to_string() })
    }

    /// How specific it is: `kind.slot` is more than `slot`.
    pub fn specificity(&self) -> u8 {
        if self.kind.is_some() {
            2
        } else {
            1
        }
    }
}

impl fmt::Display for Selector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            Some(kind) => write!(f, "{kind}.{}", self.slot),
            None => write!(f, "{}", self.slot),
        }
    }
}

/// What a rule asks of a gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spaces {
    /// This many spaces.
    Exactly(usize),
    /// What the style puts there, whatever a lower layer asks for.
    Style,
}

impl fmt::Display for Spaces {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Spaces::Exactly(n) => write!(f, "{n}"),
            Spaces::Style => write!(f, "style"),
        }
    }
}

/// A rule, ready to apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceRule {
    pub selector: Selector,
    pub before: Option<Spaces>,
    pub after: Option<Spaces>,
    /// Its layer: a higher one wins.
    pub rank: usize,
    /// Where it was written, for an error: `format.idf:4:5`.
    pub origin: String,
}

/// Two rules that set one gap differently, neither winning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleConflict {
    /// The gap: before the token at this byte offset.
    pub at: usize,
    pub first: String,
    pub second: String,
}

impl fmt::Display for RuleConflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} and {} set the same gap differently and neither is more specific; make one of them more specific",
            self.first, self.second
        )
    }
}

/// Every construct a selector can name (`struct`, `enum_variant`), in order.
pub fn selector_kinds() -> impl Iterator<Item = &'static str> {
    Vocabulary::get().kinds.iter().map(String::as_str)
}

/// Every slot a selector can name (`name`, `colon`, `keyword`), in order.
pub fn selector_slots() -> impl Iterator<Item = &'static str> {
    Vocabulary::get().slots.iter().map(String::as_str)
}

/// Every kind and slot name the two grammars have.
struct Vocabulary {
    kinds: BTreeSet<String>,
    slots: BTreeSet<String>,
}

impl Vocabulary {
    fn get() -> &'static Vocabulary {
        static VOCABULARY: std::sync::OnceLock<Vocabulary> = std::sync::OnceLock::new();
        VOCABULARY.get_or_init(|| {
            let mut kinds = BTreeSet::new();
            let mut slots: BTreeSet<String> = ["keyword".to_string()].into();
            for language in [Language::Schema, Language::Package] {
                let language = language.tree_sitter();
                for id in 0..language.node_kind_count() as u16 {
                    if let Some(kind) = language.node_kind_for_id(id).filter(|_| language.node_kind_is_named(id)) {
                        if is_construct(kind) {
                            kinds.insert(snake_case(kind));
                        }
                    }
                }
                for id in 1..=language.field_count() as u16 {
                    if let Some(field) = language.field_name_for_id(id) {
                        if is_slot(field) {
                            slots.insert(slot_name(field, false));
                        }
                    }
                }
            }
            Vocabulary { kinds, slots }
        })
    }
}

/// A construct is a node kind the grammar names itself (`Struct`,
/// `EnumVariant`), not glue rust-sitter adds (`Struct__open`,
/// `Struct_fields_vec_contents`, `Declaration_Struct`).
fn is_construct(kind: &str) -> bool {
    !kind.contains('_') && kind.chars().next().is_some_and(char::is_uppercase)
}

/// A field that names a slot, not glue (`0`, `Struct_fields_vec_element`).
fn is_slot(field: &str) -> bool {
    field != "0" && !field.contains("_vec_")
}

/// `EnumVariant` → `enum_variant`.
fn snake_case(kind: &str) -> String {
    let mut out = String::new();
    for (i, c) in kind.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// A field's slot name: `keyword` for an alphabetic literal (`_struct`,
/// `_fn`), the leading `_` off the others (`_open` → `open`), and `type` for
/// each of the grammar's names of a type slot.
fn slot_name(field: &str, alphabetic_literal: bool) -> String {
    if alphabetic_literal {
        return "keyword".to_string();
    }
    match field.trim_start_matches('_') {
        "field_type" | "type_def" | "arg_type" | "property_type" | "target_type" => "type".to_string(),
        name => name.to_string(),
    }
}

fn suggest(name: &str, known: &BTreeSet<String>) -> String {
    let close = known.iter().filter(|k| edit_distance(name, k) <= 2).take(3).collect::<Vec<_>>();
    if close.is_empty() {
        String::new()
    } else {
        format!("; did you mean {}?", close.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(" or "))
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(row[j + 1] + 1);
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// One slot in the file: the constructs it belongs to, its name, and its
/// tokens.
struct Slot {
    kinds: Vec<String>,
    slot: String,
    first: usize,
    last: usize,
}

/// The constructs a construct's slots belong to: its own, and its parent
/// construct's while its name extends the parent's (`AnnotationAssignment`
/// in `Annotation`).
fn owners(node: rust_sitter::tree_sitter::Node<'_>) -> Vec<String> {
    let mut kinds = vec![snake_case(node.kind())];
    let mut current = node;
    let mut above = node.parent();
    while let Some(parent) = above {
        if !is_construct(parent.kind()) {
            above = parent.parent();
            continue;
        }
        if !current.kind().starts_with(parent.kind()) {
            break;
        }
        kinds.push(snake_case(parent.kind()));
        current = parent;
        above = parent.parent();
    }
    kinds
}

/// Every slot of the file.
fn slots(tokens: &Tokens<'_>) -> Vec<Slot> {
    let mut found = vec![];
    let mut cursor = tokens.tree.walk();
    loop {
        let node = cursor.node();
        if is_construct(node.kind()) {
            let kinds = owners(node);
            let mut children = node.walk();
            if children.goto_first_child() {
                loop {
                    let child = children.node();
                    if let Some(field) = children.field_name().filter(|f| is_slot(f)) {
                        let within = tokens.within(child.byte_range());
                        if !within.is_empty() {
                            let text = tokens.text(&tokens.tokens[within.start].range);
                            let literal = field.starts_with('_')
                                && within.len() == 1
                                && text.chars().all(|c| c.is_ascii_alphabetic());
                            found.push(Slot {
                                kinds: kinds.clone(),
                                slot: slot_name(field, literal),
                                first: within.start,
                                last: within.end - 1,
                            });
                        }
                    }
                    if !children.goto_next_sibling() {
                        break;
                    }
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
                return found;
            }
        }
    }
}

/// The rule that won a gap, and the spaces it asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    pub spaces: usize,
    /// Its index in the rules.
    pub rule: usize,
}

/// The rule winning each gap, by the index of the token after it: `None`
/// where no rule applies, or the one that wins leaves it to the style.
pub fn spaces(tokens: &Tokens<'_>, rules: &[SpaceRule]) -> Result<Vec<Option<Applied>>, RuleConflict> {
    let n = tokens.tokens.len();
    let mut spaces = vec![None; n];
    if rules.is_empty() {
        return Ok(spaces);
    }

    // For each gap, the rules setting it: (rank, specificity, spaces, rule).
    let mut candidates: Vec<Vec<(usize, u8, Spaces, usize)>> = vec![vec![]; n];
    for slot in slots(tokens) {
        for (r, rule) in rules.iter().enumerate() {
            let matches = rule.selector.slot == slot.slot
                && rule.selector.kind.as_ref().is_none_or(|kind| slot.kinds.contains(kind));
            if !matches {
                continue;
            }
            let entry = |spaces| (rule.rank, rule.selector.specificity(), spaces, r);
            if let (Some(before), true) = (rule.before, slot.first > 0) {
                candidates[slot.first].push(entry(before));
            }
            if let (Some(after), true) = (rule.after, slot.last + 1 < n) {
                candidates[slot.last + 1].push(entry(after));
            }
        }
    }

    for (gap, found) in candidates.iter().enumerate() {
        let Some(best) = found.iter().map(|(rank, specificity, ..)| (*rank, *specificity)).max() else { continue };
        let winners: Vec<_> = found.iter().filter(|(rank, spec, ..)| (*rank, *spec) == best).collect();
        let (_, _, value, first) = winners[0];
        if let Some((_, _, _, other)) = winners.iter().find(|(_, _, v, _)| v != value) {
            let describe = |r: usize| {
                let rule = &rules[r];
                format!("`{}` ({})", rule.selector, rule.origin)
            };
            return Err(RuleConflict { at: tokens.tokens[gap].range.start, first: describe(*first), second: describe(*other) });
        }
        if let Spaces::Exactly(value) = *value {
            spaces[gap] = Some(Applied { spaces: value, rule: *first });
        }
    }
    Ok(spaces)
}

/// The separators of every gap, by the index of the token after it: the
/// style's (`style`), with the winning rule's spaces over it where it may.
/// Only a gap the style keeps on one line changes, and never so that two
/// words run together; where a rule gives way, `explain` says so.
pub fn separators(
    tokens: &Tokens<'_>,
    rules: &[SpaceRule],
    spaces: &[Option<Applied>],
    style: impl Fn(usize) -> Sep,
    explain: &mut Vec<crate::Explanation>,
) -> Vec<Sep> {
    let mut seps = vec![Sep::None; tokens.tokens.len()];
    for next in 1..tokens.tokens.len() {
        let sep = style(next);
        seps[next] = match spaces[next] {
            None => sep,
            Some(applied) => {
                let text = |i: usize| tokens.text(&tokens.tokens[i].range).trim_end();
                let (sep, gave_way) = apply(sep, applied.spaces, text(next - 1), text(next));
                if let Some(why) = gave_way {
                    let rule = &rules[applied.rule];
                    explain.push(crate::Explanation {
                        at: tokens.tokens[next].range.start,
                        message: format!(
                            "`{}` ({}) asks for {} space(s) before `{}`, but {why}",
                            rule.selector,
                            rule.origin,
                            applied.spaces,
                            text(next)
                        ),
                    });
                }
                sep
            }
        };
    }
    seps
}

/// `sep` with `spaces` from a rule over it, and why the rule gave way if it
/// did.
fn apply(sep: Sep, spaces: usize, prev: &str, next: &str) -> (Sep, Option<&'static str>) {
    match sep {
        Sep::None | Sep::Space | Sep::Spaces(_) => {}
        Sep::Break { .. } => return (sep, Some("the style breaks the line there")),
        Sep::Line | Sep::SoftLine => return (sep, Some("the line may break there, which is the layout's")),
        Sep::Verbatim => return (sep, Some("that's inside a string")),
    }
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    if spaces == 0 && word(prev.chars().last()) && word(next.chars().next()) {
        return (sep, Some("no space there would join two words"));
    }
    let sep = match spaces {
        0 => Sep::None,
        1 => Sep::Space,
        n => Sep::Spaces(n),
    };
    (sep, None)
}
