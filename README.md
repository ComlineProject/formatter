# Comline Formatter

Formats Comline schemas (`.ids`) and package configs (`.idp`).

Early work: schemas (`.ids`) get the default style. Package configs
(`.idp`) still get a baseline layout that keeps the author's line breaks
and normalises indentation, spacing, blank lines and line ends; their own
style is next.

- [docs/design.md](docs/design.md): how it works, what can be configured,
  rule priority, style editions
- [docs/config.md](docs/config.md): the config file, format candidates, presets
- [docs/plan.md](docs/plan.md): milestones and open questions

```sh
cargo test
cargo run --example fmt -- path/to/file.ids    # the file formatted, checked
cargo run --example dump -- path/to/file.ids   # tokens and the trivia between them
```

`tests/corpus/` holds real `.ids`/`.idp` files copied from core, the CLI
and the VS Code extension. Each file's name says where it came from.

To build against a local `core` checkout, uncomment the `[patch]` at the
end of `Cargo.toml`.

## License

GPL-3.0-only, like the rest of the Comline toolchain.
