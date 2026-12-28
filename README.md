# MAYA

A small experimental programming language written in dependency-free Rust for **learning programming in English and Hindi/Sanskrit**.

Rust में बनी एक छोटी, zero-dependency प्रयोगात्मक प्रोग्रामिंग भाषा — **English और हिंदी/संस्कृत में प्रोग्रामिंग सीखने के लिए**।

- **License:** MIT ([LICENSE](LICENSE))
- **MSRV:** Rust `1.82+`
- **Full Reference / पूरा संदर्भ:** [LANGUAGE.md](LANGUAGE.md)
- **VS Code extension / VS Code एक्सटेंशन:** [editors/vscode-maya](editors/vscode-maya)
- **Browser Playground (WASM):** [playground](playground) ([build guide](playground/README.md))

---

## Quick Start / शुरुआत करें

```bash
# Run an English example / English उदाहरण चलाएँ
cargo run -- examples/example_english/hello.maya

# Run a Hindi example / हिंदी उदाहरण चलाएँ
cargo run -- examples/explain_hindi/हेलो.maya

# Start the persistent multi-line REPL / REPL शुरू करें
cargo run

# Flags / फ़्लैग
cargo run -- --help
cargo run -- --version
cargo run -- --vm file.maya              # Bytecode VM (no imports or classes yet)
cargo run -- --bytecode file.maya        # Print compiled bytecode
cargo run -- --allow-interop file.maya   # Enable python, java, gui, env
cargo run -- --unrestricted file.maya    # Disable limits & allow interop

# Run tests / टेस्ट चलाएँ
cargo test
```

## Example / उदाहरण

English:
```maya
def sum_to(int n): int {
    if (n <= 0) { return 0; }
    return n + sum_to(n - 1);
}

items = [1, 2, 3];
items[0] = 5;
print("Sum:", sum_to(100), "Len:", len(items));
```

हिंदी / संस्कृत:
```maya
परिवर्त्य मान = १० + २०।
दर्शय("योग:", मान, "लंबाई:", लंबाई("नमस्ते"))।
```

## What Works / क्या चलता है

- **Core syntax:** `int`, `float` (scientific notation), `bool`, `string` (`+`, `==`, `!=`, `<`, `<=`, `>`, `>=`), `null` (`शून्यम्`), `list` (`x[0]`, `x[0] = 5`, `x[1][0] = 9`), `dict` (`{"key": val}`, `d["key"]`, `d["key"] = val`), `+=`, `-=`, `/* block comments */`, bare `return;`, functions without return (`null`), built-ins (`len()`/`लंबाई()`, `append()`/`जोड़ो()`, `x.append()`, `range()`/`सीमा()`, `split()`/`बाँटो()`, `to_str()`/`पाठ_बनाओ()`, `to_int()`/`पूर्णांक_बनाओ()`, `to_float()`/`दशमलव_बनाओ()`, `input()`/`निवेश()`), arithmetic (`+ - * / %`), short-circuit `&& || !`, `if`/`else`, `while`, `do-while`/`करो-यावत्`, C-style `for`, `for (x in list)`/`प्रत्येक (x में list)`, `try`/`catch`/`throw` (`प्रयास`/`पकड़`/`फेंक`), `break`, `continue`, lexical scopes, functions (`name: type` and `type name`, optional `: return_type`).
- **Hindi/Sanskrit support:** Devanagari keywords (`यदि`, `अन्यथा`, `यावत्`, `प्रत्येक`, `फलनम्`, `प्रत्यर्पय`, `दर्शय`, `परिवर्त्य`, `आयातय`, `जैसे`), Devanagari digits (`०`–`९`), `।` / `॥` terminators, UTF-8 BOM stripping, ZWJ/ZWNJ in identifiers, nukta normalization (`ड़`, `ढ़`, etc.), bilingual Hindi error translations for Devanagari source files.
- **Debugging:** line numbers on runtime errors (`line N: <error>`), stdout preserved before errors, persistent multi-line REPL, `--help`, `--version`.
- **Additional experimental modules:** OOP (`class`, `extends`, `implements`, `interface`, `private`, `public`, `super`, shared object references, nested `a.b.c = 5`, chained `this.p.method()`), `thread.parallel`, a small native numerical/ML subset (`math`, `numpy`-inspired array ops, 4 basic estimators, `nn`), and sandboxed `python`/`java`/`gui`/`env` bridges (blocked by default unless `--allow-interop` is passed).
- **Known limits:** `--vm` does not support imports, classes, dicts, `for-in`, `try`/`catch`, or `do-while` yet. `examples/example_english/` and `examples/explain_hindi/` hold the English and Hindi examples.

## Honest Scope / स्पष्ट दायरा

The built-in `numpy`/`sklearn`-named modules are small, standalone educational implementations — **not** full NumPy or scikit-learn compatibility. Default execution is bounded by configurable step, call-depth (`256`), module, and thread limits (`RuntimeConfig`).
