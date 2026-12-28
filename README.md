# MAYA

> README policy: सभी नई documentation में English और हिंदी/Hinglish दोनों सेक्शन
> रखे जाएँगे। AI-only project decisions को README या Git में नहीं रखा जाएगा।

MAYA is a small language experiment powered by a dependency-free Rust
interpreter. The first milestone uses readable English keywords with
C/Java-style punctuation and blocks.

## Run

Install the Rust toolchain, then run a source file with:

```text
cargo run -- examples/example_english/hello.maya
```

CLI flags and REPL / CLI फ़्लैग और REPL:

- `maya --help` / `maya -h` — Show usage and flags / उपयोग और फ़्लैग दिखाएँ
- `maya --version` / `maya -V` — Show version / संस्करण दिखाएँ
- `maya` (no file) — Start the persistent multi-line REPL (remembers variables, functions, classes, and imports across inputs; waits for matching `}` on multi-line blocks; type `exit`, `quit`, `निर्गम`, or `बाहर` to leave) / लगातार चलने वाला multi-line REPL शुरू करें (variables, functions, classes और imports याद रखता है; `{ ... }` पूरा होने तक अगली लाइन लेता है; बंद करने के लिए `exit`, `quit`, `निर्गम` या `बाहर` लिखें)
- Runtime errors include source line numbers (e.g. `line 3: division by zero`) in both the interpreter and `--vm`. / Runtime error में अब interpreter और `--vm` दोनों में line number आता है।

In VS Code, the workspace Code Runner setting also maps `.maya` files to the
MAYA interpreter. Open the project folder, then use **Run Code** on a `.maya`
file. This requires the Code Runner extension and Cargo on `PATH`.

Try the built-in and project-local imports with:

```text
cargo run -- examples/example_english/modules.maya
```

Try the proposed Hindi/Sanskrit syntax example with:

```text
cargo run -- examples/example_english/hindi_syntax.maya
```

### हिंदी उदाहरणों का folder

सभी मूल उदाहरणों की Hindi/Sanskrit-वocabulary प्रतियाँ
[examples/explain_hindi](examples/explain_hindi) folder में हैं:

- `नमस्ते.maya`
- `हेलो.maya`
- `नियंत्रण_प्रवाह.maya`
- `चर.maya`
- `मॉड्यूल.maya`
- `सहायक.maya`
- `संख्याजाल.maya`
- `रैखिक_प्रतिगमन.maya`
- `बहु_विशेषता_प्रतिगमन.maya`
- `निकटतम_पड़ोसी.maya`
- `लॉजिस्टिक_प्रतिगमन.maya`
- `गॉसियन_बेयस.maya`

किसी Hindi example को इस तरह चलाएँ:

```text
cargo run -- examples/explain_hindi/हेलो.maya
```

Try the native regression compatibility example with:

```text
cargo run -- examples/example_english/ml_linear_regression.maya
```

Try a model with multiple input features with:

```text
cargo run -- examples/example_english/ml_multi_feature.maya
```

Store a function result in a variable before printing it with:

```text
cargo run -- examples/example_english/variables.maya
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
loop. See `examples/example_english/control_flow.maya`.

Imports use `import math;` for the built-in math functions (`abs`, `min`, and
`max`), or `import helpers;` to load `helpers.maya` from the same project
directory. Imported files may contain imports and function definitions only.
Functions use `def add(int a, int b) { return a + b; }`; the return value's type
is inferred.

The native NumPy/scikit-learn compatibility subset supports the example in
`examples/example_english/ml_linear_regression.maya`: `numpy.array`, imported as `np`, and
`sklearn.linear_model.LinearRegression` with `fit`, `predict`, `coef_`,
`intercept_`, and `score`. Regression accepts multiple numeric features; see
`examples/example_english/ml_multi_feature.maya`. This is a native implementation of a focused
API subset, not a full copy of either Python package or a bridge to Python.
The current least-squares solver requires enough training rows and independent
features. The native NumPy subset also includes `shape`, `sum`, `mean`, `std`,
`min`, `max`, `dot`, and 2D `transpose`; see `examples/example_english/numpy_basics.maya`.
`sklearn.neighbors.KNeighborsClassifier` supports fit, predict, and accuracy
score; see `examples/example_english/ml_knn_classifier.maya`. Binary `LogisticRegression`
supports fit, predict, probabilities, and score; `GaussianNB` supports
multiclass fit, predict, probabilities, and score. See
`examples/example_english/ml_logistic_regression.maya` and `examples/example_english/ml_gaussian_nb.maya`.
These implementations cover a focused API subset. Lists use square brackets
and floats such as `1.5`.

`examples/example_english/modules.maya` imports `math` and the adjacent `helpers.maya` file.

The lexer also recognizes C23 keywords and Java SE 25 reserved and contextual
keywords. Java contextual words are reserved everywhere in MAYA. Many of these
words are recognized but not executable yet. `null` (`शून्यम्`) is implemented
as a runtime value with `==`/`!=` equality. The inventory follows the
[C keyword list](https://en.cppreference.com/w/c/keyword) and
[Java Language Specification, section 3.9](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html#jls-3.9).

In default sandbox mode, MAYA programs have no `python`, `java`, `gui`, or
`env` access (pass `--allow-interop` or `--unrestricted` to enable them).
Explicit imports can load project-local `.maya` modules (including functions,
classes, and interfaces). Execution is bounded by configurable step, call-depth,
module, thread-count, and thread-depth limits (`RuntimeConfig`).
This prototype is not a security guarantee and does not provide Rust's
compile-time guarantees or native-code performance; those require separate
design work.

Hindi/Devanagari keywords, Devanagari digits (`०`–`९`), danda statement
terminators (`।`), UTF-8 BOM stripping, ZWJ/ZWNJ in identifiers, nukta
normalization (`ड़`, `ढ़`, etc.), OOP (`class`/`extends`/`implements`/
`interface`/`private`/`public`/`super`), `thread.parallel`, native `nn`, a
bytecode compiler/stack VM (`--bytecode`/`--vm`), and basic OS-backed GUI
dialogs/windows (`gui`, requiring `--allow-interop`) are implemented.
`do-while` and a native LLVM compiler are not implemented yet.

## हिंदी

MAYA एक छोटा प्रयोगात्मक प्रोग्रामिंग भाषा प्रोजेक्ट है, जो Rust में लिखे गए
dependency-free interpreter पर चलता है। इस पहले milestone में English के
पढ़ने योग्य keywords के साथ C/Java-जैसा punctuation और block syntax दिया गया है।

### चलाना

Rust toolchain install करने के बाद किसी source file को इस तरह चलाएँ:

```text
cargo run -- examples/hello.maya
```

VS Code में workspace की Code Runner setting `.maya` फ़ाइलों को MAYA interpreter से
जोड़ती है। प्रोजेक्ट folder खोलें और किसी `.maya` फ़ाइल पर **Run Code** चुनें।
इसके लिए Code Runner extension और `PATH` में Cargo होना ज़रूरी है।

Built-in और project-local imports आज़माने के लिए:

```text
cargo run -- examples/example_english/modules.maya
```

Native regression compatibility example चलाने के लिए:

```text
cargo run -- examples/example_english/ml_linear_regression.maya
```

एक से अधिक input features वाला model चलाने के लिए:

```text
cargo run -- examples/example_english/ml_multi_feature.maya
```

Function के result को print करने से पहले variable में store करने के लिए:

```text
cargo run -- examples/variables.maya
```

Tests चलाने के लिए:

```text
cargo test
```

### Source layout

Rust implementation को जिम्मेदारियों के अनुसार अलग-अलग modules में रखा गया है:

- `src/lexer.rs`: MAYA source को tokens में बदलता है और keywords पहचानता है।
- `src/parser.rs`: syntax tree बनाता है और statements तथा expressions parse करता है।
- `src/value.rs`: runtime values, models और scoped variables संभालता है।
- `src/runtime.rs`: programs, functions और control flow चलाता है।
- `src/native.rs`: built-in math, numerical और ML operations लागू करता है।
- `src/lib.rs`: parsing, imports और execution जोड़ता है।
- `src/main.rs`: command-line entry point है।
- `src/tests.rs`: interpreter के behavior tests रखता है।

### मूल syntax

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

#### हिंदी और संस्कृत syntax का प्रस्ताव

नीचे दिया गया उदाहरण प्रस्तावित हिंदी/संस्कृत keywords दिखाता है। यह अभी executable
MAYA syntax नहीं है; `count`, `while`, `print`, `if`, `for`, `break` और `def`
जैसे वर्तमान English keywords अभी चलने वाले syntax हैं।

```text
परिवर्त्य गणना = 0;
यावत् (गणना < 3) {
    दर्शय(गणना);
    गणना = गणना + 1;
}

प्रत्येक (i = 0; i < 5; i = i + 1) {
    यदि (i == 3) {
        विरम;
    }
    दर्शय(i);
}
```

प्रस्तावित function और import syntax:

```text
आयातय अंकगणित;

फलनम् योग(पूर्णांकः क, पूर्णांकः ख) {
    प्रत्यर्पय क + ख;
}

परिवर्त्य उत्तर = योग(10, 20);
दर्शय(उत्तर);
```

प्रस्तावित Hindi/संस्कृत names का अर्थ नीचे दी गई सूची में दिया गया है।

वर्तमान version integers, floats, booleans, numeric lists, variables,
arithmetic, comparisons, `print(...)`, `if`/`else`, `while`, C-style
`for (initializer; condition; update)`, `break`, `continue` और typed parameters वाले
functions को support करता है। Simple statements के अंत में semicolon होता है।
Braces block को दर्शाते हैं, इसलिए indentation केवल readability के लिए है।

Plain assignment वर्तमान scope में variable बनाता है या nearest existing variable
को update करता है। पुराने `let` declaration को compatibility के लिए अभी स्वीकार किया
जाता है। Comments `#` या `//` से शुरू हो सकते हैं। String literals,
comma-separated `print` values, list indexing और native regression API के लिए
member calls उपलब्ध हैं।

Blocks lexical scopes रखते हैं: branch या loop body के अंदर पहले से बना variable
block समाप्त होने पर हट जाता है, जबकि existing outer variable को assignment से
update किया जा सकता है। `for` initializer उसी loop तक सीमित रहता है।
Functions globals को पढ़ और existing globals को update कर सकती हैं, लेकिन caller
के local variables को capture नहीं करतीं। `break` और `continue` केवल loop के
भीतर valid हैं। उदाहरण के लिए `examples/example_english/control_flow.maya` देखें।

Built-in math functions (`abs`, `min`, `max`) के लिए `import math;` और project
directory में मौजूद module के लिए `import helpers;` जैसे imports इस्तेमाल किए
जा सकते हैं। Imported फ़ाइलों में imports और function definitions हो सकते हैं,
लेकिन top-level executable statements नहीं।

Functions का syntax `def add(int a, int b) { return a + b; }` है। Return value का
type अपने-आप inferred होता है।

### Native NumPy और machine-learning subset

Native NumPy/scikit-learn compatibility subset में
`examples/example_english/ml_linear_regression.maya` का example शामिल है:
`numpy.array` को `np` के रूप में import किया जा सकता है, और
`sklearn.linear_model.LinearRegression` में `fit`, `predict`, `coef_`,
`intercept_` और `score` उपलब्ध हैं। Regression एक से अधिक numeric features स्वीकार
करती है; `examples/example_english/ml_multi_feature.maya` देखें।

यह implementation दोनों Python packages की full copy नहीं है और Python का bridge भी
नहीं है। यह केवल focused native API subset है। Least-squares solver के लिए पर्याप्त
training rows और independent features आवश्यक हैं।

Native NumPy subset में `shape`, `sum`, `mean`, `std`, `min`, `max`, `dot` और
2D `transpose` भी शामिल हैं। `examples/example_english/numpy_basics.maya` देखें।
`sklearn.neighbors.KNeighborsClassifier` में fit, predict और accuracy score
उपलब्ध हैं; `examples/example_english/ml_knn_classifier.maya` देखें।

Binary `LogisticRegression` में fit, predict, probabilities और score उपलब्ध हैं।
`GaussianNB` में multiclass fit, predict, probabilities और score उपलब्ध हैं।
उदाहरण क्रमशः `examples/example_english/ml_logistic_regression.maya` और
`examples/example_english/ml_gaussian_nb.maya` में हैं। ये implementations केवल focused API subset
को cover करते हैं। Lists में square brackets और floats जैसे `1.5` इस्तेमाल होते हैं।

`examples/example_english/modules.maya` adjacent `helpers.maya` फ़ाइल के साथ `math` import करता है।

### Keywords और सीमाएँ

Lexer C23 keywords और Java SE 25 reserved तथा contextual keywords को पहचानता है।
Java के contextual words को MAYA में हर जगह reserved माना गया है। इनमें से अधिकांश
शब्द पहचाने जाते हैं लेकिन अभी executable features नहीं हैं। `null` (`शून्यम्`)
अब `==`/`!=` तुलना के साथ implement है। Keyword inventory
[C keyword list](https://en.cppreference.com/w/c/keyword) और
[Java Language Specification, section 3.9](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html#jls-3.9) का अनुसरण करती है।

डिफ़ॉल्ट sandbox mode में `python`, `java`, `gui` और `env` बंद रहते हैं (इन्हें
चलाने के लिए `--allow-interop` या `--unrestricted` दें)। Explicit imports
project-local `.maya` modules (functions, classes और interfaces सहित) लोड कर
सकते हैं। Execution configurable step, call-depth, module, thread-count और
thread-depth सीमाओं (`RuntimeConfig`) से नियंत्रित है।

Hindi/Devanagari keywords, देवनागरी अंक (`०`–`९`), पूर्ण विराम (`।`) statement
terminator, UTF-8 BOM, identifier में ZWJ/ZWNJ, nukta normalization (`ड़`, `ढ़`
आदि), OOP (`class`/`extends`/`implements`/`interface`/`private`/`public`/
`super`), `thread.parallel`, native `nn`, bytecode compiler/stack VM
(`--bytecode`/`--vm`) और बेसिक GUI (`gui`, `--allow-interop` के साथ) implement
हैं। `do-while` और native LLVM compiler अभी implement नहीं हैं।

### Entry function syntax

MAYA अब C-जैसे entry functions और Hindi/Sanskrit aliases स्वीकार करता है।
एक source file में एक ही entry function होना चाहिए। Entry function arguments
नहीं लेता; supported forms हैं:

```text
int main() {
    print("Hello");
    return 0;
}
```

```text
void main() {
    print("Hello");
}
```

```text
पूर्णांक मुख्य() {
    दर्शय("नमस्ते");
    प्रत्यर्पय 0;
}
```

```text
शून्य मुख्य() {
    दर्शय("नमस्ते");
}
```

### प्रस्तावित संस्कृत और हिंदी नामकरण

MAYA में मुख्य Hindi/Sanskrit keywords के पहले executable aliases implement किए गए
हैं। इन्हें [हिंदी syntax example](examples/example_english/hindi_syntax.maya) में चलाया जा सकता है।
बाकी vocab proposal है और अभी पूर्ण मानक लाइब्रेरी के रूप में implement नहीं हुआ है।

भविष्य में vocabulary को तीन अलग-अलग स्तरों में रखना बेहतर होगा:

- **संस्कृत अवधारणाएँ:** भाषा के मूल concepts के नाम।
- **संस्कृत आदेश:** भविष्य के executable keywords।
- **संस्कृत मानक पुस्तकालय:** math, file, network और memory आदि के APIs।

इस नामकरण में सभी प्रस्तावों को उपयुक्त हों तो अलग से व्याकरण-जाँच के बाद ही
अंतिम माना जाएगा।

#### मूल programming अवधारणाएँ

| English | प्रस्तावित संस्कृत नाम | हिंदी अर्थ |
|---|---|---|
| Variable | परिवर्तनांश या परिवर्त्य | परिवर्तनशील मान |
| Constant | स्थिरांश | स्थिर मान |
| Data Type | दत्तप्रकारः | आँकड़े का प्रकार |
| Integer | पूर्णांकः | पूर्ण संख्या |
| Decimal | दशमलवः | दशमलव संख्या |
| String | अक्षरमाला | अक्षरों का समूह |
| Boolean | सत्यमिथ्याभावः | सत्य या असत्य |
| Array | पंक्तिः | क्रमबद्ध तत्वों का समूह |
| List | सूची | तत्वों की क्रमित सूची |
| Dictionary | कुंजीमानसंग्रहः | कुंजी और मान का संग्रह |
| Null | शून्यम् / मानाभावः | कोई मान नहीं / रिक्त मान |
| Value | मानः | मान |
| Character | वर्णः | वर्ण |
| Collection | संग्रहः | संग्रह |
| Element | तत्वम् | तत्व |
| Key | कुंजी | कुंजी |
| Index | अनुक्रमांकः | अनुक्रमांक |
| Memory | स्मृतिः | स्मृति |
| Data | दत्तम् / आँकड़े | आँकड़े |

#### गणनात्मक और नियंत्रण आदेश

| English | प्रस्तावित संस्कृत नाम | हिंदी अर्थ |
|---|---|---|
| Declare | घोषितय | घोषित करना |
| Assign | नियुक्तय / मानयोजय | मान निर्धारित करना |
| Calculate | गणय | गणना करना |
| Compare | तुलय | तुलना करना |
| Add | योजय | जोड़ना |
| Subtract | वियोजय / अपसारय | घटाना |
| Multiply | गुणय | गुणा करना |
| Divide | विभज | भाग देना |
| If | यदि | यदि |
| Else | अन्यथा | अन्यथा |
| While | यावत् | जब तक |
| For | प्रत्येकम् | प्रत्येक के लिए |
| Break | विरम | प्रक्रिया रोकना |
| Continue | प्रवर्तय | आगे जारी रखना |
| Return | प्रत्यर्पय / निवर्तय | लौटाना |
| Repeat | पुनरावर्तय | दोहराना |
| Condition | शर्ता / प्रतिबन्धः | शर्त |
| Loop | आवर्तनम् | पुनरावृत्ति चक्र |
| Statement | वाक्यम् | कथन |
| Expression | व्यञ्जकम् / व्यंजकः | व्यंजक |

#### Functions और object-oriented अवधारणाएँ

| English | प्रस्तावित संस्कृत नाम | हिंदी अर्थ |
|---|---|---|
| Function | फलनम् | फलन / कार्य |
| Parameter | प्राचलः | प्राचल |
| Argument | तर्कः / प्रदत्तमानम् | तर्क / दिया गया मान |
| Return Value | प्रत्यर्पितमानम् | लौटाया गया मान |
| Class | वर्गः | वर्ग |
| Object | वस्तु | वस्तु |
| Constructor | निर्मातृविधिः | निर्माणकर्ता |
| Method | विधिः | विधि |
| Property | गुणः | गुण / विशेषता |
| Inheritance | उत्तराधिकारः | उत्तराधिकार |
| Interface | अन्तरापृष्ठम् | अंतरापृष्ठ / संपर्क अनुबंध |
| Implementation | कार्यान्वयनम् | कार्यान्वयन |
| Public | सार्वजनिकम् | सार्वजनिक |
| Private | निजी | निजी |
| Static | स्थिरम् | स्थिर |
| Instance | उदाहरणम् | उदाहरण / वस्तु-विशिष्ट इकाई |

#### उन्नत programming और runtime

| English | प्रस्तावित संस्कृत नाम | हिंदी अर्थ |
|---|---|---|
| Pointer | संकेतकः | संकेतक |
| Reference | संदर्भः | संदर्भ |
| Exception | अपवादः | अपवाद |
| Error | त्रुटिः | त्रुटि |
| Thread | निष्पादनसूत्रम् | निष्पादन सूत्र |
| Process | प्रक्रिया | प्रक्रिया |
| Concurrency | समवर्तीकार्याणि | समवर्ती निष्पादन |
| Asynchronous | अतुल्यकालिकम् | अतुल्यकालिक |
| Synchronous | तुल्यकालिकम् | तुल्यकालिक |
| Module | खण्डः | खंड / मॉड्यूल |
| Package | संकुलम् | संकुल |
| Import | आयातय | आयात करना |
| Export | निर्यातय | निर्यात करना |
| Library | पुस्तकालयः | पुस्तकालय |
| Compiler | संकलकः | संकलक |
| Interpreter | निर्वाचकः / व्याख्यायकः | interpreter |
| Runtime | निष्पादनकालः | निष्पादन समय |
| Debugging | त्रुटिनिवारणम् | त्रुटि निवारण |
| Generator | जनित्रम् | जनित्र |
| Iterator | क्रमगामी | क्रमगामी |
| Recursion | पुनरावर्तनम् | पुनरावर्तन |

#### File handling और Operating System

| English | प्रस्तावित संस्कृत नाम | हिंदी अर्थ |
|---|---|---|
| Input | आगतम् / निवेशः | निवेश / आगत |
| Output | निर्गतम् / निर्गमः | निर्गत |
| Read | पठय / पठनम् | पढ़ना |
| Write | लिखय | लिखना |
| Open | उद्घाटय | खोलना |
| Close | पिधाय / संवृणु | बंद करना |
| File | संचिका | संचिका |
| Folder / Directory | पुटिका / निर्देशिका | फ़ोल्डर / निर्देशिका |
| Path | मार्गः | मार्ग |
| Save | रक्षय / सहेजय | सहेजना |
| Load | आरोपय / भारय | load करना |
| Operating System | संचालनतन्त्रम् | संचालन तंत्र |
| Kernel | केंद्रतन्त्रम् | केंद्रीय तंत्र |
| User | उपयोक्ता | उपयोगकर्ता |
| Administrator | प्रबन्धकः | प्रशासक |
| Terminal | आदेशपटलम् | आदेश पटल |
| Command | आदेशः | आदेश |
| Shell | आदेशावरणम् | आदेश आवरण |
| Application | अनुप्रयोगः | अनुप्रयोग |

#### Networking और security

| English | प्रस्तावित संस्कृत नाम | हिंदी अर्थ |
|---|---|---|
| Network | संजालम् | संजाल |
| Server | सेवाप्रदाता | सेवाप्रदाता |
| Client | सेवाग्राही | सेवाग्राही |
| Protocol | संचारनियमावली | संचार नियमावली |
| Address | पता / सङ्केतः | पता |
| Port | सम्पर्कद्वारम् | संपर्क द्वार |
| Connection | संयोजनम् | संयोजन |
| Request | अनुरोधः | अनुरोध |
| Response | प्रतिउत्तरम् | प्रतिक्रिया |
| Packet | आँकडखण्डः / दत्तखण्डः | आँकड़ा खंड |
| Encryption | कूटलेखनम् | कूटलेखन |
| Decryption | कूटवाचनम् | कूटवाचन |
| Authentication | प्रमाणीकरणम् | प्रमाणीकरण |
| Authorization | प्राधिकरणम् | प्राधिकरण |
| Password | कूटशब्दः | कूटशब्द |
| Firewall | सुरक्षाप्राचीरम् | सुरक्षा दीवार |

प्रस्तावित संस्कृत keywords को कुछ उदाहरण आदेशों के रूप में ऐसे रखा जा सकता है:

```text
परिवर्त्य गणना = 0;
यावत् (गणना < 3) {
    दर्शय(गणना);
    गणना = गणना + 1;
}

फलनम् योग(पूर्णांक क, पूर्णांक ख) {
    प्रत्यर्पय क + ख;
}
```

यह उदाहरण केवल naming proposal है। अभी MAYA में English keywords और `def`,
`print`, `return`, `while` जैसी existing syntax ही executable हैं।
