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

### M2: default style for `.ids` ✅
- `schema`: the style as marks on tokens plus a rule per gap (design.md,
  step 3), not one builder per construct. It covers the whole grammar:
  - items one per line;
  - `///` lines and annotations on their own lines, except annotations on
    an argument;
  - blocks always broken;
  - groups (`f(...)`, `[...]` and `{ ... }` in annotations, `use a::{...}`,
    `union(...)`) flat when they fit, otherwise one element per line;
  - f-strings left as they are.

  The walk over the tree doesn't recurse.
- Style decisions, all defaults for the config to expose:
  - empty blocks are `{}`;
  - blank lines between items are kept (capped), and dropped after `{` and
    before `}`;
  - a call that doesn't fit puts one argument per line, rather than aligning
    under the open paren;
  - annotation dictionaries are padded (`{ a = 1 }`), imports aren't
    (`::{A, B}`).
- Over the corpus, 20 of 25 schemas come out unchanged. The other 5:
  - two `struct X {\n}` become `{}`;
  - a leading blank line goes;
  - a 102-column annotation dictionary breaks;
  - `validators.ids` joins asserts that fit in 100 columns and breaks those
    that don't.
- `Doc::Verbatim` writes tokens untrimmed. An f-string's text can end in a
  space or hold a line break, and trimming it changed the message. `verify`
  now counts trailing whitespace except where a token ends a line.
- `tests/robustness.rs`: a block comment, a line comment or blank lines
  before every token of every corpus file (`.idp` too), each checked against
  the invariants. 2,400 cases by default, and all 9,668 with
  `cargo test --release -- --ignored`.

### M3: default style for `.idp` ✅
- `layout`: the engine from M2 (brackets, a rule per gap, comments), shared
  by both languages' styles now; `schema` and `package` each give only their
  marks and rules. `baseline` is gone.
- `package`: `congregation name`, one `key = value` a line. A dictionary or
  list stays broken if its author put a line break right after its opening
  bracket (Prettier's rule for objects); otherwise it's flat when it fits
  and broken when it doesn't, and then stays broken. Flat, dictionaries are
  padded (`{ a = 1 }`) and lists aren't (`[a, b]`). Blank lines between
  entries are kept (capped).
- Over the corpus, 19 of 21 configs come out unchanged. The other 2: a
  whitespace-only line, and in `stdlib--comline--config.idp` ten one-line
  `map` entries of 101 to 115 columns broken one key a line.

### M4: configuration ✅ (both formats kept, see open questions)
See [config.md](config.md).
- The `Config` model in layers (edition, `extends`, presets, the file),
  both readers (`format.idf`, `comline-format.kdl`), discovery,
  `--print-config`.
- Granular rules: `space_before`/`space_after` on `kind.slot` selectors from
  the grammars' vocabulary. Specificity decides between rules, and a tie
  that disagrees is an error.
- Presets of settings and of rules: `indent`, `blank_lines`, `empty_blocks`,
  `braces`, `fields`, `annotations`, `colons`.
- Layout options: `braces = next_line`, and `fields = aligned`, which gives
  way to `max_width`.
- `--explain`, and `extends`.
- Tests: every option at once over the corpus, and the stress test with
  every option alternating with the defaults (19,000 cases in the full
  run).

Left for later:
- Base presets (`comline`, `compact`), complete styles written as a diff
  against the default.
- Command-line overrides as the top layer, with M5's CLI.
- A hand-kept vocabulary, if the grammar's names prove unstable for
  selectors.

### M5: integrations ✅
- The crate is on GitHub (`ComlineProject/formatter`), with CI: the shared
  Rust matrix, a wasm32 build, and lint.
- Each consumer pins a commit of this crate on its own `comline-core` rev,
  so there's one core and the compiler's grammar. The CLI is on `ab5bc34`
  (core 76c34d8), the language server on `3266040` (core 868e831).
- `comline fmt [PATH...] [--check | --print-config | --explain]`:
  ComlineProject/cli#182 (merged).
- The language server formats with this crate, and with the nearest config
  file: ComlineProject/language-server#138 (merged).
- Not yet: range formatting in the language server; the playground (it links
  the language server's analysis library, which now has the formatter, but
  doesn't call it).

### M6: fuzzing ✅
See [fuzz/README.md](../fuzz/README.md).
- Random configs × corpus, checking the invariants, and that both config
  formats read a config the same: 48 configs in every test run
  (`tests/random_configs.rs`), a thousand in the ignored run (46,000
  formats, all within the invariants).
- cargo-fuzz targets, run in CI only (a minute each on a pull request, ten
  nightly): `format` (any text with a drawn config) and `config` (any text as
  a config file). Core's fuzz corpus isn't committed; it comes from the same
  repo files as `tests/corpus`, which seeds `format`.

## Open questions

- **The config file's format.** Comline syntax (`format.idf`) or KDL
  (`comline-format.kdl`). Both are kept for now, to see many more examples
  before choosing. See [config.md](config.md).
- **The `.idp` grammar's docstrings** are plain comments, while `.ids` has
  them as tokens. Should the formatter treat `//!`/`///` in `.idp`
  specially, for example by keeping them glued to the next assignment?
- **Can users ever reorder rule tiers?** Not at first (design.md).
- **Sorting `use` lines:** opt-in, or default from the first style edition?
- **Partially valid files:** refuse the whole file (current behaviour), or
  format the declarations that parse and copy the rest byte for byte?
