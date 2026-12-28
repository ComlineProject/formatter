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

use crate::rules::{Selector, SpaceRule, Spaces, MAX_SPACES};
use crate::settings::{Braces, EmptyBlocks, Fields, Indent, Newline, Settings};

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
    /// The `rules` table: a selector and its settings, each.
    Rules(Vec<RuleEntry>),
    /// Anything else (a dictionary, a list), named for the error.
    Other(&'static str),
}

/// One rule as a file writes it: `struct::name = { space_before = 3 }`,
/// or `struct.name space_before=3`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleEntry {
    pub selector: String,
    pub settings: Vec<(String, Value)>,
    pub span: Range<usize>,
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Name(name) => write!(f, "`{name}`"),
            Value::Integer(n) => write!(f, "{n}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Rules(_) => write!(f, "a table of rules"),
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
    /// A config file this one extends: everything it resolved to, a layer
    /// below this file's presets.
    Extended(PathBuf),
    /// A preset the file names: `group = member`.
    Preset { group: &'static str, member: &'static str },
    /// The file sets it itself.
    File,
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Layer::Edition(edition) => write!(f, "style edition {}", *edition as u8),
            Layer::Extended(path) => write!(f, "extended from {}", path.display()),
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
    pub braces: Sourced<Braces>,
    pub fields: Sourced<Fields>,
    /// The granular rules, presets' and the file's.
    pub rules: Vec<Rule>,
}

/// A granular rule ([`crate::rules`]), and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub selector: Selector,
    pub space_before: Option<Spaces>,
    pub space_after: Option<Spaces>,
    pub from: Layer,
    /// Which rule wins: one of a higher rank. A file's presets are over
    /// everything it extends, and its own rules over its presets. A file that
    /// extends it keeps that order, below its own.
    pub rank: usize,
    /// `path:line:column`, for an error that names it.
    pub origin: String,
    /// Where it is in its file.
    pub span: Range<usize>,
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
    Braces(Braces),
    Fields(Fields),
    /// A granular rule: its selector, then spaces before and after.
    Rule(&'static str, Option<Spaces>, Option<Spaces>),
}

impl Set {
    /// Whether it's a rule that only goes back to the style's own spacing.
    fn is_style(&self) -> bool {
        let style = |spaces: &Option<Spaces>| !matches!(spaces, Some(Spaces::Exactly(_)));
        matches!(self, Set::Rule(_, before, after) if style(before) && style(after))
    }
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
    ("braces", &[("same_line", &[Set::Braces(Braces::SameLine)]), ("next_line", &[Set::Braces(Braces::NextLine)])]),
    ("fields", &[("plain", &[Set::Fields(Fields::Plain)]), ("aligned", &[Set::Fields(Fields::Aligned)])]),
    // Presets made of rules. The one that is the style's own spacing says so for
    // every gap the others set, or it couldn't undo them in a file it extends.
    ("annotations", &[("spaced", &annotation_eq(Spaces::Style)), ("tight", &annotation_eq(Spaces::Exactly(0)))]),
    (
        "colons",
        &[
            ("after", &[Set::Rule("colon", Some(Spaces::Style), None)]),
            ("around", &[Set::Rule("colon", Some(Spaces::Exactly(1)), None)]),
        ],
    ),
];

/// `spaces` around the `=` of an annotation, and of its arguments.
const fn annotation_eq(spaces: Spaces) -> [Set; 2] {
    [Set::Rule("annotation.eq", Some(spaces), Some(spaces)), Set::Rule("annotation_arg.eq", Some(spaces), Some(spaces))]
}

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
            braces: at(Braces::SameLine, edition),
            fields: at(Fields::Plain, edition),
            rules: vec![],
        }
    }

    /// Read the config file at `path`, in the format its name says.
    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        Config::load_from(path, &mut vec![])
    }

    /// [`Config::load`], with the files already being loaded through
    /// `extends`, to refuse a cycle.
    fn load_from(path: &Path, loading: &mut Vec<PathBuf>) -> Result<Config, ConfigError> {
        let source = std::fs::read_to_string(path)
            .map_err(|e| ConfigError::new(path, "", None, format!("can't read it: {e}")))?;
        let entries = if path.extension().is_some_and(|e| e == "kdl") {
            kdl::entries(path, &source)?
        } else {
            idf::entries(path, &source)?
        };

        let base = match entries.iter().find(|e| e.key == "extends") {
            None => None,
            Some(entry) => {
                let error = |message: String| ConfigError::new(path, &source, Some(entry.span.clone()), message);
                let Value::Name(relative) = &entry.value else {
                    return Err(error(format!("`extends` is a path to a config file, not {}", entry.value)));
                };
                let base = path.parent().unwrap_or(Path::new(".")).join(relative);
                let canonical = base.canonicalize().map_err(|e| error(format!("can't read `{relative}`: {e}")))?;
                if loading.contains(&canonical) {
                    return Err(error(format!("`{relative}` extends this file back: a cycle")));
                }
                loading.push(canonical);
                let config = Config::load_from(&base, loading)?;
                loading.pop();
                Some((base, config))
            }
        };
        Config::resolve(path, &source, &entries, base)
    }

    /// The configuration `entries` (read from `path`, whose text is
    /// `source`) describe, over `base` when the file extends one.
    pub fn resolve(
        path: &Path,
        source: &str,
        entries: &[Entry],
        base: Option<(PathBuf, Config)>,
    ) -> Result<Config, ConfigError> {
        let error = |entry: &Entry, message: String| ConfigError::new(path, source, Some(entry.span.clone()), message);

        for (i, entry) in entries.iter().enumerate() {
            if let Some(first) = entries[..i].iter().find(|e| e.key == entry.key) {
                let (line, _) = line_column(source, first.span.start);
                return Err(error(entry, format!("`{}` is set twice; first on line {line}", entry.key)));
            }
        }

        let base_edition = base.as_ref().map(|(_, config)| config.style_edition.value);
        let edition = match entries.iter().find(|e| e.key == "style_edition") {
            None => base_edition.unwrap_or(StyleEdition::LATEST),
            Some(entry) => match entry.value {
                Value::Integer(n) => {
                    let edition = StyleEdition::from_number(n).ok_or_else(|| {
                        error(entry, format!("style edition {n} isn't one this formatter knows (it knows 1)"))
                    })?;
                    if let Some(base) = base_edition.filter(|base| *base != edition) {
                        let message = format!("style edition {n}, but the file it extends is in {}", base as u8);
                        return Err(error(entry, message));
                    }
                    edition
                }
                ref other => return Err(error(entry, format!("`style_edition` is a number, not {other}"))),
            },
        };
        let mut config = match base {
            Some((base_path, base)) => base.extended_from(&base_path),
            None => Config::defaults(edition),
        };
        if entries.iter().any(|e| e.key == "style_edition") {
            config.style_edition.from = Layer::File;
        }
        let extended = config.rules.iter().map(|rule| rule.rank).max().unwrap_or(0);
        let (preset_rank, file_rank) = (extended + 1, extended + 2);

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
            // With no rule below it there's nothing to go back from.
            for set in sets.iter().filter(|set| extended > 0 || !set.is_style()) {
                config.apply(*set, from.clone(), preset_rank);
            }
        }
        for entry in entries {
            match entry.key.as_str() {
                "style_edition" | "extends" => {}
                "rules" => {
                    let Value::Rules(rules) = &entry.value else {
                        return Err(error(entry, format!("`rules` is a table of rules, not {}", entry.value)));
                    };
                    for rule in rules {
                        config.rules.push(read_rule(path, source, rule, file_rank)?);
                    }
                }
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
        // Only this file's own: another's were checked as it was read, and their
        // spans are places in its text, not in this one.
        let own: Vec<&Rule> = config.rules.iter().filter(|rule| rule.from == Layer::File).collect();
        for (i, rule) in own.iter().enumerate() {
            if let Some(first) = own[..i].iter().find(|r| r.selector == rule.selector) {
                let (line, _) = line_column(source, first.span.start);
                let message = format!("the rule for `{}` is written twice; first on line {line}", rule.selector);
                return Err(ConfigError::new(path, source, Some(rule.span.clone()), message));
            }
        }
        Ok(config)
    }

    /// This configuration as the base of a file that extends `path`: every
    /// value from it, a layer below that file's presets. Values it got from a
    /// file further down keep naming that file.
    fn extended_from(mut self, path: &Path) -> Config {
        let layer = |from: &mut Layer| {
            if !matches!(from, Layer::Extended(_)) {
                *from = Layer::Extended(path.to_path_buf());
            }
        };
        // Every field by name: a new one doesn't compile until it's here.
        let Config {
            style_edition,
            indent,
            indent_width,
            tab_width,
            max_width,
            newline,
            max_blank_lines,
            empty_blocks,
            braces,
            fields,
            rules,
        } = &mut self;
        layer(&mut style_edition.from);
        layer(&mut indent.from);
        layer(&mut indent_width.from);
        layer(&mut tab_width.from);
        layer(&mut max_width.from);
        layer(&mut newline.from);
        layer(&mut max_blank_lines.from);
        layer(&mut empty_blocks.from);
        layer(&mut braces.from);
        layer(&mut fields.from);
        for rule in rules {
            layer(&mut rule.from);
        }
        self
    }

    fn apply(&mut self, set: Set, from: Layer, rank: usize) {
        match set {
            Set::Indent(value) => self.indent = Sourced { value, from },
            Set::MaxBlankLines(value) => self.max_blank_lines = Sourced { value, from },
            Set::EmptyBlocks(value) => self.empty_blocks = Sourced { value, from },
            Set::Braces(value) => self.braces = Sourced { value, from },
            Set::Fields(value) => self.fields = Sourced { value, from },
            Set::Rule(selector, space_before, space_after) => {
                let selector = Selector::parse(selector).expect("a preset's selectors are the grammars'");
                let origin = from.to_string();
                self.rules.push(Rule { selector, space_before, space_after, from, rank, origin, span: 0..0 });
            }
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
            braces: self.braces.value,
            fields: self.fields.value,
            rules: self
                .rules
                .iter()
                .map(|rule| SpaceRule {
                    selector: rule.selector.clone(),
                    before: rule.space_before,
                    after: rule.space_after,
                    rank: rule.rank,
                    origin: rule.origin.clone(),
                })
                .collect(),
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
        let braces = match self.braces.value {
            Braces::SameLine => "same_line",
            Braces::NextLine => "next_line",
        };
        let fields = match self.fields.value {
            Fields::Plain => "plain",
            Fields::Aligned => "aligned",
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
            ("braces", braces.to_string(), &self.braces.from),
            ("fields", fields.to_string(), &self.fields.from),
        ];
        let mut lines: Vec<(String, &Layer)> =
            lines.iter().map(|(key, value, from)| (format!("{key} = {value}"), *from)).collect();
        for rule in &self.rules {
            let mut settings = vec![];
            settings.extend(rule.space_before.map(|n| format!("space_before = {n}")));
            settings.extend(rule.space_after.map(|n| format!("space_after = {n}")));
            lines.push((format!("rules.{} = {{ {} }}", rule.selector, settings.join(" ")), &rule.from));
        }
        let width = lines.iter().map(|(line, _)| line.len()).max().unwrap_or(0);
        lines.iter().map(|(line, from)| format!("{line:<width$} // {from}\n")).collect()
    }
}

/// A rule as written, checked: a selector the grammars know, and spaces in
/// range.
fn read_rule(path: &Path, source: &str, entry: &RuleEntry, rank: usize) -> Result<Rule, ConfigError> {
    let error = |message: String| ConfigError::new(path, source, Some(entry.span.clone()), message);
    let selector = Selector::parse(&entry.selector).map_err(error)?;
    let (mut space_before, mut space_after) = (None, None);
    for (key, value) in &entry.settings {
        let n = match value {
            Value::Integer(n) if (0..=MAX_SPACES as i64).contains(n) => *n as usize,
            other => return Err(error(format!("`{key}` is a number of spaces from 0 to {MAX_SPACES}, not {other}"))),
        };
        let slot = match key.as_str() {
            "space_before" => &mut space_before,
            "space_after" => &mut space_after,
            other => return Err(error(format!("a rule sets `space_before` or `space_after`, not `{other}`"))),
        };
        if slot.replace(Spaces::Exactly(n)).is_some() {
            return Err(error(format!("`{key}` is set twice in the rule for `{selector}`")));
        }
    }
    if space_before.is_none() && space_after.is_none() {
        return Err(error(format!("the rule for `{selector}` sets nothing")));
    }
    let (line, column) = line_column(source, entry.span.start);
    let origin = format!("{}:{line}:{column}", path.display());
    Ok(Rule { selector, space_before, space_after, from: Layer::File, rank, origin, span: entry.span.clone() })
}

fn names(members: &[Member]) -> String {
    members.iter().map(|(name, _)| format!("`{name}`")).collect::<Vec<_>>().join(", ")
}

fn known() -> String {
    let mut keys: Vec<&str> = vec!["extends", "style_edition", "newline", "rules"];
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
