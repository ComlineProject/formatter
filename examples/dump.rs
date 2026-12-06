//! Print a file's tokens and the trivia between them:
//! `cargo run --example dump -- path/to/file.ids`.

use comline_formatter::{tokens, Language};

fn main() {
    let path = std::env::args().nth(1).expect("usage: dump <file.ids|file.idp>");
    let path = std::path::Path::new(&path);
    let language = Language::from_path(path).expect("a .ids or .idp file");
    let source = std::fs::read_to_string(path).expect("the file reads");

    let tokens = match tokens::lex(&source, language) {
        Ok(tokens) => tokens,
        Err(error) => {
            eprintln!("{error:?}");
            std::process::exit(1);
        }
    };
    for (gap, token) in tokens.gaps.iter().zip(&tokens.tokens) {
        for trivia in gap {
            println!("    {trivia:?} {:?}", tokens.text(trivia.range()));
        }
        let parent = token.path.last().map_or("", |a| a.kind);
        println!("{:<24} {:<28} {:?}", token.kind, parent, tokens.text(&token.range));
    }
    for trivia in tokens.gaps.last().into_iter().flatten() {
        println!("    {trivia:?} {:?}", tokens.text(trivia.range()));
    }
}
