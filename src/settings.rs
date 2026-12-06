//! The printer's settings. Fixed defaults for now; the config file that sets
//! them comes later (`docs/config.md`).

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
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            indent: Indent::Spaces(4),
            tab_width: 4,
            max_width: 100,
            newline: Newline::Lf,
            max_blank_lines: 1,
        }
    }
}
