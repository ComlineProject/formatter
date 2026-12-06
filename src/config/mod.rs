//! The formatter's configuration: a file of its own, found by searching up
//! from the formatted file (`docs/config.md`).
//!
//! Two formats are read while one is chosen: Comline's own syntax
//! (`format.idf`, [`idf`]) and KDL (`comline-format.kdl`, [`kdl`]). Each
//! reader turns its file into [`Entry`]s, and [`Config::resolve`] does the
//! rest, so the two can't mean different things.
//!
//! Every value is resolved in layers, each overriding the one before: the
//! style edition's defaults, then the presets the file names, then the
//! settings it sets itself. Each value keeps the layer it came from
//! ([`Config::describe`]).

pub mod idf;
pub mod kdl;

use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::settings::{EmptyBlocks, Indent, Newline, Settings};

/// The file names searched for, one per format.
pub const IDF_FILE: &str = "format.idf";
pub const KDL_FILE: &str = "comline-format.kdl";

/// One `key = value` of a config file, whatever its format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub value: Value,
    /// Where the entry is, in the file's text.
    pub span: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A bare name or a string: `tabs`, `"tabs"`.
    Name(String),
    Integer(i64),
    Bool(bool),
    /// Anything else (a dictionary, a list), named for the error.
    Other(&'static str),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Name(name) => write!(f, "`{name}`"),
            Value::Integer(n) => write!(f, "{n}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Other(what) => write!(f, "{what}"),
        }
    }
}

/// What a config file got wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub path: PathBuf,
    pub message: String,
    /// Where, in the file's text, when it's one place.
    pub span: Option<Range<usize>>,
    /// The line and column `span` starts at, 1-based.
    pub at: Option<(usize, usize)>,
}

impl ConfigError {
    fn new(path: &Path, source: &str, span: Option<Range<usize>>, message: impl Into<String>) -> Self {
        let at = span.as_ref().map(|span| line_column(source, span.start));
        ConfigError { path: path.to_path_buf(), message: message.into(), span, at }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.at {
            Some((line, column)) => write!(f, "{}:{line}:{column}: {}", self.path.display(), self.message),
            None => write!(f, "{}: {}", self.path.display(), self.message),
        }
    }
}

fn line_column(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset.min(source.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, column)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StyleEdition {
    E1 = 1,
}

impl StyleEdition {
    pub const ALL: &'static [StyleEdition] = &[StyleEdition::E1];
    pub const LATEST: StyleEdition = StyleEdition::E1;

    fn from_number(n: i64) -> Option<Self> {
        Self::ALL.iter().copied().find(|e| *e as i64 == n)
    }
}

/// Where a value came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Layer {
    /// The style edition's default.
    Edition(StyleEdition),
    /// A preset the file names: `group = member`.
    Preset { group: &'static str, member: &'static str },
    /// The file sets it itself.
    File,
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Layer::Edition(edition) => write!(f, "style edition {}", *edition as u8),
            Layer::Preset { group, member } => write!(f, "preset {group} = {member}"),
            Layer::File => write!(f, "the config file"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sourced<T> {
    pub value: T,
    pub from: Layer,
}

/// The kind of indentation, apart from its width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentKind {
    Spaces,
    Tabs,
}

/// A resolved configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub style_edition: Sourced<StyleEdition>,
    pub indent: Sourced<IndentKind>,
    pub indent_width: Sourced<usize>,
    pub tab_width: Sourced<usize>,
    pub max_width: Sourced<usize>,
    pub newline: Sourced<Newline>,
    pub max_blank_lines: Sourced<usize>,
    pub empty_blocks: Sourced<EmptyBlocks>,
}

impl Default for Config {
    fn default() -> Self {
        Config::defaults(StyleEdition::LATEST)
    }
}

/// A preset's effect: the values it sets.
#[derive(Clone, Copy)]
enum Set {
    Indent(IndentKind),
    MaxBlankLines(usize),
    EmptyBlocks(EmptyBlocks),
}

/// A preset: its name and the values it sets.
type Member = (&'static str, &'static [Set]);

/// The preset groups: each a key, whose value names one member. A member is
/// a bundle of the values it sets. Frozen per style edition: a different
/// bundle is a new edition.
const PRESETS: &[(&str, &[Member])] = &[
    ("indent", &[("spaces", &[Set::Indent(IndentKind::Spaces)]), ("tabs", &[Set::Indent(IndentKind::Tabs)])]),
    ("blank_lines", &[("keep", &[Set::MaxBlankLines(1)]), ("collapse", &[Set::MaxBlankLines(0)])]),
    (
        "empty_blocks",
        &[("closed", &[Set::EmptyBlocks(EmptyBlocks::Closed)]), ("open", &[Set::EmptyBlocks(EmptyBlocks::Open)])],
    ),
];

/// The settings a file sets itself, and the range each may take.
const SETTINGS: &[(&str, Range<i64>)] = &[
    ("indent_width", 1..17),
    ("tab_width", 1..17),
    ("max_width", 20..1001),
    ("max_blank_lines", 0..11),
];

impl Config {
    /// What `edition` sets before any file does.
    pub fn defaults(edition: StyleEdition) -> Config {
        fn at<T>(value: T, edition: StyleEdition) -> Sourced<T> {
            Sourced { value, from: Layer::Edition(edition) }
        }
        Config {
            style_edition: at(edition, edition),
            indent: at(IndentKind::Spaces, edition),
            indent_width: at(4, edition),
            tab_width: at(4, edition),
            max_width: at(100, edition),
            newline: at(Newline::Lf, edition),
            max_blank_lines: at(1, edition),
            empty_blocks: at(EmptyBlocks::Closed, edition),
        }
    }

    /// Read the config file at `path`, in the format its name says.
    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        let source = std::fs::read_to_string(path)
            .map_err(|e| ConfigError::new(path, "", None, format!("can't read it: {e}")))?;
        let entries = if path.extension().is_some_and(|e| e == "kdl") {
            kdl::entries(path, &source)?
        } else {
            idf::entries(path, &source)?
        };
        Config::resolve(path, &source, &entries)
    }

    /// The configuration `entries` (read from `path`, whose text is
    /// `source`) describe.
    pub fn resolve(path: &Path, source: &str, entries: &[Entry]) -> Result<Config, ConfigError> {
        let error = |entry: &Entry, message: String| ConfigError::new(path, source, Some(entry.span.clone()), message);

        for (i, entry) in entries.iter().enumerate() {
            if let Some(first) = entries[..i].iter().find(|e| e.key == entry.key) {
                let (line, _) = line_column(source, first.span.start);
                return Err(error(entry, format!("`{}` is set twice; first on line {line}", entry.key)));
            }
        }

        let edition = match entries.iter().find(|e| e.key == "style_edition") {
            None => StyleEdition::LATEST,
            Some(entry) => match entry.value {
                Value::Integer(n) => StyleEdition::from_number(n).ok_or_else(|| {
                    error(entry, format!("style edition {n} isn't one this formatter knows (it knows 1)"))
                })?,
                ref other => return Err(error(entry, format!("`style_edition` is a number, not {other}"))),
            },
        };
        let mut config = Config::defaults(edition);
        if entries.iter().any(|e| e.key == "style_edition") {
            config.style_edition.from = Layer::File;
        }

        // Presets first, then the file's own settings over them.
        for entry in entries {
            let Some((group, members)) = PRESETS.iter().find(|(group, _)| *group == entry.key) else { continue };
            let Value::Name(name) = &entry.value else {
                return Err(error(entry, format!("`{group}` names a preset ({}), not {}", names(members), entry.value)));
            };
            let Some((member, sets)) = members.iter().find(|(member, _)| member == name) else {
                return Err(error(entry, format!("`{group}` has no preset `{name}`: it has {}", names(members))));
            };
            let from = Layer::Preset { group, member };
            for set in *sets {
                config.apply(*set, from.clone());
            }
        }
        for entry in entries {
            match entry.key.as_str() {
                "style_edition" => {}
                key if PRESETS.iter().any(|(group, _)| *group == key) => {}
                "newline" => {
                    config.newline = match &entry.value {
                        Value::Name(name) if name == "lf" => Sourced { value: Newline::Lf, from: Layer::File },
                        Value::Name(name) if name == "crlf" => Sourced { value: Newline::Crlf, from: Layer::File },
                        other => return Err(error(entry, format!("`newline` is `lf` or `crlf`, not {other}"))),
                    }
                }
                key => {
                    let Some((_, range)) = SETTINGS.iter().find(|(name, _)| *name == key) else {
                        return Err(error(entry, format!("unknown setting `{key}`; known: {}", known())));
                    };
                    let n = match entry.value {
                        Value::Integer(n) if range.contains(&n) => n as usize,
                        Value::Integer(n) => {
                            return Err(error(entry, format!("`{key}` is from {} to {}, not {n}", range.start, range.end - 1)))
                        }
                        ref other => return Err(error(entry, format!("`{key}` is a number, not {other}"))),
                    };
                    let value = Sourced { value: n, from: Layer::File };
                    match key {
                        "indent_width" => config.indent_width = value,
                        "tab_width" => config.tab_width = value,
                        "max_width" => config.max_width = value,
                        "max_blank_lines" => config.max_blank_lines = value,
                        _ => unreachable!("every name in SETTINGS has an arm"),
                    }
                }
            }
        }
        Ok(config)
    }

    fn apply(&mut self, set: Set, from: Layer) {
        match set {
            Set::Indent(value) => self.indent = Sourced { value, from },
            Set::MaxBlankLines(value) => self.max_blank_lines = Sourced { value, from },
            Set::EmptyBlocks(value) => self.empty_blocks = Sourced { value, from },
        }
    }

    /// What the formatter is run with.
    pub fn settings(&self) -> Settings {
        Settings {
            indent: match self.indent.value {
                IndentKind::Spaces => Indent::Spaces(self.indent_width.value),
                IndentKind::Tabs => Indent::Tabs,
            },
            tab_width: self.tab_width.value,
            max_width: self.max_width.value,
            newline: self.newline.value,
            max_blank_lines: self.max_blank_lines.value,
            empty_blocks: self.empty_blocks.value,
        }
    }

    /// Every value and where it came from, one a line in `.idf` syntax: what
    /// `--print-config` shows.
    pub fn describe(&self) -> String {
        let indent = match self.indent.value {
            IndentKind::Spaces => "spaces",
            IndentKind::Tabs => "tabs",
        };
        let newline = match self.newline.value {
            Newline::Lf => "lf",
            Newline::Crlf => "crlf",
        };
        let empty_blocks = match self.empty_blocks.value {
            EmptyBlocks::Closed => "closed",
            EmptyBlocks::Open => "open",
        };
        let lines = [
            ("style_edition", (self.style_edition.value as u8).to_string(), &self.style_edition.from),
            ("indent", indent.to_string(), &self.indent.from),
            ("indent_width", self.indent_width.value.to_string(), &self.indent_width.from),
            ("tab_width", self.tab_width.value.to_string(), &self.tab_width.from),
            ("max_width", self.max_width.value.to_string(), &self.max_width.from),
            ("newline", newline.to_string(), &self.newline.from),
            ("max_blank_lines", self.max_blank_lines.value.to_string(), &self.max_blank_lines.from),
            ("empty_blocks", empty_blocks.to_string(), &self.empty_blocks.from),
        ];
        let width = lines.iter().map(|(k, v, _)| k.len() + v.len()).max().unwrap_or(0) + 3;
        lines
            .iter()
            .map(|(key, value, from)| {
                let line = format!("{key} = {value}");
                format!("{line:<width$} // {from}\n")
            })
            .collect()
    }
}

fn names(members: &[Member]) -> String {
    members.iter().map(|(name, _)| format!("`{name}`")).collect::<Vec<_>>().join(", ")
}

fn known() -> String {
    let mut keys: Vec<&str> = vec!["style_edition", "newline"];
    keys.extend(PRESETS.iter().map(|(group, _)| *group));
    keys.extend(SETTINGS.iter().map(|(name, _)| *name));
    keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")
}

/// The config file for a file in `dir`: the nearest [`IDF_FILE`] or
/// [`KDL_FILE`], searching up from `dir`. Files don't merge: the nearest is
/// the whole configuration. A directory with both is an error.
pub fn find(dir: &Path) -> Result<Option<PathBuf>, ConfigError> {
    for dir in dir.ancestors() {
        let (idf, kdl) = (dir.join(IDF_FILE), dir.join(KDL_FILE));
        match (idf.is_file(), kdl.is_file()) {
            (true, true) => {
                return Err(ConfigError::new(
                    dir,
                    "",
                    None,
                    format!("has both {IDF_FILE} and {KDL_FILE}; keep one"),
                ))
            }
            (true, false) => return Ok(Some(idf)),
            (false, true) => return Ok(Some(kdl)),
            (false, false) => {}
        }
    }
    Ok(None)
}

/// The configuration for a file in `dir`: its config file's, or the latest
/// style edition's defaults when there's none.
pub fn for_dir(dir: &Path) -> Result<Config, ConfigError> {
    match find(dir)? {
        Some(path) => Config::load(&path),
        None => Ok(Config::default()),
    }
}
