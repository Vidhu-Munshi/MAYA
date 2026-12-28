use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process;

use maya::{compile_source, run_file_with_config, run_source, run_vm, RuntimeConfig};

fn main() {
    let mut args = env::args();
    let program = args.next().unwrap_or_else(|| "maya".to_string());
    let mut config = RuntimeConfig::default();
    let mut mode = "run";
    let mut path = None;
    for arg in args {
        match arg.as_str() {
            "--unrestricted" => config = RuntimeConfig::unrestricted(),
            "--allow-interop" => config.allow_interop = true,
            "--bytecode" => mode = "bytecode",
            "--vm" => mode = "vm",
            _ if path.is_none() => path = Some(arg),
            _ => {
                eprintln!("usage: {program} [--unrestricted] [--allow-interop] [--bytecode|--vm] [source-file]");
                process::exit(2);
            }
        }
    }

    let Some(path) = path else {
        let stdin = io::stdin();
        let mut stdout = io::stdout();
        let mut lines = stdin.lock().lines();
        loop {
            print!("maya> ");
            let _ = stdout.flush();
            let Some(Ok(line)) = lines.next() else {
                break;
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if matches!(trimmed, "exit" | "quit") {
                break;
            }
            match run_source(trimmed, &config) {
                Ok(output) => print!("{output}"),
                Err(error) => eprintln!("{error}"),
            }
        }
        return;
    };

    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("cannot read '{path}': {error}");
            process::exit(1);
        }
    };
    let result = match mode {
        "bytecode" => compile_source(&source).map(|chunk| chunk.disassemble()),
        "vm" => run_vm(&source, &config),
        _ => run_file_with_config(Path::new(&path), &source, &config),
    };
    match result {
        Ok(output) => print!("{output}"),
        Err(error) => {
            eprintln!("{error}");
            process::exit(1);
        }
    }
}
