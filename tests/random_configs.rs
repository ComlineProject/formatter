//! Random configs × the corpus: every config drawn ([`draw`]) reads the
//! same from `format.idf` as from `comline-format.kdl`, and formats every
//! corpus file within the invariants (`verify`), or names two rules that
//! disagree. A failure prints its seed; `RANDOM_CONFIGS_SEED=<seed>` runs
//! that config alone.

#[path = "../fuzz/src/draw.rs"]
mod draw;

use std::path::{Path, PathBuf};

use comline_formatter::config::{idf, kdl, Config, IDF_FILE, KDL_FILE};
use comline_formatter::verify::{format_checked, Violation};
use comline_formatter::{Error, Language, Settings};
use pretty_assertions::assert_eq;

/// Configs in a default run, each over the whole corpus.
const CONFIGS: u64 = 48;

#[test]
fn random_configs_format_the_corpus_within_the_invariants() {
    let (formatted, conflicts) = run(seeds(CONFIGS));
    assert!(formatted > (CONFIGS as usize) * 20, "too few configs got past their rules: {formatted}, {conflicts} conflicts");
}

/// A thousand configs. Run with `cargo test --release -- --ignored`.
#[test]
#[ignore]
fn a_thousand_random_configs_format_the_corpus_within_the_invariants() {
    run(seeds(1000));
}

fn seeds(n: u64) -> Vec<u64> {
    match std::env::var("RANDOM_CONFIGS_SEED") {
        Ok(seed) => vec![seed.parse().expect("RANDOM_CONFIGS_SEED is a number")],
        Err(_) => (0..n).collect(),
    }
}

/// Format the corpus with the config of each seed; how many files were
/// formatted, and how many refused for rules that disagree.
fn run(seeds: Vec<u64>) -> (usize, usize) {
    let corpus = corpus();
    let (mut formatted, mut conflicts) = (0, 0);
    for seed in seeds {
        let drawn = draw::draw(&bytes(seed));
        let (idf_text, kdl_text) = (drawn.idf(), drawn.kdl());
        let from_idf = resolve(IDF_FILE, &idf_text, idf::entries);
        let from_kdl = resolve(KDL_FILE, &kdl_text, kdl::entries);
        let context = format!("seed {seed}:\n{idf_text}\n{kdl_text}");
        assert_eq!(from_idf.describe(), from_kdl.describe(), "{context}");
        assert_eq!(without_origins(from_idf.settings()), without_origins(from_kdl.settings()), "{context}");

        let settings = from_idf.settings();
        for (path, language, source) in &corpus {
            match format_checked(source, *language, &settings) {
                Ok(_) => formatted += 1,
                Err(Violation::Input(Error::Rules(_))) => conflicts += 1,
                Err(violation) => panic!("{}, {context}\n{violation:#?}", path.display()),
            }
        }
    }
    (formatted, conflicts)
}

/// The config `text` resolves to, read as `name`.
fn resolve(
    name: &str,
    text: &str,
    entries: impl Fn(&Path, &str) -> Result<Vec<comline_formatter::config::Entry>, comline_formatter::config::ConfigError>,
) -> Config {
    let path = Path::new(name);
    let read = entries(path, text).and_then(|entries| Config::resolve(path, text, &entries, None));
    read.unwrap_or_else(|e| panic!("a drawn config doesn't read:\n{text}\n{e}"))
}

/// Rules name where they were written, which the two files lay out
/// differently.
fn without_origins(mut settings: Settings) -> Settings {
    for rule in &mut settings.rules {
        rule.origin.clear();
    }
    settings
}

/// [`draw::BYTES`] bytes from `seed` (splitmix64).
fn bytes(seed: u64) -> Vec<u8> {
    let mut state = seed;
    let mut out = vec![];
    while out.len() < draw::BYTES {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        out.extend_from_slice(&(z ^ (z >> 31)).to_le_bytes());
    }
    out.truncate(draw::BYTES);
    out
}

fn corpus() -> Vec<(PathBuf, Language, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let language = Language::from_path(&path).unwrap();
            let source = std::fs::read_to_string(&path).unwrap();
            (path, language, source)
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}
