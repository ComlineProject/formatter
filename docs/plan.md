# Plan

What's built and what's next. For the reasoning, see [design.md](design.md).

## Milestones

### M0: lossless token stream ✅
- The crate, against `comline-core` by git rev.
- `syntax::parse`: core's two grammars, refusing files with syntax errors.
- `tokens::lex`: tokens with their tree path, and trivia gaps (whitespace
  with line-break counts, line and block comments) placed by position.
- `tests/corpus/`: 46 `.ids`/`.idp` files from core's stdlib, examples and
  migration corpus, the CLI fixtures and the VS Code test workspace. Every
  file rebuilds byte for byte.
- `examples/dump.rs`: prints a file's tokens and gaps, for working on
  builders.

### M1: layout document and printer ✅
- `doc`: the document IR (`Text`, `Line`, `SoftLine`, `HardLine`,
  `Indent`, `Group`, plus `Choice` for ordered fallback layouts) and a
  hand-rolled printer. `pretty` has no equivalent of `Choice`, which the rule
  priority design needs. The printer never recurses. It handles tabs or
  spaces, tab width, max width, the newline, and display width for wide
  characters. It never leaves trailing whitespace.
- `settings`: the printer's settings, fixed defaults until the config file.
- `gap`: a gap's comments, which ones trail the previous token (those on its
  line), and the line breaks around each.
- `baseline`: the layout until builders exist. It keeps the author's line
  breaks and blank lines (capped), indents by bracket depth, collapses
  spaces, and never removes whitespace between tokens. Over the corpus it
  changes 3 of 46 files: a leading blank line, a whitespace-only line, and
  continuation lines inside `assert(` indented one level instead of aligned
  under the paren.
- `verify`: the four invariants (parses, same tokens, same comments,
  idempotent) as `format_checked`. The corpus passes them under three
  settings, and CRLF copies of the corpus format the same as LF.
- `examples/fmt.rs`: formats a file, checked.

### M2: default style for `.ids`
- A builder for every declaration: `use`, `const`, `struct`, `enum`,
  `protocol`, `error`, `settings`, `validator`, type alias, and annotations
  and docstrings on each. Builders replace `baseline`, declaration by
  declaration.
- Builders walk the tree, so either they don't recurse or the formatter caps
  depth like core's `parse_schema` (`MAX_SYNTAX_DEPTH`). The lexer and
  printer don't recurse.
- Continuation lines in calls: aligned under the open paren, or one indent?
  This is a default the config will expose.
- `format(source, language, &Config) -> Result<String, Error>`.
- Corpus tests: the invariants on every file, plus snapshot tests of the
  output.

### M3: default style for `.idp`

### M4: configuration
See [config.md](config.md).
- The config file: format, name and discovery.
- The global knobs and `style_edition`.
- Presets: the base presets, option-preset groups and the layered cascade,
  plus `--print-config`.
- The role vocabulary (`struct.name`, `field.colon`, ...) mapped onto
  grammar node kinds, and the spacing rule table with selectors and
  specificity.
- Layout options (brace style, alignment, trailing commas, blank lines),
  each with its fallback order.
- `--explain`.

### M5: integrations
- `comline fmt` / `comline fmt --check` in the CLI.
- The language server's formatting handler. It's currently `basic_format`,
  brace-depth re-indentation; it should call this crate instead, including
  range formatting.
- The playground. The LSP's analysis library already builds for
  `wasm32-unknown-unknown` with core's parser, so this crate should too.

### M6: fuzzing
- Random configs × corpus, checking the invariants. Also format core's fuzz
  corpus.

## Open questions

- **The config file's format.** Comline syntax (`format.idf`) or KDL
  (`comline-format.kdl`), prototyped side by side over one `Config` model
  before choosing. See [config.md](config.md).
- **Rule order:** is a tie between equally specific rules an error instead
  of "later wins"? That would also bring TOML back
  ([config.md](config.md#making-rule-order-not-matter)).
- **The `.idp` grammar's docstrings** are plain comments, while `.ids` has
  them as tokens. Should the formatter treat `//!`/`///` in `.idp`
  specially, for example by keeping them glued to the next assignment?
- **Can users ever reorder rule tiers?** Not at first (design.md).
- **Sorting `use` lines:** opt-in, or default from the first style edition?
- **Partially valid files:** refuse the whole file (current behaviour), or
  format the declarations that parse and copy the rest byte for byte?
