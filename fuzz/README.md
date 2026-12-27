# Fuzzing the formatter

[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) targets, run by CI
(`.github/workflows/fuzz.yml`): a minute each on a pull request that touches
the formatter, ten minutes each on every core on a push to `master` that does,
and nightly, with an issue opened on a failure. The push's results are
published to the `reports` branch, for the
[Observatory](https://comlineproject.github.io/observatory/). This crate is
outside the formatter's build and needs nightly.

| Target | Input | What it checks |
|---|---|---|
| `format` | A language byte, [`draw::BYTES`](src/draw.rs) bytes of config, then the file | The file formatted with the config drawn from those bytes holds to every invariant (`verify`: it parses, has the same tokens and comments, and formatting it again changes nothing), and nothing panics. A file that doesn't parse, or rules that disagree, is refused. |
| `config` | A format byte (`format.idf` or `comline-format.kdl`), then the file | Reading it never panics. An error points inside the file, on character boundaries, at the line and column it names. A config that reads formats a small schema without panicking. |

The seeds (`seed-corpus.sh`, not committed) are the formatter's corpus
(`tests/corpus`: std, core's fixtures and examples, the CLI's and the
editor's projects) with the default config and with every byte of config set,
and the configs in `seeds/config`. `format.dict` is core's `.ids` and `.idp`
tokens; `config.dict` the config files' keys, values and selectors.

The same drawn configs run without nightly in `tests/random_configs.rs`,
which includes `src/draw.rs`: 48 configs over the whole corpus in every test
run, and a thousand with `cargo test --release -- --ignored`.

## Reproducing a finding

CI uploads the input that failed. To run it:

```sh
cargo +nightly fuzz run --fuzz-dir fuzz format path/to/crash-…
```
