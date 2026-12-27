# MAYA

MAYA is a small language experiment powered by a dependency-free Rust
interpreter. The first milestone uses readable English keywords with
C/Java-style punctuation and blocks.

## Run

Install the Rust toolchain, then run a source file with:

```text
cargo run -- examples/hello.maya
```

Run the tests with `cargo test`.

## First syntax

```text
let count = 0;
while (count < 3) {
    print(count);
    count = count + 1;
}
```

The initial version supports integer and boolean values, variables, arithmetic,
comparisons, `print(...)`, and `while (...) { ... }` blocks. Simple statements
end with a semicolon; spaces and line breaks between tokens are flexible.
`let` binds or rebinds a variable, and assignment updates an existing variable.
Comments can start with `#` or `//`.

Language programs currently have no file, network, process, or native-code
access. Execution is limited to 100,000 statements to stop endless loops.
This prototype is not a security guarantee and does not provide Rust's
compile-time guarantees or native-code performance; those require separate
design work.

Hindi/Devanagari keywords, additional control flow (including `for` and
`do-while`), a native compiler, and GUI APIs are not implemented yet. A future
GUI layer could expose Swing-style APIs; Swing itself is built on AWT, even if
the language chooses not to expose AWT APIs directly.
