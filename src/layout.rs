//! The layout engine both languages' styles share: brackets that nest, a
//! rule's separator in each gap between two tokens, and the comments in it.
//!
//! A style says which tokens open and close a [`Bracket`] and gives a rule
//! for each gap ([`Sep`]); [`build`] turns that into a [`Doc`]. Comments go
//! where they were written, whatever the rule says: one on the previous
//! token's line stays there, one on its own line keeps its line, and a line
//! comment always ends its line.

use crate::doc::Doc;
use crate::gap::{Comment, Gap, Spacing};
use crate::settings::Settings;
use crate::tokens::{CommentStyle, Tokens};

/// A pair of brackets around what a style lays out inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bracket {
    /// Always broken: one item a line.
    Block,
    /// Flat when it fits, broken when it doesn't. A padded group has a space
    /// inside its brackets when flat (`{ a = 1 }`); the rule reads that.
    Group { padded: bool },
}

/// What goes between two tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sep {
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
    /// More than one space: what a rule may ask for.
    Spaces(usize),
}

/// Lay `tokens` out: `open[i]` and `close[i]` say which tokens open and
/// close brackets, and `rule(i)` what goes in the gap before token `i`
/// (`i > 0`). Comments in a gap keep their line whatever the rule says.
pub fn build(
    tokens: &Tokens<'_>,
    settings: &Settings,
    open: &[Option<Bracket>],
    close: &[Option<Bracket>],
    rule: impl Fn(usize) -> Sep,
) -> Doc {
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
            let sep = rule(index);
            let closes = close[index].filter(|_| builder.frames.len() > 1);
            builder.gap(&gap, sep, index, closes.is_some());
        }
        // A `///` line's text runs to the end of its line, which is trimmed
        // like any; every other token is written as it is.
        let token = &tokens.tokens[index];
        let written = tokens.text(&token.range);
        builder.push(if token.kind == "DocLine_text" { Doc::text(written) } else { Doc::verbatim(written) });
        if let Some(bracket) = open[index] {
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
            Sep::Spaces(n) => self.push(Doc::text(" ".repeat(n))),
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
