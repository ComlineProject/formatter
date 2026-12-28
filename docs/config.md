# Configuration file

**Built so far** (`src/config/`):
- Both candidate formats read to one model, `Config`, so they can't mean
  different things:
  - `format.idf` in Comline syntax. It holds only `key = value` lines: the
    reader puts the grammar's `congregation` header in front of the file
    before parsing, so no change to core is needed.
  - `comline-format.kdl` in KDL 2.0, one node per setting.
- Values resolve in layers (the edition's defaults, then presets, then the
  file's own settings), and each keeps where it came from.
  `Config::describe` is what `--print-config` prints.
- The nearest file wins, and a directory holding both files is an error.
- Keys so far:
  - `style_edition`;
  - presets `indent` (`spaces`, `tabs`), `blank_lines` (`keep`, `collapse`)
    and `empty_blocks` (`closed`, `open`);
  - settings `indent_width`, `tab_width`, `max_width`, `max_blank_lines` and
    `newline` (`lf`, `crlf`).
- Mistakes are reported with their line and column: an unknown key, a
  duplicate, an unknown preset, a value out of range, an unknown edition,
  a syntax error.

- **Granular rules** (`src/rules.rs`):
  - `space_before` / `space_after` on a selector, `kind.slot`
    (`struct.name`, `field.colon`) or `slot` (`colon`).
  - Kinds are the grammars' node kinds in snake_case, and slots their field
    names. An alphabetic literal is `keyword`, and every type slot is `type`.
    A helper construct's slots also belong to the construct it extends:
    `AnnotationAssignment`'s `=` is `annotation.eq`.
  - Selectors are checked against the grammars' vocabulary on load, with
    suggestions for typos. Kinds and slots are checked separately, so a
    pair that doesn't occur (`enum.colon`) matches nothing rather than
    failing.
  - A rule changes only gaps the style keeps on one line, and never joins
    two words.
  - A file's rule beats a preset's, a more specific one beats a less
    specific one, and a tie that disagrees is an error naming both, found
    when formatting.

  `.idf`: `rules = { struct::name = { space_before = 3 } }`. KDL:
  `rules { struct.name space_before=3 }`.

- **Presets** bundle settings, rules, or both. Groups:
  - `indent` (`spaces`, `tabs`), `blank_lines` (`keep`, `collapse`),
    `empty_blocks` (`closed`, `open`);
  - `braces` (`same_line`, `next_line`; schemas only);
  - `fields` (`plain`, `aligned`): types in one column in struct, error and
    validator blocks. Measured from tokens, never the source's layout, so it
    stays idempotent. A block where an aligned line would pass `max_width`
    isn't aligned, and a field with a comment inside or a rule on its `:`
    keeps its own spacing;
  - made of rules: `annotations` (`spaced`, `tight`: `@id=3`, `R(min=1)`)
    and `colons` (`after`, `around`: `name : u8`). The first of each is the
    style's own spacing: it only does something over a file this one extends,
    where it undoes the other one or a rule. `--print-config` then shows it as
    `space_before = style`.
- **`--explain`** (`comline_formatter::explain`): each place a rule or an
  option gave way, and why. A rule asked for spaces where the style breaks
  the line, where a group may break, inside a string, or between two
  words; or a block wasn't aligned because a line would be too wide.
- **`extends = "path"`**: start from another config file, in either format,
  relative to this one. Everything from it is a layer below this file's
  presets, and `--print-config` says `extended from <path>`. A cycle, a
  missing file, or a different `style_edition` is an error.

Not possible: trailing commas. The grammar doesn't accept one, and adding a
token would break the "same tokens" invariant.

The rest of this file is the design these come from. The decision is
to use **a file of its own**, not a section of `comline.toml`: formatting
belongs to a package's sources and should look the same for everyone who
edits them, while `comline.toml` belongs to whoever consumes the package.

## What the file has to express

Whatever the syntax, the same five things:

1. **`style_edition`**, which freezes what everything below expands to.
2. **A base preset**: a complete style (`comline`, `compact`, ...).
3. **Option presets**: named bundles of granular rules, the role rustfmt's
   options play (`braces = next_line`, `fields = aligned`). See
   [Presets](#presets).
4. **Plain settings**: numbers someone tunes (`max_width`, `tab_width`).
5. **Granular rules**: a selector naming where a rule applies
   (`struct.name`, `annotation.eq`) plus what it sets. Order doesn't
   matter: two equally specific rules that disagree are an error
   ([below](#making-rule-order-not-matter)).

Point 5 decides a lot. A format whose maps are formally unordered can only
hold ordered rules as a list of records, unless order stops mattering
([below](#making-rule-order-not-matter)).

## The same config in each candidate

Each version sets edition 1, the `comline` base, tab indentation, aligned
fields, width 100, three spaces before a struct's name, no space around an
annotation's `=`, and at most one blank line between fields.

### Comline's own config syntax (the `.idp` grammar)

```
//! Formatting for the acme schemas.
style acme

style_edition = 1
preset = comline
indent = tabs
fields = aligned

max_width = 100
tab_width = 4

rules = {
    struct::name = { space_before = 3 }
    annotation::eq = { space_before = 0 space_after = 0 }
    struct::fields = { blank_lines_max = 1 }
}
```

- **For it:** Comline users already know it, and everything already parses
  it: core, the language server (hover, completion and diagnostics for
  `.idp`), the playground. The formatter formats its own config, and only
  one syntax needs documenting.
- **Against it:**
  - The grammar's root is `congregation <name>`, so this needs a second
    root, a small grammar change in core. That is the only change: with
    `congregation acme` in place of `style acme`, the sketch above parses
    with today's grammar, `struct::name` keys included.
  - Dictionary entries keep their written order in the parse, so `rules`
    can be ordered by our own definition. But it reads like a map, and
    readers may not expect order to matter.
  - There is no call syntax, so presets can't take arguments. That's fine:
    see the presets section.

### KDL

```kdl
// Formatting for the acme schemas.
style-edition 1
preset comline
indent tabs
fields aligned

max-width 100
tab-width 4

rule struct.name space-before=3
rule annotation.eq space-before=0 space-after=0
rule struct.fields blank-lines-max=1
```

- **For it:** it's a document of ordered nodes, so rule order is native.
  `/-` comments out a whole node, which is handy for trying a rule on and
  off. It's the tersest of the candidates and has a maintained Rust crate
  (`kdl`).
- **Against it:** few people know it, and editors need a KDL extension to
  highlight it.

### CSS-like

```css
/* Formatting for the acme schemas. */
@style-edition 1;
@preset comline;
@apply indent.tabs, fields.aligned;

:root           { max-width: 100; tab-width: 4; }
struct > name   { space-before: 3; }
annotation > =  { space: 0; }
struct > fields { blank-lines-max: 1; }
```

- **For it:** the model is CSS's: selectors, specificity, later-wins,
  cascade layers. This syntax says what the formatter does.
- **Against it:** it needs its own parser and editor support, all new.
  Readers will also expect real CSS (`:not()`, `~`, pseudo-classes) and get
  a subset.

### TOML

```toml
# Formatting for the acme schemas.
style_edition = 1
preset = "comline"
indent = "tabs"
fields = "aligned"

max_width = 100
tab_width = 4

[[rule]]
at = "struct.name"
space_before = 3

[[rule]]
at = "annotation.eq"
space_before = 0
space_after = 0

[[rule]]
at = "struct.fields"
blank_lines_max = 1
```

- **For it:** familiar, `toml_edit` is already in the tree, and the top
  half reads well.
- **Against it:** TOML tables are unordered by specification. A
  `[rules."struct.name"]` form would lose later-wins, so ordered rules
  become `[[rule]]` blocks. That's verbose for the part a granular config
  is mostly made of.

### Also considered

- **RON** fits a Rust tree and has real enums. Outside Rust nobody knows
  it, and every entry needs a comma.
- **YAML** is familiar, but has implicit typing (`no` becomes `false`) and
  indentation-sensitive nesting, and its specification is large. It's
  the wrong trade for a file people hand-edit.
- **JSON** is ruled out.

## Comparison

| | `.idp` syntax | KDL | CSS-like | TOML |
|---|---|---|---|---|
| Known to Comline users | ✅ | ❌ | ~ (CSS, not this) | ✅ |
| Parser and editor support exists | ✅ ours | crate only | ❌ | ✅ |
| Ordered rules read naturally | ~ | ✅ | ✅ | ❌ (`[[rule]]`) |
| Fits the cascade model | ~ | ~ | ✅ | ❌ |
| Cost to adopt | grammar root in core | new dependency | new parser + tooling | none |

The two contenders are **Comline's own syntax** and **KDL**:

- **Comline syntax.** Its language server and playground support come free.
  Its stability is the worry: the grammar is pre-1.0, and a config format
  shouldn't change under its users. Editions already cover the long run.
  Changes that break existing files ship in a new edition (core's
  `edition.rs`), and a formatter config would state its edition like a
  package does. Until 1.0, though, the risk is real.
- **KDL.** Its specification is frozen, but only recently: KDL 2.0 broke
  compatibility with 1.0. Pin the crate and accept only 2.0.

The format can be decided late. The formatter reads its config into one
format-agnostic `Config` model, and each candidate is a thin reader into it.
So M4 can prototype both against real configs before choosing.

## Making rule order not matter

**Decided: a tie is an error.** That's what's built.

TOML's ordering problem disappears if order stops mattering. Two rules in
the same layer with the same specificity that both cover a gap would be an
**error**, not a "later wins". The error names both rules and asks for a
more specific one:

```
error: `struct.*` and `*.name` both set space_before on struct.name (line 12, line 15)
  help: add a rule for `struct.name` itself
```

- **Inside one file**, a rule then means the same thing wherever it's
  written, and no reader has to count lines to know which rule applies.
  TOML's `[rules."struct.name"]` form works, and its duplicate-key error
  covers two rules on one selector.
- **Between option presets** order goes too. Built-in presets in different
  groups never set the same gap, and a test checks that. User presets would
  get the same error as rules.
- **Layers keep their order.** It's fixed by the format, not by where
  things are written.

What's lost: the convenience of a broad rule followed by a narrow exception
of the same specificity. That pattern is rare, because the exception is
usually more specific anyway, and then it wins on specificity, not order.

This is worth deciding on its own merits, not only for TOML. It's the
stricter design, and it takes the ordering question off every format.

## Finding the file

Agreed: the **nearest** config file wins, searching up from the formatted
file's directory, as rustfmt does. Files don't merge implicitly. One file is
the whole config, which keeps "why is this formatted like that?" answerable
from one place. Sharing goes through an explicit `extends` (later).

Search for one **fixed name**, not any file with the extension. That makes
the search a simple lookup and leaves the extension free for presets in
their own files later.

| Format | Name | Why |
|---|---|---|
| Comline syntax | `format.idf` | Pairs with `config.idp`, a fixed name in the same family as `.ids` and `.idp`. `.idf` is used elsewhere (EnergyPlus input files, MIDI instrument definitions), but not near Comline. |
| KDL | `comline-format.kdl` | The `.kdl` extension is what gives editors highlighting, so the name carries the tool's name instead. |
| TOML | `comline-format.toml` | Same reasoning, like `rustfmt.toml`. |

Editors also choose a language by extension. With `.idf`, the language
server and the VS Code extension need to know that `.idf` uses the `.idp`
grammar with a different root and its own keys.

## Presets

Going more granular than rustfmt means hundreds of rules nobody wants to
set one by one. Presets are named bundles of them. rustfmt's option names
map onto preset **groups**:

| Group | Members | rustfmt counterpart |
|---|---|---|
| `indent` | `spaces`, `tabs` | `hard_tabs` |
| `braces` | `same_line`, `next_line` | `brace_style` |
| `fields` | `plain`, `aligned` | `struct_field_align_threshold` |
| `blank_lines` | `keep`, `collapse` | `blank_lines_upper_bound` / `_lower_bound` |
| `use` | `as_written`, `sorted` | `reorder_imports` |

So `braces = next_line` reads like a rustfmt option, but it's shorthand for
the granular rules it expands to. `comline fmt --print-config` shows that
expansion: every rule in effect, and which preset each came from.

### Rules for presets

- **One member per group.** `braces` holds one value. An option preset can't
  contradict a sibling from its own group, because only one can be named.
- **No parameters.** A value someone tunes is a plain setting (`max_width`,
  `tab_width`, `align_max_gap`), and presets read it rather than carry it.
  This keeps presets to plain names, which every format above can say.
- **Frozen per style edition.** `fields = aligned` expands to the same rules
  for as long as `style_edition` stays the same. A better expansion goes
  into the next edition, the same as any other output change.
- **Base presets are complete.** `comline` (the default) sets every rule.
  Others, like `compact`, are written as a diff against it.

### Layers

Presets add a question that specificity alone doesn't answer. Suppose
preset `fields = aligned` sets a specific rule, and the user writes a
general one that covers the same gap. Which wins?

The user's rule wins. This is CSS's cascade layers: **layer first, then
specificity, then order**. From lowest to highest:

1. the style edition's defaults
2. a file this one `extends` (all of it, its own layers in this same order)
3. presets
4. the file's own settings and granular rules
5. command-line overrides (not built)

A rule in a higher layer beats any rule in a lower one, however specific.
Inside one layer, the more specific rule wins, and two equally specific
rules that disagree are an error.
`--explain` names the layer and preset each winning rule came from.

### Later

- **User presets.** The file defines its own groups or members. Built-in
  presets would be written in the same syntax and bundled, so the format
  serves both.
- **Shared presets.** A team ships its presets through `extends` on a path,
  or through a Comline package dependency.
