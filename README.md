# Comline Formatter

Formats Comline schemas (`.ids`) and package configs (`.idp`).

Early work: schemas (`.ids`) and package configs (`.idp`) each get a
default style. A config file (`format.idf` or `comline-format.kdl`, the
nearest one up from the formatted file) sets indentation, width, blank
lines, line endings and empty blocks; granular rules are next.

- [docs/design.md](docs/design.md): how it works, what can be configured,
  rule priority, style editions
- [docs/config.md](docs/config.md): the config file, format candidates, presets
- [docs/plan.md](docs/plan.md): milestones and open questions

```sh
cargo test
cargo run --example fmt -- path/to/file.ids    # the file formatted, checked
cargo run --example fmt -- --print-config path/to/file.ids   # its config, and where each value came from
cargo run --example dump -- path/to/file.ids   # tokens and the trivia between them
```

`tests/corpus/` holds real `.ids`/`.idp` files copied from core, the CLI
and the VS Code extension. Each file's name says where it came from.

To build against a local `core` checkout, uncomment the `[patch]` at the
end of `Cargo.toml`.

## License

GPL-3.0-only, like the rest of the Comline toolchain.
