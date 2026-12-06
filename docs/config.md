# Configuration file

A sketch for comparing options; nothing here is built yet. The decision is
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
5. **Granular rules**, **in order**: a selector naming where a rule applies
   (`struct.name`, `annotation.eq`) plus what it sets. Order matters,
   because between two equally specific rules the later one wins.

Point 5 decides a lot. A format whose maps are formally unordered can only
hold ordered rules as a list of records.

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

**Recommendation: Comline's own syntax**, with KDL as the fallback if the
`.idp` grammar can't be stretched cleanly. The deciding factor is that the
language server and playground support come for free. Every other option
starts with no editor support at all.

## Finding the file

The **nearest** config file wins, searching up from the formatted file's
directory, as rustfmt does. Files don't merge implicitly: one file is the
whole config, which keeps "why is this formatted like that?" answerable from
one place. Sharing goes through an explicit `extends` (later).

The file name depends on the format. It also must not be mistaken for a
package config by the tools that look for `config.idp`.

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
2. the base preset
3. option presets, in the order the file names them
4. the file's granular rules
5. command-line overrides

A rule in a higher layer beats any rule in a lower one, however specific.
Inside one layer, the more specific rule wins, and then the later one.
`--explain` names the layer and preset each winning rule came from.

### Later

- **User presets.** The file defines its own groups or members. Built-in
  presets would be written in the same syntax and bundled, so the format
  serves both.
- **Shared presets.** A team ships its presets through `extends` on a path,
  or through a Comline package dependency.
