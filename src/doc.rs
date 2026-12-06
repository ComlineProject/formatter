//! The layout document and its printer.
//!
//! A builder describes the output as a [`Doc`]: text, the places a line may
//! break, indentation, and groups that are laid out flat when they fit and
//! broken when they don't (Wadler's "prettier printer"). [`print`] decides
//! the breaks for the configured width.
//!
//! A [`Doc::Choice`] holds layouts in order of preference; the printer takes
//! the first one whose lines all fit, and the last one otherwise. That's how
//! a lower-priority rule gives way to `max_width` (`docs/design.md`, "Rule
//! priority").
//!
//! Printing never recurses, so a document nested as deep as any tree
//! tree-sitter builds doesn't overflow the stack.

use unicode_width::UnicodeWidthStr;

use crate::settings::{Indent, Settings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doc {
    /// Text, written as it is apart from line ends: trailing whitespace is
    /// dropped from each of its lines, and a line break inside it (a block
    /// comment's) is written as the configured newline. Lines after the
    /// first keep their own indentation.
    Text(String),
    /// Text written exactly: a token, whose whitespace and line breaks are
    /// part of what it says (a string literal's or an f-string's text).
    /// Measured like [`Doc::Text`], but nothing in it is trimmed, then or
    /// when the line it ends on is.
    Verbatim(String),
    /// A space when its group is flat, a line break when it's broken.
    Line,
    /// Nothing when its group is flat, a line break when it's broken.
    SoftLine,
    /// Always a line break. A group holding one is never flat.
    HardLine,
    Concat(Vec<Doc>),
    /// One more level of indentation for the line breaks inside.
    Indent(Box<Doc>),
    /// Flat if it all fits on the rest of the line, broken otherwise.
    Group(Box<Doc>),
    /// Layouts in order of preference: the first whose lines all fit, or the
    /// last.
    Choice(Vec<Doc>),
}

impl Doc {
    pub fn text(text: impl Into<String>) -> Doc {
        Doc::Text(text.into())
    }

    pub fn verbatim(text: impl Into<String>) -> Doc {
        Doc::Verbatim(text.into())
    }

    pub fn indent(doc: Doc) -> Doc {
        Doc::Indent(Box::new(doc))
    }

    pub fn group(doc: Doc) -> Doc {
        Doc::Group(Box::new(doc))
    }
}

/// Lay `doc` out for `settings`.
pub fn print(doc: &Doc, settings: &Settings) -> String {
    let mut printer = Printer::new(settings);
    printer.run(vec![(0, Mode::Break, doc)]);
    printer.out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Flat,
    Break,
}

/// A piece of the document still to print: its indentation level, whether
/// its group is flat, and the piece.
type Command<'d> = (usize, Mode, &'d Doc);

struct Printer<'s> {
    settings: &'s Settings,
    out: String,
    column: usize,
    /// The indentation level of the line just started, written only once
    /// text lands on it, so a blank line carries no trailing whitespace.
    pending_indent: Option<usize>,
    /// The widest line printed so far, for [`Doc::Choice`].
    widest: usize,
    /// How much of `out` ends a [`Doc::Verbatim`]: a line end doesn't trim
    /// back into it.
    kept: usize,
}

impl<'s> Printer<'s> {
    fn new(settings: &'s Settings) -> Self {
        Printer { settings, out: String::new(), column: 0, pending_indent: None, widest: 0, kept: 0 }
    }

    fn run<'d>(&mut self, mut stack: Vec<Command<'d>>) {
        stack.reverse();
        while let Some((level, mode, doc)) = stack.pop() {
            match doc {
                Doc::Text(text) => self.write(text),
                Doc::Verbatim(text) => self.write_verbatim(text),
                Doc::Line if mode == Mode::Flat => self.write(" "),
                Doc::SoftLine if mode == Mode::Flat => {}
                Doc::Line | Doc::SoftLine | Doc::HardLine => self.newline(level),
                Doc::Concat(docs) => {
                    stack.extend(docs.iter().rev().map(|doc| (level, mode, doc)));
                }
                Doc::Indent(doc) => stack.push((level + 1, mode, doc)),
                Doc::Group(doc) => {
                    let room = self.settings.max_width.saturating_sub(self.column_after_indent());
                    let flat = mode == Mode::Flat || self.fits(room, (level, Mode::Flat, doc), &stack);
                    stack.push((level, if flat { Mode::Flat } else { Mode::Break }, doc));
                }
                Doc::Choice(layouts) => {
                    let chosen = layouts
                        .iter()
                        .find(|layout| self.trial_fits((level, mode, layout)))
                        .or(layouts.last());
                    if let Some(layout) = chosen {
                        stack.push((level, mode, layout));
                    }
                }
            }
        }
    }

    /// Whether `layout`, printed from here, keeps every line within
    /// `max_width`.
    fn trial_fits(&self, layout: Command<'_>) -> bool {
        let mut trial = Printer {
            column: self.column,
            pending_indent: self.pending_indent,
            ..Printer::new(self.settings)
        };
        trial.run(vec![layout]);
        trial.widest.max(trial.column_after_indent()) <= self.settings.max_width
    }

    /// Whether `next`, flat, and whatever follows it up to the next line
    /// break fit in `room` columns.
    fn fits(&self, room: usize, next: Command<'_>, rest: &[Command<'_>]) -> bool {
        let mut room = room as isize;
        let mut stack = vec![next];
        let mut rest = rest.iter().rev();
        loop {
            let Some((level, mode, doc)) = stack.pop().or_else(|| rest.next().copied()) else {
                return true;
            };
            match doc {
                Doc::Text(text) | Doc::Verbatim(text) => {
                    let first_line = text.split('\n').next().unwrap_or_default();
                    room -= self.width(first_line) as isize;
                    if room < 0 {
                        return false;
                    }
                    if first_line.len() < text.len() {
                        // A line break inside the text: fine after the group,
                        // where the line ends there anyway, never inside it.
                        return stack.is_empty();
                    }
                }
                Doc::Line if mode == Mode::Flat => room -= 1,
                Doc::SoftLine if mode == Mode::Flat => {}
                Doc::HardLine if mode == Mode::Flat => return false,
                Doc::Line | Doc::SoftLine | Doc::HardLine => return true,
                Doc::Concat(docs) => stack.extend(docs.iter().rev().map(|doc| (level, mode, doc))),
                Doc::Indent(doc) => stack.push((level + 1, mode, doc)),
                Doc::Group(doc) => stack.push((level, mode, doc)),
                // The preferred layout is what's measured; the printer checks
                // the others when it gets there.
                Doc::Choice(layouts) => stack.extend(layouts.first().map(|doc| (level, mode, doc))),
            }
            if room < 0 {
                return false;
            }
        }
    }

    fn write(&mut self, text: &str) {
        let newline = self.settings.newline.as_str();
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                self.end_line(newline);
            }
            if line.is_empty() {
                continue;
            }
            if let Some(level) = self.pending_indent.take() {
                self.write_indent(level);
            }
            self.out.push_str(line);
            self.column += self.width(line);
        }
    }

    fn write_verbatim(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(level) = self.pending_indent.take() {
            self.write_indent(level);
        }
        self.out.push_str(text);
        self.kept = self.out.len();
        match text.rsplit_once('\n') {
            Some((before, last)) => {
                let widest = before.split('\n').map(|line| self.width(line)).max().unwrap_or(0);
                self.widest = self.widest.max(self.column + widest);
                self.column = self.width(last);
            }
            None => self.column += self.width(text),
        }
    }

    fn newline(&mut self, level: usize) {
        self.end_line(self.settings.newline.as_str());
        self.pending_indent = Some(level);
    }

    /// End the line, dropping its trailing whitespace: what text left there
    /// (a comment's `\r`, a space before a break) or an indentation with
    /// nothing after it.
    fn end_line(&mut self, newline: &str) {
        let trimmed = self.out[self.kept..].trim_end_matches([' ', '\t', '\r']).len() + self.kept;
        self.out.truncate(trimmed);
        self.widest = self.widest.max(self.column);
        self.out.push_str(newline);
        self.column = 0;
        self.pending_indent = None;
    }

    fn write_indent(&mut self, level: usize) {
        match self.settings.indent {
            Indent::Spaces(n) => self.out.push_str(&" ".repeat(n * level)),
            Indent::Tabs => self.out.push_str(&"\t".repeat(level)),
        }
        self.column += self.indent_width(level);
    }

    /// The column the next text starts at, counting indentation still to be
    /// written.
    fn column_after_indent(&self) -> usize {
        self.column + self.pending_indent.map_or(0, |level| self.indent_width(level))
    }

    fn indent_width(&self, level: usize) -> usize {
        match self.settings.indent {
            Indent::Spaces(n) => n * level,
            Indent::Tabs => self.settings.tab_width * level,
        }
    }

    fn width(&self, text: &str) -> usize {
        width(text, self.settings.tab_width)
    }
}

/// Display width, a tab counting as `tab_width`.
pub(crate) fn width(text: &str, tab_width: usize) -> usize {
    let tabs = text.matches('\t').count();
    text.width() + tabs * tab_width
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Newline;

    fn text(s: &str) -> Doc {
        Doc::text(s)
    }

    fn concat(docs: impl IntoIterator<Item = Doc>) -> Doc {
        Doc::Concat(docs.into_iter().collect())
    }

    /// `{ a, b, c }`, broken one item per line when it doesn't fit.
    fn block(items: &[&str]) -> Doc {
        let mut inner = vec![];
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                inner.push(text(","));
            }
            inner.push(Doc::Line);
            inner.push(text(item));
        }
        Doc::group(concat([text("{"), Doc::indent(concat(inner)), Doc::Line, text("}")]))
    }

    fn width(max_width: usize) -> Settings {
        Settings { max_width, ..Settings::default() }
    }

    #[test]
    fn a_group_stays_flat_when_it_fits_and_breaks_when_it_doesnt() {
        let doc = block(&["alpha", "beta"]);
        assert_eq!(print(&doc, &width(40)), "{ alpha, beta }");
        assert_eq!(print(&doc, &width(10)), "{\n    alpha,\n    beta\n}");
    }

    #[test]
    fn a_group_fits_up_to_the_next_line_break_after_it() {
        // `{ a }` fits in 6 columns alone, but not with `;;;` after it.
        let doc = concat([block(&["a"]), text(";;;"), Doc::HardLine, text("x")]);
        assert_eq!(print(&doc, &width(6)), "{\n    a\n};;;\nx");
        assert_eq!(print(&doc, &width(8)), "{ a };;;\nx");
    }

    #[test]
    fn a_hard_line_breaks_its_group() {
        let doc = Doc::group(concat([text("a"), Doc::Line, text("// c"), Doc::HardLine, text("b")]));
        assert_eq!(print(&doc, &width(80)), "a\n// c\nb");
    }

    #[test]
    fn blank_lines_and_line_ends_carry_no_trailing_whitespace() {
        let doc = Doc::indent(concat([text("a  "), Doc::HardLine, Doc::HardLine, text("b")]));
        assert_eq!(print(&doc, &width(80)), "a\n\n    b");
    }

    #[test]
    fn tabs_indent_and_count_as_tab_width() {
        let settings = Settings { indent: Indent::Tabs, tab_width: 8, max_width: 14, ..Settings::default() };
        let doc = Doc::indent(concat([Doc::HardLine, block(&["a", "b"])]));
        // At one tab (8 columns) `{ a, b }` needs 16: it breaks.
        assert_eq!(print(&doc, &settings), "\n\t{\n\t\ta,\n\t\tb\n\t}");
    }

    #[test]
    fn text_with_line_breaks_takes_the_configured_newline() {
        let settings = Settings { newline: Newline::Crlf, ..Settings::default() };
        let doc = concat([text("/* a  \r\n   b */"), Doc::HardLine, text("c")]);
        assert_eq!(print(&doc, &settings), "/* a\r\n   b */\r\nc");
    }

    #[test]
    fn verbatim_text_is_never_trimmed() {
        let doc = concat([Doc::verbatim("a  \n  b  "), Doc::HardLine, text("c  "), Doc::HardLine]);
        assert_eq!(print(&doc, &width(80)), "a  \n  b  \nc\n");
    }

    #[test]
    fn wide_characters_count_by_display_width() {
        // Six CJK characters are 12 columns.
        let doc = block(&["名前名前名前"]);
        assert_eq!(print(&doc, &width(16)), "{ 名前名前名前 }");
        assert_eq!(print(&doc, &width(15)), "{\n    名前名前名前\n}");
    }

    #[test]
    fn a_choice_takes_the_first_layout_that_fits_and_the_last_otherwise() {
        let wide = text("aaaaaaaaaa");
        let narrow = concat([text("aaaaa"), Doc::HardLine, text("aaaaa")]);
        let doc = Doc::Choice(vec![wide, narrow]);
        assert_eq!(print(&doc, &width(10)), "aaaaaaaaaa");
        assert_eq!(print(&doc, &width(9)), "aaaaa\naaaaa");
        assert_eq!(print(&doc, &width(2)), "aaaaa\naaaaa");
    }
}
