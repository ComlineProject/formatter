# Design

How the formatter works, what it lets a user configure, and what it never
will. For what's built and what's next, see [plan.md](plan.md).

## Pipeline

```
source ──parse──▶ tree-sitter tree ──lex──▶ tokens + gaps ──build──▶ layout document ──print──▶ output
                  (core's grammars)        (lossless)                (per node kind,           (width, indent,
                                                                     asks the style rules)       newlines)
```

1. **Parse** with core's own grammars (`comline_core::schema::idl::grammar`
   for `.ids`, `comline_core::package::config::idl::grammar` for `.idp`), so
   the formatter never disagrees with the compiler about what a file says. A
   file with a syntax error is refused, never formatted around.
2. **Lex** the raw tree into tokens and the gaps between them
   ([`tokens.rs`](../src/tokens.rs)). Core's typed AST is no use here: it
   drops the `extras`, and comments are extras. Every byte lands in a token
   or a gap, which the tests check over the corpus.
   - Trivia is placed **by position, not by tree parent**. Tree-sitter hoists
     an extra to whichever node was open when it was lexed, so a comment
     trailing a `use` line sits beside the declaration, not inside it.
   - Docstrings are different in the two grammars. In `.ids`, `///` lines are
     real tokens (`DocLine`) and `//!` is a comment. In `.idp`, both are
     comments.
3. **Build** a layout document (Wadler/Prettier style: `text`, `line`,
   `softline`, `hardline`, `indent`, `group`). There are no per-construct
   builders. The tree marks each token: whether it starts an item, ends a
   line prefix, or opens or closes a block or a group. Then every gap between
   two tokens asks the style's rules what goes there, from those marks and
   the two tokens. That rule table is what the config will expose.
   Comments in a gap are attached: a comment on the same line as the token
   before it trails that token, and any other comment leads the next one.
   They keep their line whatever the rule said, and a line comment always
   ends its line. Tokens are written exactly as they are. Only `///` lines
   and comments lose the trailing whitespace at a line end.
4. **Print** it, choosing where groups break for the configured width.

## What can be configured

Anything the formatter decides can be configurable. The levels, from cheap
to expensive:

| Level | Examples | Cost |
|---|---|---|
| Printing | tabs or spaces, tab width, max width, LF/CRLF, final newline | Trivial: printer settings only |
| Spacing | spaces between any two tokens: `struct␣␣␣User`, `name :u8`, `{` on its own line | A rule table keyed by where the gap is; the default style is one such table |
| Layout | brace style, aligned field colons, trailing commas, collapsing empty blocks, blank lines kept between items | Each one is a choice in the builder, and choices interact |
| Rewriting | sorting `use` lines | Only where order is provably meaningless |

Field and variant order is **semantic** (wire layout, frozen units, encoding
facts), so the formatter never reorders declarations, fields, variants or
arguments.

Rules name gaps by **roles** (`struct.keyword`, `struct.name`,
`field.colon`), not by the grammar's generated node kinds (`Struct__struct`,
`Identifier_text`). The formatter maps one onto the other. That way a
grammar refactor doesn't break every user's config.

## What can't be configured, ever

- **Space inside one token.** `std::validators::MinChars` is a single lexical
  token, and so are a string or f-string literal and a docstring line. The
  formatter doesn't change their insides. Docstring reflow, if it ever
  exists, is opt-in and leaves indented and fenced blocks alone, because doc
  comments hold code examples.
- **Contradictory rules all at once.** "Align field colons", "max width 80"
  and a 90-column type have no solution. Rules have a priority order (below),
  and the lower rule gives way.
- **Exact width with tabs or wide characters.** Width with tab indentation
  assumes `tab_width`. Width of non-ASCII text uses Unicode display width,
  which fonts and terminals don't all agree on.
- **Intent the tree doesn't hold.** "These fields belong together" can only
  be kept as the blank lines the author wrote, capped.
- **Anything that changes meaning, drops a comment, or doesn't settle.**
  These are invariants, not options (below).

## Invariants

These are checked, not just intended. With them in place, options can be
fine-grained without fear: any combination that breaks one is caught.

1. **Same tokens.** Re-lexing the output gives the same tokens (kind, text,
   tree path) in the same order as the input. Only gaps change. This is
   stricter than comparing ASTs, and it also catches whitespace that a
   token's lexing depends on: `max 3` must not become `max3`.
2. **Same comments.** The output's comments are the input's, in the same
   order, with the same text, except that a line comment's trailing
   whitespace may go.
3. **Idempotent.** `format(format(x)) == format(x)`.
4. **Parses.** The output has no syntax error.

The test suite checks all four over the corpus. A later fuzz target checks
them over random configs crossed with the corpus. That's the answer to the
option-combination explosion that keeps rustfmt's option list short.

## Rule priority

Rules collide in two different ways, and each needs its own mechanism.

**Two rules set the same thing in the same gap**, for example a general
"one space after `:`" and a specific "no space after `:` in annotations".
The higher layer wins (edition defaults, base preset, option presets, the
config's own rules, the command line; see
[config.md](config.md#layers)). Inside one layer, the more specific
selector wins. Two equally specific rules that disagree are an error naming
both, so a rule means the same wherever it's written. This is CSS's
cascade without its "later wins", and it is predictable.

**Rules about different things can't all hold**, for example alignment
against max width. These rules sit in tiers. A lower tier gives way to a
higher one, never the reverse:

| Tier | What | Configurable? |
|---|---|---|
| 0. Invariants | same tokens, same comments, idempotent, parses | No: breaking one is a bug |
| 1. Forced by the text | a line comment ends its line, a token is never split | No |
| 2. Width | `max_width`, exceeded only when nothing is left to break | The value, not the tier |
| 3. Structure | break or keep flat, brace placement, one item per line | Yes |
| 4. Cosmetics | alignment, extra spacing | Yes |

Inside the builder, each choice point is an ordered list of layouts built
from the config: the configured one first, then the fallbacks. For example:
aligned and flat, then aligned and broken, then broken without alignment.
The printer takes the first layout that satisfies every higher tier.

What this costs:
- **A rule can silently not apply.** The fix is `--explain`, which reports
  each place a configured rule gave way and to what: "field colons not
  aligned at line 40: would exceed max_width (tier 2)".
- **Fallbacks must not depend on the input's layout**, or idempotence
  breaks. A choice may read the original gap only when the output gap reads
  back the same way. "Keep the author's blank lines, at most 2" qualifies:
  its output keeps the same blank lines it read.
- **Users can't reorder the tiers**, at least at first. Letting alignment
  outrank width is a feature that would need its own idempotence proof.

## Style editions

Formatting output is versioned by a **style edition**, separate from the
language edition (`Edition` in core, `specification_version` in
`config.idp`). It defaults to the package's language edition, the way
rustfmt's `style_edition` follows the Rust edition, and can be set
explicitly.

The rule for changes:
- **A bug that breaks an invariant** (changed meaning, lost comment, no
  fixed point) is fixed in every style edition. Wrong output is never kept
  stable.
- **A change to correct-but-different output** goes only into the next style
  edition. That covers a new default, a better line-breaking heuristic, and
  a fix for something merely ugly. Upgrading the formatter then never
  reformats a repository or fails a `--check` in CI by itself.

The cost: every supported style edition's behaviour stays in the code. Keep
edition differences few, as differences in the default rule table where
possible. Avoid `if edition >= S2` branches scattered through builders.
