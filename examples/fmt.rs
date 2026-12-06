//! Format a file with the config file found for it, checked against the
//! invariants: `cargo run --example fmt -- path/to/file.ids`. With
//! `--print-config`, print the configuration and where each value came from
//! instead; with `--explain`, each place a rule or an option gave way.

use comline_formatter::verify::format_checked;
use comline_formatter::{config, Language};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let print_config = args.iter().any(|a| a == "--print-config");
    let explain = args.iter().any(|a| a == "--explain");
    let path = args.iter().find(|a| !a.starts_with("--")).expect("usage: fmt [--print-config | --explain] <file.ids|file.idp>");
    let path = std::path::Path::new(path);
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));

    let config = config::for_dir(dir).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });
    if print_config {
        match config::find(dir) {
            Ok(Some(file)) => println!("// {}", file.display()),
            _ => println!("// no config file: the defaults"),
        }
        print!("{}", config.describe());
        return;
    }

    let language = Language::from_path(path).expect("a .ids or .idp file");
    let source = std::fs::read_to_string(path).expect("the file reads");
    if explain {
        match comline_formatter::explain(&source, language, &config.settings()) {
            Ok(explanations) => {
                for e in explanations {
                    let (line, column) = comline_formatter::line_column(&source, e.at);
                    println!("{}:{line}:{column}: {}", path.display(), e.message);
                }
            }
            Err(error) => eprintln!("{error}"),
        }
        return;
    }
    match format_checked(&source, language, &config.settings()) {
        Ok(formatted) => print!("{formatted}"),
        Err(violation) => {
            eprintln!("{violation:#?}");
            std::process::exit(1);
        }
    }
}
