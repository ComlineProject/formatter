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

### M1: layout document and printer
- The document IR (`text`, `line`, `softline`, `hardline`, `indent`,
  `group`) and a width-fitting printer: tabs or spaces, tab width, max width,
  newline style. Hand-rolled or the `pretty` crate. Decide by whether
  ordered fallback alternatives (design.md, "Rule priority") fit `pretty`'s
  model.
- Comment attachment: trailing (same line as the previous token) versus
  leading. Blank lines kept, capped.
- `verify` module: the four invariants, as a function both the tests and a
  `--verify` flag can call.

### M2: default style for `.ids`
- A builder for every declaration: `use`, `const`, `struct`, `enum`,
  `protocol`, `error`, `settings`, `validator`, type alias, and annotations
  and docstrings on each.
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
