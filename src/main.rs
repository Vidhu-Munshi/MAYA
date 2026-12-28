use std::env;
use std::fs;
use std::path::Path;
use std::process;

use maya::run_file;

fn main() {
    let mut args = env::args();
    let program = args.next().unwrap_or_else(|| "maya".to_string());
    let Some(path) = args.next() else {
        eprintln!("usage: {program} <source-file>");
        process::exit(2);
    };
    if args.next().is_some() {
        eprintln!("usage: {program} <source-file>");
        process::exit(2);
    }

    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("cannot read '{path}': {error}");
            process::exit(1);
        }
    };
    match run_file(Path::new(&path), &source) {
        Ok(output) => print!("{output}"),
        Err(error) => {
            eprintln!("{error}");
            process::exit(1);
        }
    }
}
