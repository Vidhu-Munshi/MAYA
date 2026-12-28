use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process;

use maya::{
    compile_source, run_file_with_output, run_vm_with_output, translate_error_hi, ReplSession,
    RuntimeConfig,
};

fn source_uses_hindi(source: &str) -> bool {
    source
        .chars()
        .any(|c| ('\u{0900}'..='\u{097F}').contains(&c))
}

fn print_error(error: &str, hindi: bool) {
    if hindi {
        eprintln!("{error}\n{}", translate_error_hi(error));
    } else {
        eprintln!("{error}");
    }
}

fn print_help(program: &str) {
    println!(
        "MAYA {} — English & Hindi/Sanskrit programming language\n\n\
USAGE:\n  {program} [FLAGS] [source-file]\n\n\
FLAGS:\n  \
  -h, --help          Show this help message / यह सहायता संदेश दिखाएँ\n  \
  -V, --version       Show version / संस्करण दिखाएँ\n  \
  --allow-interop     Allow python, java, gui, and env / बाहरी मॉड्यूल की अनुमति दें\n  \
  --unrestricted      Disable step/module limits and allow interop / सभी सीमाएँ हटाएँ\n  \
  --bytecode          Print compiled bytecode / संकलित बाइटकोड दिखाएँ\n  \
  --vm                Run on the bytecode stack VM / स्टैक VM पर चलाएँ\n\n\
No source-file starts the interactive REPL (multi-line supported; type 'exit' or 'निर्गम').",
        env!("CARGO_PKG_VERSION")
    );
}

fn brace_depth(source: &str) -> i32 {
    let mut depth = 0;
    for line in source.lines() {
        let mut chars = line.chars().peekable();
        let mut in_string = false;
        while let Some(ch) = chars.next() {
            if in_string {
                if ch == '\\' {
                    chars.next();
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            if ch == '#' || (ch == '/' && chars.peek() == Some(&'/')) {
                break;
            }
            match ch {
                '"' => in_string = true,
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
    }
    depth
}

fn main() {
    let mut args = env::args();
    let program = args.next().unwrap_or_else(|| "maya".to_string());
    let mut config = RuntimeConfig::default();
    let mut mode = "run";
    let mut path = None;
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help(&program);
                return;
            }
            "-V" | "--version" => {
                println!("maya {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--unrestricted" => config = RuntimeConfig::unrestricted(),
            "--allow-interop" => config.allow_interop = true,
            "--bytecode" => mode = "bytecode",
            "--vm" => mode = "vm",
            _ if path.is_none() => path = Some(arg),
            _ => {
                eprintln!(
                    "usage: {program} [--help] [--version] [--unrestricted] [--allow-interop] [--bytecode|--vm] [source-file]"
                );
                process::exit(2);
            }
        }
    }

    let Some(path) = path else {
        let mut session = ReplSession::new(config);
        let stdin = io::stdin();
        let mut stdout = io::stdout();
        let mut lines = stdin.lock().lines();
        let mut buffer = String::new();
        loop {
            if buffer.is_empty() {
                print!("maya> ");
            } else {
                print!("...   ");
            }
            let _ = stdout.flush();
            let Some(Ok(line)) = lines.next() else {
                break;
            };
            let trimmed = line.trim();
            if buffer.is_empty() {
                if trimmed.is_empty() {
                    continue;
                }
                if matches!(trimmed, "exit" | "quit" | "निर्गम" | "बाहर") {
                    break;
                }
            }
            buffer.push_str(&line);
            buffer.push('\n');
            if brace_depth(&buffer) > 0 {
                continue;
            }
            let (output, result) = session.eval(&buffer);
            print!("{output}");
            if let Err(error) = result {
                print_error(&error, source_uses_hindi(&buffer));
            }
            buffer.clear();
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
    let (output, result) = match mode {
        "bytecode" => match compile_source(&source) {
            Ok(chunk) => (chunk.disassemble(), Ok(())),
            Err(error) => (String::new(), Err(error)),
        },
        "vm" => run_vm_with_output(&source, &config),
        _ => run_file_with_output(Path::new(&path), &source, &config),
    };
    print!("{output}");
    if let Err(error) = result {
        print_error(&error, source_uses_hindi(&source));
        process::exit(1);
    }
}
