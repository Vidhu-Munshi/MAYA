# MAYA Language Reference (English + हिंदी)

Dependency-free Rust interpreter & bytecode VM for learning programming in **English and Hindi/Sanskrit**.  
**MSRV:** Rust `1.82+` · **License:** MIT

---

## 1. CLI Flags / कमांड-लाइन फ़्लैग

| Command | Meaning / अर्थ |
|---|---|
| `maya file.maya` | Run file in default sandbox mode / डिफ़ॉल्ट sandbox मोड में चलाएँ |
| `maya` | Persistent multi-line REPL (`exit`, `quit`, `निर्गम`, `बाहर`) |
| `maya --vm file.maya` | Run on bytecode stack VM (iterative calls, depth `10,000`) |
| `maya --bytecode file.maya` | Disassemble compiled bytecode |
| `maya --allow-interop file.maya` | Enable `io`, `env`, `python`, `java`, `gui` |
| `maya --unrestricted file.maya` | Disable step/module limits and enable interop |
| `maya --help` / `maya --version` | Show help or version |

## 2. Comments, Literals & Identifiers / टिप्पणियाँ और मान

- **Comments:** `# line`, `// line`, `/* multi-line block */`
- **Terminators:** `;`, `।` (danda), `॥` (double danda)
- **Numbers:** `i64` integers, finite `f64` floats, scientific notation (`1e-2`, `2.5E2`), Devanagari digits (`०`–`९`)
- **Booleans / Null:** `true`/`सत्य`, `false`/`असत्य`, `null`/`शून्यम्`
- **Collections:** lists `[1, 2, 3]` (`x[0]`, `x[0] = 5`, `x[1][0] = 9`), dicts `{"k": "v"}` (`d["k"]`, `d["k"] = 2`)
- **Strings:** `"hello"` with `\n`, `\t`, `\"`, `\\`, concat (`+`), comparisons (`== != < <= > >=`)
- **Unicode:** UTF-8 BOM ignored; ZWJ/ZWNJ allowed inside identifiers; nukta forms (`ड़`, `ढ़`, etc.) normalized.

## 3. Keywords / कीवर्ड

| English | Hindi / Sanskrit | Role |
|---|---|---|
| `let` | `परिवर्त्य` | Declare variable (optional; plain assignment also works) |
| `print` | `दर्शय`, `छापय` | Print values (`दर्शय`/`छापय` print `सत्य`/`असत्य` for bools) |
| `if` / `else` | `यदि` / `अन्यथा` | Branching |
| `while` / `do` | `यावत्` / `करो` | Loops (`do { ... } while (cond);`) |
| `for` / `in` | `प्रत्येक` / `में` | C-style `for (i=0; i<n; i=i+1)` and `for (x in list)` |
| `break` / `continue` | `विरम` / `प्रवर्तय` | Loop control |
| `def` / `return` | `फलनम्` (`फलन`) / `प्रत्यर्पय` (`वापस`) | Functions (`return;` or falling off returns `null`) |
| `try` / `catch` / `throw` | `प्रयास` / `पकड़` / `फेंक` | Error handling |
| `&&` / `||` / `!` | `और` / `या` / `नहीं` | Short-circuit boolean logic |
| `import` / `from` / `as` | `आयातय` / `से` / `जैसे` | Imports |
| `class` / `extends` | `वर्ग` / `विस्तार` | Classes & inheritance |
| `interface` / `implements` | `अंतरापृष्ठ` / `कार्यान्वयन` | Interfaces |
| `private` / `public` | `निजी` / `सार्वजनिक` | Access control (fields & methods) |
| `new` / `this` / `super` | `नव` / `स्व` / `पितृ` | Objects, constructor `init` / `आरंभ` |

## 4. Built-in Functions / अंतर्निर्मित फलन

| English | Hindi | Usage |
|---|---|---|
| `len(x)` | `लंबाई(x)` | Length of string, list, or dict |
| `append(list, v)` | `जोड़ो(list, v)` | Returns new list with `v` appended (also `list.append(v)`) |
| `range(end)` / `(start, end, step)` | `सीमा(...)` | Integer list (max `100,000` items) |
| `split(text, sep)` | `बाँटो(text, sep)` | Split string into list |
| `to_str(x)` / `to_int(x)` / `to_float(x)` | `पाठ_बनाओ` / `पूर्णांक_बनाओ` / `दशमलव_बनाओ` | Type conversions |
| `input([prompt])` | `निवेश([prompt])` | Read one line from stdin |

## 5. Built-in Modules / अंतर्निर्मित मॉड्यूल

| Module | Hindi Alias | Access | Functions |
|---|---|---|---|
| `math` | `गणित` | Default | `abs`, `min`, `max`, `sqrt`/`वर्गमूल`, `pow`/`घात`, `floor`/`तल`, `random`/`यादृच्छिक` |
| `time` | `समय` | Default | `now_ms`/`समय_मिसे`, `now_secs`/`समय_सेकंड`, `sleep_ms` (max 5000ms) |
| `thread` | `धागा` | Default | `parallel(["fn_a", "fn_b"])` (shared step limit, max 16 threads, depth 4) |
| `nn` | `तंत्रिका` | Default | `sigmoid`, `relu`, `tanh`, `dense`, `mlp_predict`, `train_perceptron` |
| `numpy` / `ml` / `sklearn.*` | `संख्याजाल` / `यंत्रशिक्षण.*` | Default | Educational subset (not full NumPy/scikit-learn) |
| `io` | `फ़ाइल` | `--allow-interop` | `read`/`पढ़ो`, `write`/`लिखो`, `exists`/`मौजूद` |
| `env` | `पर्यावरण` | `--allow-interop` | `get`, `set`, `exists` |
| `python` / `java` / `gui` | `पायथन` / `जावा` / `दृश्य` | `--allow-interop` | Subprocess bridges & basic OS dialogs/windows |

## 6. Limits / सीमाएँ

| Limit | Default | `--unrestricted` / `--vm` |
|---|---|---|
| Steps (`max_steps`) | `100,000` | `usize::MAX` (`--unrestricted`) |
| Call depth | `256` (AST) / `10,000` (`--vm`) | `1,024` (AST `--unrestricted`) |
| Parse nesting depth | `64` | `64` |
| Local module imports | `256` | `usize::MAX` (`--unrestricted`) |
| `thread.parallel` | `16` threads, depth `4` | `64` threads, depth `8` |
| `--vm` unsupported | `import`, `class`, `dict`, `for-in`, `try`/`catch`, `do-while` | Use default interpreter |
