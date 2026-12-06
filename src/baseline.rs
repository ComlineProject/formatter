//! The baseline layout: the file's own line structure, normalised.
//!
//! Until the per-declaration builders exist (M2), this is what `format`
//! lays out. It keeps every line break the author wrote, and the blank
//! lines too, up to `max_blank_lines`. It rewrites the rest:
//! - indentation is one level per open `{`, `[` or `(`;
//! - a run of spaces between two items on a line becomes one space;
//! - trailing whitespace goes, and line ends become the configured newline;
//! - the file starts with its first item and ends with exactly one newline.
//!
//! Whitespace between two tokens is never removed, only shortened: `max 3`
//! stays two tokens.

use crate::doc::Doc;
use crate::gap::{Gap, Spacing};
use crate::settings::Settings;
use crate::tokens::Tokens;

pub fn build(tokens: &Tokens<'_>, settings: &Settings) -> Doc {
    // The open brackets' contents, innermost last; each is indented once
    // closed. The first frame is the file.
    let mut frames: Vec<Vec<Doc>> = vec![vec![]];

    for (index, token) in tokens.tokens.iter().enumerate() {
        let gap = Gap::at(tokens, index);
        let text = tokens.text(&token.range);
        let at_start = index == 0 && gap.comments.is_empty();

        // A comment before a closing bracket is still inside the bracket, so
        // indented with its contents; only the break before the bracket isn't.
        push_comments(current(&mut frames), &gap, index == 0, settings);
        if is_close(text) && frames.len() > 1 {
            close(&mut frames);
        }
        let frame = current(&mut frames);
        frame.extend(separator(gap.before_token, at_start, settings));
        frame.push(if token.kind == "DocLine_text" { Doc::text(text) } else { Doc::verbatim(text) });
        if is_open(text) {
            frames.push(vec![]);
        }
    }

    let end = Gap::at(tokens, tokens.tokens.len());
    push_comments(current(&mut frames), &end, tokens.tokens.is_empty(), settings);
    // A parsed file closes every bracket it opens; this only keeps a
    // mismatch from losing text.
    while frames.len() > 1 {
        close(&mut frames);
    }

    let mut file = frames.pop().unwrap_or_default();
    if !file.is_empty() {
        file.push(Doc::HardLine);
    }
    Doc::Concat(file)
}

fn current(frames: &mut [Vec<Doc>]) -> &mut Vec<Doc> {
    frames.last_mut().expect("the file's frame is never closed")
}

fn close(frames: &mut Vec<Vec<Doc>>) {
    let inner = frames.pop().unwrap_or_default();
    current(frames).push(Doc::indent(Doc::Concat(inner)));
}

fn push_comments(frame: &mut Vec<Doc>, gap: &Gap<'_>, file_start: bool, settings: &Settings) {
    for (i, comment) in gap.comments.iter().enumerate() {
        frame.extend(separator(comment.before, file_start && i == 0, settings));
        frame.push(Doc::text(comment.text));
    }
}

/// What goes between two items: the line breaks the author wrote (blank
/// lines capped), else one space if there was any, else nothing.
fn separator(spacing: Spacing, at_start: bool, settings: &Settings) -> Vec<Doc> {
    if at_start {
        vec![]
    } else if spacing.breaks > 0 {
        let breaks = spacing.breaks.min(settings.max_blank_lines + 1);
        vec![Doc::HardLine; breaks]
    } else if spacing.space {
        vec![Doc::text(" ")]
    } else {
        vec![]
    }
}

fn is_open(text: &str) -> bool {
    matches!(text, "{" | "[" | "(")
}

fn is_close(text: &str) -> bool {
    matches!(text, "}" | "]" | ")")
}
