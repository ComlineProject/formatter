//! The file as a stream of tokens, with the trivia (whitespace and comments)
//! in the gaps between them.
//!
//! This is the formatter's lossless view: every byte of the source is in a
//! token or a gap, so [`Tokens::source_text`] rebuilds the file exactly.
//! Trivia is kept by position, not by where tree-sitter put it in the tree:
//! tree-sitter hoists an extra to whichever node was open when the lexer met
//! it, so a comment trailing a `use` line can sit beside the declaration
//! rather than inside it. Which token a comment belongs to is decided later,
//! from the gap it's in.

use std::ops::Range;

use rust_sitter::tree_sitter::Tree;

use crate::syntax::{self, Language, SyntaxError};

/// A node above a token: its kind, and the field its parent holds it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ancestor {
    pub kind: &'static str,
    pub field: Option<&'static str>,
}

/// One leaf of the tree: a keyword, a punctuation mark, an identifier, a
/// literal, a docstring line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub range: Range<usize>,
    /// The leaf's node kind, e.g. `Struct__struct` or `{`.
    pub kind: &'static str,
    /// The field the leaf's parent holds it in, e.g. `_struct`.
    pub field: Option<&'static str>,
    /// The nodes above the leaf, from the root down to its parent.
    pub path: Vec<Ancestor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentStyle {
    /// `// ...` to the end of the line, `///` and `//!` included where the
    /// grammar has them as comments.
    Line,
    /// `/* ... */`, possibly over several lines.
    Block,
}

/// A piece of a gap between two tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trivia {
    /// A run of whitespace, and how many line breaks it holds.
    Whitespace { range: Range<usize>, newlines: usize },
    Comment { range: Range<usize>, style: CommentStyle },
}

impl Trivia {
    pub fn range(&self) -> &Range<usize> {
        match self {
            Trivia::Whitespace { range, .. } | Trivia::Comment { range, .. } => range,
        }
    }
}

/// A file's tokens and the gaps around them. `gaps[i]` is the trivia before
/// `tokens[i]`; the last gap, `gaps[tokens.len()]`, is what follows the last
/// token.
#[derive(Debug, Clone)]
pub struct Tokens<'source> {
    pub source: &'source str,
    /// The tree the tokens are the leaves of, for what a builder asks of the
    /// nodes above them.
    pub tree: Tree,
    pub tokens: Vec<Token>,
    pub gaps: Vec<Vec<Trivia>>,
}

impl<'source> Tokens<'source> {
    pub fn text(&self, range: &Range<usize>) -> &'source str {
        &self.source[range.clone()]
    }

    /// The tokens within `range`, as indices: empty if there are none.
    pub fn within(&self, range: Range<usize>) -> Range<usize> {
        let first = self.tokens.partition_point(|t| t.range.start < range.start);
        let end = self.tokens.partition_point(|t| t.range.start < range.end);
        first..end.max(first)
    }

    /// The source rebuilt from the tokens and the gaps, which is the source
    /// exactly.
    pub fn source_text(&self) -> String {
        let mut out = String::with_capacity(self.source.len());
        for (gap, token) in self.gaps.iter().zip(&self.tokens) {
            for trivia in gap {
                out.push_str(self.text(trivia.range()));
            }
            out.push_str(self.text(&token.range));
        }
        for trivia in self.gaps.last().into_iter().flatten() {
            out.push_str(self.text(trivia.range()));
        }
        out
    }
}

/// Parse `source` as `language` and split it into tokens and gaps.
pub fn lex(source: &str, language: Language) -> Result<Tokens<'_>, SyntaxError> {
    let tree = syntax::parse(source, language)?;
    let (tokens, comments) = leaves(&tree);
    let gaps = gaps(source, &tokens, comments)?;
    Ok(Tokens { source, tree, tokens, gaps })
}

/// The tree's tokens and comments, each in document order, found without
/// recursing. Whitespace extras are left out: a gap's whitespace is
/// whatever lies between its tokens and comments.
fn leaves(tree: &Tree) -> (Vec<Token>, Vec<Trivia>) {
    let mut tokens = vec![];
    let mut comments = vec![];
    let mut path: Vec<Ancestor> = vec![];

    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        // An extra is one node wrapping its text: a comment is kept whole,
        // whitespace is measured from the gaps, and neither is descended.
        if node.is_extra() {
            if !node.kind().starts_with("Whitespace") {
                let range = node.byte_range();
                let style = if node.kind() == "BlockComment" {
                    CommentStyle::Block
                } else {
                    CommentStyle::Line
                };
                comments.push(Trivia::Comment { range, style });
            }
        } else if node.child_count() > 0 {
            path.push(Ancestor { kind: node.kind(), field: cursor.field_name() });
            cursor.goto_first_child();
            continue;
        } else if !node.byte_range().is_empty() {
            tokens.push(Token {
                range: node.byte_range(),
                kind: node.kind(),
                field: cursor.field_name(),
                path: path.clone(),
            });
        }

        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return (tokens, comments);
            }
            path.pop();
        }
    }
}

/// The gaps around `tokens`, `comments` placed in them and the rest filled
/// with whitespace. Text in a gap that is neither is refused rather than
/// dropped.
fn gaps(
    source: &str,
    tokens: &[Token],
    comments: Vec<Trivia>,
) -> Result<Vec<Vec<Trivia>>, SyntaxError> {
    // The package grammar's block comment is a `Comment` like its line one.
    let mut comments = comments.into_iter().map(|comment| match comment {
        Trivia::Comment { range, .. } if source[range.clone()].starts_with("/*") => {
            Trivia::Comment { range, style: CommentStyle::Block }
        }
        other => other,
    }).peekable();

    let mut gaps = Vec::with_capacity(tokens.len() + 1);
    let mut at = 0;
    let ends = tokens.iter().map(|t| Some(&t.range)).chain([None]);
    for next in ends {
        let end = next.map_or(source.len(), |range| range.start);
        let mut gap = vec![];
        while let Some(comment) = comments.next_if(|c| c.range().start < end) {
            push_whitespace(source, at..comment.range().start, &mut gap)?;
            at = comment.range().end;
            gap.push(comment);
        }
        push_whitespace(source, at..end, &mut gap)?;
        gaps.push(gap);
        if let Some(range) = next {
            at = range.end;
        }
    }
    Ok(gaps)
}

fn push_whitespace(
    source: &str,
    range: Range<usize>,
    gap: &mut Vec<Trivia>,
) -> Result<(), SyntaxError> {
    if range.is_empty() {
        return Ok(());
    }
    let text = &source[range.clone()];
    if !text.chars().all(char::is_whitespace) {
        return Err(SyntaxError::Unaccounted { range });
    }
    let newlines = text.matches('\n').count();
    gap.push(Trivia::Whitespace { range, newlines });
    Ok(())
}
