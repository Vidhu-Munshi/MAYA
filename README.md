# MAYA

MAYA is a small language experiment powered by a dependency-free Rust
interpreter. The first milestone uses readable English keywords with
C/Java-style punctuation and blocks.

## Run

Install the Rust toolchain, then run a source file with:

```text
cargo run -- examples/hello.maya
```

In VS Code, the workspace Code Runner setting also maps `.maya` files to the
MAYA interpreter. Open the project folder, then use **Run Code** on a `.maya`
file. This requires the Code Runner extension and Cargo on `PATH`.

Try the built-in and project-local imports with:

```text
cargo run -- examples/modules.maya
```

Try the native regression compatibility example with:

```text
cargo run -- examples/ml_linear_regression.maya
```

Try a model with multiple input features with:

```text
cargo run -- examples/ml_multi_feature.maya
```

Store a function result in a variable before printing it with:

```text
cargo run -- examples/variables.maya
```

Run the tests with `cargo test`.

## Source layout

The Rust implementation is split by responsibility:

- `src/lexer.rs` tokenizes MAYA source and recognizes keywords.
- `src/parser.rs` defines the syntax tree and parses statements and expressions.
- `src/value.rs` holds runtime values, models, and scoped variables.
- `src/runtime.rs` executes programs, functions, and control flow.
- `src/native.rs` implements built-in math, numerical, and ML operations.
- `src/lib.rs` connects parsing, imports, and execution; `src/main.rs` is the
  command-line entry point.
- `src/tests.rs` contains interpreter behavior tests.

## First syntax

```text
count = 0;
while (count < 3) {
    print(count);
    count = count + 1;
}

for (i = 0; i < 5; i = i + 1) {
    if (i == 3) {
        break;
    }
    print(i);
}
```

The initial version supports integers, floats, booleans, numeric lists,
variables, arithmetic, comparisons, `print(...)`, `if`/`else`, `while`,
C-style `for (initializer; condition; update)`, `break`, `continue`, and
functions with typed parameters. Simple statements end with a semicolon;
braces define blocks, so indentation is only for readability. Plain assignment
creates a variable in the current scope or updates the nearest existing one;
the older `let` declaration is still accepted. Comments can start with `#`
or `//`.
String literals, comma-separated `print` values, list indexing, and member
calls are supported for the native regression API.

Blocks have lexical scopes: variables first created inside a branch or loop
body disappear when that block ends, while assignments to existing outer
variables update those variables. A `for` initializer is local to the loop.
Functions can read and update existing globals but do not capture variables
local to the code that called them. `break` and `continue` must be inside a
loop. See `examples/control_flow.maya`.

Imports use `import math;` for the built-in math functions (`abs`, `min`, and
`max`), or `import helpers;` to load `helpers.maya` from the same project
directory. Imported files may contain imports and function definitions only.
Functions use `def add(int a, int b) { return a + b; }`; the return value's type
is inferred.

The native NumPy/scikit-learn compatibility subset supports the example in
`examples/ml_linear_regression.maya`: `numpy.array`, imported as `np`, and
`sklearn.linear_model.LinearRegression` with `fit`, `predict`, `coef_`,
`intercept_`, and `score`. Regression accepts multiple numeric features; see
`examples/ml_multi_feature.maya`. This is a native implementation of a focused
API subset, not a full copy of either Python package or a bridge to Python.
The current least-squares solver requires enough training rows and independent
features. The native NumPy subset also includes `shape`, `sum`, `mean`, `std`,
`min`, `max`, `dot`, and 2D `transpose`; see `examples/numpy_basics.maya`.
`sklearn.neighbors.KNeighborsClassifier` supports fit, predict, and accuracy
score; see `examples/ml_knn_classifier.maya`. Binary `LogisticRegression`
supports fit, predict, probabilities, and score; `GaussianNB` supports
multiclass fit, predict, probabilities, and score. See
`examples/ml_logistic_regression.maya` and `examples/ml_gaussian_nb.maya`.
These implementations cover a focused API subset. Lists use square brackets
and floats such as `1.5`.

`examples/modules.maya` imports `math` and the adjacent `helpers.maya` file.

The lexer also recognizes C23 keywords and Java SE 25 reserved and contextual
keywords. Java contextual words are reserved everywhere in MAYA. These words
are recognized but most are not executable yet; `null` is recognized as a
literal but is not implemented. The inventory follows the
[C keyword list](https://en.cppreference.com/w/c/keyword) and
[Java Language Specification, section 3.9](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html#jls-3.9).

Language programs have no general file, network, process, or native-code
access. Explicit imports can load project-local `.maya` modules. Execution is
limited to 100,000 statements and function calls have a depth limit.
This prototype is not a security guarantee and does not provide Rust's
compile-time guarantees or native-code performance; those require separate
design work.

Hindi/Devanagari keywords, `do-while`, a native compiler, and GUI APIs are not
implemented yet. Future GUI APIs will expose Swing-style components only;
low-level desktop APIs will not be part of the MAYA language interface.
