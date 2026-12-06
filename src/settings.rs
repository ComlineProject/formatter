//! What the formatter is run with: the defaults, or what a config file
//! resolves to ([`crate::config::Config::settings`]).

/// How one level of indentation is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Indent {
    Spaces(usize),
    Tabs,
}

/// The line break written between lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Newline {
    Lf,
    Crlf,
}

impl Newline {
    pub fn as_str(self) -> &'static str {
        match self {
            Newline::Lf => "\n",
            Newline::Crlf => "\r\n",
        }
    }
}

/// How a block with nothing in it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyBlocks {
    /// `struct A {}`
    Closed,
    /// `struct A {` and `}` on lines of their own.
    Open,
}

/// Where a block's `{` goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Braces {
    /// `struct A {`
    SameLine,
    /// `struct A` and `{` on the next line.
    NextLine,
}

/// How the fields of a block line up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fields {
    /// `name: type`, one space after the colon.
    Plain,
    /// Every field's type in one column, where every line still fits.
    Aligned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub indent: Indent,
    /// How wide a tab counts as when measuring a line, whether it indents or
    /// sits inside a comment.
    pub tab_width: usize,
    /// The widest a line should be. A line goes past it only when nothing is
    /// left to break.
    pub max_width: usize,
    pub newline: Newline,
    /// The most blank lines kept in a row. More are collapsed to this many.
    pub max_blank_lines: usize,
    pub empty_blocks: EmptyBlocks,
    /// Schemas only: a package config's dictionaries are laid out as written.
    pub braces: Braces,
    pub fields: Fields,
    /// Spaces before and after named slots, over the style's.
    pub rules: Vec<crate::rules::SpaceRule>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            indent: Indent::Spaces(4),
            tab_width: 4,
            max_width: 100,
            newline: Newline::Lf,
            max_blank_lines: 1,
            empty_blocks: EmptyBlocks::Closed,
            braces: Braces::SameLine,
            fields: Fields::Plain,
            rules: vec![],
        }
    }
}
