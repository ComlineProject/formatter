//! A gap between two tokens, read for what a builder needs: its comments,
//! which token each belongs to, and the line breaks around them.

use crate::tokens::{CommentStyle, Tokens, Trivia};

/// What separated two items (tokens or comments) in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Spacing {
    /// Line breaks between them.
    pub breaks: usize,
    /// Whether any whitespace did: a space counts, and so does a break.
    pub space: bool,
}

impl Spacing {
    /// The blank lines this spacing holds.
    pub fn blank_lines(self) -> usize {
        self.breaks.saturating_sub(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment<'source> {
    pub text: &'source str,
    pub style: CommentStyle,
    /// What separated it from the item before it.
    pub before: Spacing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap<'source> {
    /// The gap's comments, in order.
    pub comments: Vec<Comment<'source>>,
    /// What separated the next token (or the end of the file) from the last
    /// comment, or from the previous token when there's no comment.
    pub before_token: Spacing,
}

impl<'source> Gap<'source> {
    /// The `index`th gap of `tokens`: the one before `tokens.tokens[index]`,
    /// or the one at the end of the file.
    pub fn at(tokens: &Tokens<'source>, index: usize) -> Gap<'source> {
        let mut comments = vec![];
        let mut pending = Spacing::default();
        for trivia in &tokens.gaps[index] {
            match trivia {
                Trivia::Whitespace { newlines, .. } => {
                    pending.breaks += newlines;
                    pending.space = true;
                }
                Trivia::Comment { range, style } => {
                    comments.push(Comment { text: tokens.text(range), style: *style, before: pending });
                    pending = Spacing::default();
                }
            }
        }
        Gap { comments, before_token: pending }
    }

    /// How many of the comments trail the token before the gap: those on
    /// its line. A gap at the start of the file has none.
    pub fn trailing(&self, after_token: bool) -> usize {
        if !after_token {
            return 0;
        }
        self.comments.iter().take_while(|comment| comment.before.breaks == 0).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::Language;
    use crate::tokens::lex;

    fn gap_before<'s>(tokens: &Tokens<'s>, text: &str) -> Gap<'s> {
        let index = tokens.tokens.iter().position(|t| tokens.text(&t.range) == text).unwrap();
        Gap::at(tokens, index)
    }

    #[test]
    fn comments_on_the_previous_tokens_line_trail_it_and_the_rest_lead_the_next() {
        let source = "use std::http /* a */ // b\n\n// c\n/* d */ struct A {\n    b: u8\n}\n";
        let tokens = lex(source, Language::Schema).unwrap();
        let gap = gap_before(&tokens, "struct");

        let texts: Vec<_> = gap.comments.iter().map(|c| c.text).collect();
        assert_eq!(texts, ["/* a */", "// b", "// c", "/* d */"]);
        assert_eq!(gap.trailing(true), 2);
        assert_eq!(gap.comments[2].before, Spacing { breaks: 2, space: true });
        assert_eq!(gap.comments[2].before.blank_lines(), 1);
        assert_eq!(gap.before_token, Spacing { breaks: 0, space: true });
    }

    #[test]
    fn at_the_start_of_the_file_every_comment_leads() {
        let tokens = lex("// a\nstruct A {\n    b: u8\n}\n", Language::Schema).unwrap();
        let gap = Gap::at(&tokens, 0);
        assert_eq!(gap.comments[0].before.breaks, 0);
        assert_eq!(gap.trailing(false), 0);
    }
}
