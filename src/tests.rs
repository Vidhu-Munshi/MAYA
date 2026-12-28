use crate::{is_reserved_keyword, lex, run, run_file, TokenKind, RESERVED_KEYWORDS};

#[test]
fn supports_modulo_logical_operators_short_circuit_and_scientific_notation() {
    let source = r#"
        print(10 % 3);
        print(5.5 % 2.0);
        print(!false && (1 < 2));
        print(false && (1 / 0 == 0));
        print(true || (1 / 0 == 0));
        print(1e-2 + 2.5E2);
    "#;
    assert_eq!(run(source).unwrap(), "1\n1.5\ntrue\nfalse\ntrue\n250.01\n");
}

#[test]
fn runs_braced_while_loop_with_semicolons() {
    let source =
        "let count = 0;\nwhile (count < 3) {\n    print(count);\n    count = count + 1;\n}\n";
    assert_eq!(run(source).unwrap(), "0\n1\n2\n");
}

#[test]
fn runs_if_else_and_else_if_with_lexical_block_scopes() {
    let source = r#"
            value = 0;
            if (false) {
                value = 1;
            } else if (true) {
                value = 2;
                temporary = 9;
            } else {
                value = 3;
            }
            print(value);
            if (false) {
                print("wrong");
            } else {
                print("else");
            }
        "#;
    assert_eq!(run(source).unwrap(), "2\nelse\n");
    assert!(run("if (true) { hidden = 1; } print(hidden);")
        .unwrap_err()
        .contains("undefined variable 'hidden'"));
}

#[test]
fn runs_for_loops_with_break_and_continue() {
    let source = "
            total = 0;
            for (i = 0; i < 8; i = i + 1) {
                if (i == 2) { continue; }
                if (i == 6) { break; }
                total = total + i;
            }
            print(total);
        ";
    assert_eq!(run(source).unwrap(), "13\n");
}

#[test]
fn returns_through_nested_loop_control_flow() {
    let source = "
            def find_value() {
                for (i = 0; i < 5; i = i + 1) {
                    if (i == 2) {
                        return i;
                    }
                }
                return -1;
            }
            print(find_value());
        ";
    assert_eq!(run(source).unwrap(), "2\n");
}

#[test]
fn for_initializer_is_scoped_to_loop() {
    let source = "
            i = 77;
            for (i = 0; i < 2; i = i + 1) { }
            print(i);
        ";
    assert_eq!(run(source).unwrap(), "77\n");
    assert!(run("for (i = 0; i < 1; i = i + 1) { } print(i);")
        .unwrap_err()
        .contains("undefined variable 'i'"));
}

#[test]
fn functions_read_and_update_globals_without_caller_locals() {
    let source = "
            total = 1;
            def bump(int amount) {
                total = total + amount;
                let local_value = 10;
                return total;
            }
            print(bump(2));
            print(total);
        ";
    assert_eq!(run(source).unwrap(), "3\n3\n");
    let caller_local = "
            def read_value() { return caller_value; }
            if (true) {
                caller_value = 5;
                print(read_value());
            }
        ";
    assert!(run(caller_local)
        .unwrap_err()
        .contains("undefined variable 'caller_value'"));
}

#[test]
fn rejects_loop_control_outside_loops() {
    assert!(run("break;")
        .unwrap_err()
        .contains("'break' can only be used inside a loop"));
    assert!(run("continue;")
        .unwrap_err()
        .contains("'continue' can only be used inside a loop"));
    assert!(run("def invalid() { break; }")
        .unwrap_err()
        .contains("'break' can only be used inside a loop"));
}

#[test]
fn runs_hindi_import_and_numpy_aliases() {
    assert_eq!(
        run(r#"आयातय संख्याजाल जैसे एनपी;
शून्य मुख्य() {
    मान = एनपी.सरणि([1, 2, 3]);
    दर्शय(एनपी.योग(मान));
}"#)
        .unwrap(),
        "6\n"
    );
}

#[test]
fn runs_c_and_hindi_entry_functions() {
    assert_eq!(
        run(r#"int main() { print("कार्यक्रम"); return 0; }"#).unwrap(),
        "कार्यक्रम\n"
    );
    assert_eq!(run(r#"void main() { print("खेल"); }"#).unwrap(), "खेल\n");
    assert_eq!(
        run(r#"पूर्णांक मुख्य() { दर्शय("मुख्य"); प्रत्यर्पय 0; }"#).unwrap(),
        "मुख्य\n"
    );
    assert_eq!(run(r#"main() { print("plain"); }"#).unwrap(), "plain\n");
}

#[test]
fn runs_hindi_sanskrit_keyword_aliases() {
    let output = run(r#"परिवर्त्य गणना = 0;
यावत् (गणना < 3) {
    दर्शय(गणना);
    गणना = गणना + 1;
}
फलनम् योग(पूर्णांक क, पूर्णांक ख) {
    प्रत्यर्पय क + ख;
}
परिवर्त्य उत्तर = योग(10, 20);
दर्शय("योग:", उत्तर);"#)
    .unwrap();
    assert_eq!(output, "0\n1\n2\nयोग: 30\n");
}

#[test]
fn lexer_recognizes_c_and_java_keywords() {
    for word in RESERVED_KEYWORDS {
        assert!(is_reserved_keyword(word));
        let token = lex(word).unwrap().remove(0);
        let expected = match *word {
            "import" => TokenKind::Import,
            "return" => TokenKind::Return,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "for" => TokenKind::For,
            "do" => TokenKind::Do,
            "try" => TokenKind::Try,
            "catch" => TokenKind::Catch,
            "throw" => TokenKind::Throw,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "while" => TokenKind::While,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "class" => TokenKind::Class,
            "extends" => TokenKind::Extends,
            "implements" => TokenKind::Implements,
            "interface" => TokenKind::Interface,
            "private" => TokenKind::Private,
            "public" => TokenKind::Public,
            "new" => TokenKind::New,
            "this" => TokenKind::This,
            "super" => TokenKind::Super,
            _ => TokenKind::ReservedKeyword((*word).to_string()),
        };
        assert_eq!(token.kind, expected, "keyword not recognized: {word}");
    }
    assert_eq!(
        lex("non-sealed").unwrap()[0].kind,
        TokenKind::ReservedKeyword("non-sealed".to_string())
    );
    assert_eq!(
        lex("intValue").unwrap()[0].kind,
        TokenKind::Identifier("intValue".to_string())
    );
    assert_eq!(lex("null").unwrap()[0].kind, TokenKind::Null);
}

#[test]
fn reports_recognized_but_unimplemented_keywords() {
    assert!(run("int count = 0;")
        .unwrap_err()
        .contains("keyword 'int' is recognized but not implemented yet"));
}

#[test]
fn supports_null_literal_and_equality() {
    let source = r#"
        x = null;
        print(x);
        print(x == null);
        print(x != 1);
    "#;
    assert_eq!(run(source).unwrap(), "null\ntrue\ntrue\n");
}

#[test]
fn respects_configurable_step_limit() {
    let config = crate::RuntimeConfig {
        max_steps: 2,
        ..crate::RuntimeConfig::default()
    };
    assert!(crate::run_source("a = 1; b = 2; c = 3;", &config)
        .unwrap_err()
        .contains("2-statement limit"));
}

#[test]
fn runs_functions_in_parallel_threads() {
    let source = r#"
        import thread;
        def task_a() { return 10 + 5; }
        def task_b() { return 20 * 2; }
        results = thread.parallel(["task_a", "task_b"]);
        print(results);
    "#;
    assert_eq!(run(source).unwrap(), "[15, 40]\n");
}

#[test]
fn thread_parallel_shares_step_limit_and_caps_nesting_and_count() {
    let recursive = r#"
        import thread;
        def boom() { return thread.parallel(["boom"]); }
        print(boom());
    "#;
    let err = run(recursive).unwrap_err();
    assert!(
        err.contains("thread nesting depth") || err.contains("statement limit"),
        "unexpected error: {err}"
    );

    let too_many = r#"
        import thread;
        def noop() { return 1; }
        print(thread.parallel(["noop", "noop", "noop"]));
    "#;
    let config = crate::RuntimeConfig {
        max_threads: 2,
        ..crate::RuntimeConfig::default()
    };
    assert!(crate::run_source(too_many, &config)
        .unwrap_err()
        .contains("maximum thread count"));
}

#[test]
fn runs_neural_network_and_env_packages() {
    let source = r#"
        import nn;
        import env;
        print(nn.relu(-3.0));
        print(nn.dense([1.0, 2.0], [[2.0, 3.0]], [1.0]));
        model = nn.train_perceptron([[0, 0], [0, 1], [1, 0], [1, 1]], [0, 0, 0, 1], 20, 0.1);
        print(nn.mlp_predict([1, 1], [[[1, 1]]], [[0]]));
        env.set("MAYA_TEST_KEY", "ok");
        print(env.get("MAYA_TEST_KEY"));
    "#;
    let config = crate::RuntimeConfig {
        allow_interop: true,
        ..crate::RuntimeConfig::default()
    };
    let out = crate::run_source(source, &config).unwrap();
    assert!(out.starts_with("0\n[9]\n["));
    assert!(out.ends_with("ok\n"));
}

#[test]
fn blocks_external_interop_in_sandbox_and_checks_explicit_types() {
    assert!(run(r#"import python; print(python.eval("1"));"#)
        .unwrap_err()
        .contains("disabled in sandbox mode"));
    assert!(run(r#"import env; env.set("X", "1");"#)
        .unwrap_err()
        .contains("disabled in sandbox mode"));
    assert!(run(r#"import env; print(env.get("PATH"));"#)
        .unwrap_err()
        .contains("disabled in sandbox mode"));
    assert!(run(r#"import env; print(env.exists("PATH"));"#)
        .unwrap_err()
        .contains("disabled in sandbox mode"));
    let typed = r#"
        def greet(string name) { return name; }
        def first(list items) { return items[0]; }
        def echo(any v) { return v; }
        print(greet("MAYA"), first([9, 8]), echo(true));
    "#;
    assert_eq!(run(typed).unwrap(), "MAYA 9 true\n");
    assert!(
        run(r#"def greet(string name) { return name; } print(greet(1));"#)
            .unwrap_err()
            .contains("wrong type")
    );
}

#[test]
fn supports_typescript_annotations_and_oop_classes() {
    let source = r#"
        def add(a: int, b: int): int {
            return a + b;
        }
        class Person {
            def init(name: string, age: int) {
                this.name = name;
                this.age = age;
            }
            def label(): string {
                return this.name;
            }
        }
        p = new Person("Vidhu", 20);
        print(add(3, 4), p.name, p.age, p.label());
    "#;
    assert_eq!(run(source).unwrap(), "7 Vidhu 20 Vidhu\n");
}

#[test]
fn supports_inheritance_access_modifiers_and_interfaces() {
    let source = r#"
        interface Named {
            def label(): string;
        }
        class Person implements Named {
            def init(name: string) {
                this.name = name;
            }
            private def secret(): string {
                return "ok";
            }
            public def label(): string {
                return this.secret();
            }
        }
        class Student extends Person {
            def role(): string { return "student"; }
        }
        s = new Student("Vidhu");
        print(s.name, s.label(), s.role());
    "#;
    assert_eq!(run(source).unwrap(), "Vidhu ok student\n");
    assert!(run(r#"
        class Secret {
            private def hidden(): int { return 1; }
        }
        x = new Secret();
        print(x.hidden());
        "#)
    .unwrap_err()
    .contains("is private"));
    assert!(run(r#"
        interface I { def run(); }
        class Broken implements I {}
        "#)
    .unwrap_err()
    .contains("must implement method 'run'"));
}

#[test]
fn non_boolean_if_condition_reports_accurate_message() {
    let err = run("यदि (1) { दर्शय(1); }").unwrap_err();
    assert_eq!(err, "line 1: condition must be a boolean");
}

#[test]
fn repl_session_remembers_variables_functions_and_multiline_code() {
    let mut session = crate::ReplSession::new(crate::RuntimeConfig::default());
    let (_, res) = session.eval("x = 10;");
    assert!(res.is_ok());
    let (_, res) = session.eval("def add_x(n: int): int {\n    return n + x;\n}\n");
    assert!(res.is_ok());
    let (out, res) = session.eval("print(add_x(5));");
    assert!(res.is_ok());
    assert_eq!(out, "15\n");

    let (err_out, err_res) = session.eval("print(\"ok\");\ny = 1 / 0;");
    assert_eq!(err_out, "ok\n");
    assert_eq!(err_res.unwrap_err(), "line 2: division by zero");

    // Previous variables stay available after an error.
    let (out2, res2) = session.eval("print(x);");
    assert!(res2.is_ok());
    assert_eq!(out2, "10\n");

    // Cross-turn interface validation.
    let (_, iface_res) = session.eval("interface HasLabel { def label(): string; }");
    assert!(iface_res.is_ok());
    let (_, bad_cls) = session.eval("class Empty implements HasLabel {}");
    assert!(bad_cls
        .unwrap_err()
        .contains("must implement method 'label'"));
    let (_, good_cls) =
        session.eval("class Good implements HasLabel { def label(): string { return \"hi\"; } }");
    assert!(good_cls.is_ok());

    // Deep recursion works inside REPL on an 8 MB thread stack.
    let (_, rec_def) = session.eval(
        "def sum_to(int n): int {\n    if (n <= 0) { return 0; }\n    return n + sum_to(n - 1);\n}\n",
    );
    assert!(rec_def.is_ok());
    let (rec_out, rec_res) = session.eval("print(sum_to(100));");
    assert!(rec_res.is_ok());
    assert_eq!(rec_out, "5050\n");
}

#[test]
fn supports_list_item_assignment() {
    let source = "x = [1, 2, 3];\nx[0] = 5;\nprint(x);\n";
    assert_eq!(run(source).unwrap(), "[5, 2, 3]\n");
    assert_eq!(
        crate::run_vm(source, &crate::RuntimeConfig::default()).unwrap(),
        "[5, 2, 3]\n"
    );
    let oob = "x = [1];\nx[2] = 9;\n";
    assert_eq!(
        run(oob).unwrap_err(),
        "line 2: list index 2 is out of bounds"
    );
    assert_eq!(
        crate::run_vm(oob, &crate::RuntimeConfig::default()).unwrap_err(),
        "line 2: list index 2 is out of bounds"
    );
}

#[test]
fn supports_nested_list_assignment() {
    let source = "x = [[1, 2], [3, 4]];\nx[1][0] = 9;\nprint(x);\n";
    assert_eq!(run(source).unwrap(), "[[1, 2], [9, 4]]\n");
    assert_eq!(
        crate::run_vm(source, &crate::RuntimeConfig::default()).unwrap(),
        "[[1, 2], [9, 4]]\n"
    );
    let bad = "x = [[1], 2];\nx[1][0] = 9;\n";
    assert_eq!(run(bad).unwrap_err(), "line 2: 'x' is not a list");
    assert_eq!(
        crate::run_vm(bad, &crate::RuntimeConfig::default()).unwrap_err(),
        "line 2: 'x' is not a list"
    );
}

#[test]
fn supports_string_concatenation() {
    let source = "print(\"a\" + \"b\", \"नमस्ते\" + \" दुनिया\");\n";
    assert_eq!(run(source).unwrap(), "ab नमस्ते दुनिया\n");
    assert_eq!(
        crate::run_vm(source, &crate::RuntimeConfig::default()).unwrap(),
        "ab नमस्ते दुनिया\n"
    );
}

#[test]
fn supports_len_builtin_english_and_hindi() {
    let source = "print(len([1, 2, 3]), len(\"hello\"), लंबाई(\"नमस्ते\"));\n";
    assert_eq!(run(source).unwrap(), "3 5 6\n");
    assert_eq!(
        crate::run_vm(source, &crate::RuntimeConfig::default()).unwrap(),
        "3 5 6\n"
    );
}

#[test]
fn supports_recursion_up_to_100() {
    let rec = "def sum_to(int n): int {\n    if (n <= 0) { return 0; }\n    return n + sum_to(n - 1);\n}\nprint(sum_to(100));\n";
    assert_eq!(run(rec).unwrap(), "5050\n");
    assert_eq!(
        crate::run_vm(rec, &crate::RuntimeConfig::default()).unwrap(),
        "5050\n"
    );
}

#[test]
fn vm_rejects_wrong_argument_type() {
    let bad_arg = "def f(int a) { return a; }\nprint(f(\"hello\"));\n";
    assert_eq!(
        run(bad_arg).unwrap_err(),
        "line 2: argument for 'a' has the wrong type"
    );
    assert_eq!(
        crate::run_vm(bad_arg, &crate::RuntimeConfig::default()).unwrap_err(),
        "line 2: argument for 'a' has the wrong type"
    );
}

#[test]
fn vm_rejects_wrong_return_type() {
    let bad_ret = "def g(): int { return \"nope\"; }\nprint(g());\n";
    assert_eq!(
        run(bad_ret).unwrap_err(),
        "line 2: function 'g' returned the wrong type"
    );
    assert_eq!(
        crate::run_vm(bad_ret, &crate::RuntimeConfig::default()).unwrap_err(),
        "line 2: function 'g' returned the wrong type"
    );
}

#[test]
fn supports_block_comments() {
    let source = "/* multi\nline comment */\nx = 1 /* inline */ + 2;\nprint(x);\n";
    assert_eq!(run(source).unwrap(), "3\n");
    assert!(run("/* never closed")
        .unwrap_err()
        .contains("unterminated block comment"));
}

#[test]
fn supports_compound_assignment_plus_minus() {
    let source = "x = 10;\nx += 5;\nx -= 3;\nprint(x);\n";
    assert_eq!(run(source).unwrap(), "12\n");
    assert_eq!(
        crate::run_vm(source, &crate::RuntimeConfig::default()).unwrap(),
        "12\n"
    );
}

#[test]
fn supports_append_range_split_and_conversions() {
    let source = r#"
        a = [1, 2];
        a.append(3);
        a.जोड़ो(4);
        print(a);
        print(append(a, 5));
        print(range(4));
        print(सीमा(2, 6, 2));
        print(split("a,b,c", ","));
        print(बाँटो("एक दो तीन", " "));
        print("apple" < "banana", "z" > "a");
        print(to_str(42) + "!", to_int("9") + 1, to_float("2.5") + 0.5);
        print(पाठ_बनाओ(7), पूर्णांक_बनाओ("12"), दशमलव_बनाओ("1.5"));
    "#;
    assert_eq!(
        run(source).unwrap(),
        "[1, 2, 3, 4]\n[1, 2, 3, 4, 5]\n[0, 1, 2, 3]\n[2, 4]\n[a, b, c]\n[एक, दो, तीन]\ntrue true\n42! 10 3\n7 12 1.5\n"
    );
}

#[test]
fn supports_bare_return_and_void_functions() {
    let source = r#"
        def say_hi() {
            print("hi");
        }
        def early(int n) {
            if (n < 0) {
                return;
            }
            return n;
        }
        print(say_hi(), early(-1), early(5));
    "#;
    assert_eq!(run(source).unwrap(), "hi\nnull null 5\n");
    assert_eq!(
        crate::run_vm(source, &crate::RuntimeConfig::default()).unwrap(),
        "hi\nnull null 5\n"
    );
}

#[test]
fn translates_common_errors_to_hindi() {
    assert_eq!(
        crate::translate_error_hi("line 3: division by zero"),
        "पंक्ति 3: शून्य से भाग नहीं दिया जा सकता"
    );
    assert_eq!(
        crate::translate_error_hi("line 1: undefined variable 'अ'"),
        "पंक्ति 1: अपरिभाषित चर 'अ'"
    );
    assert_eq!(
        crate::translate_error_hi("line 2: condition must be a boolean"),
        "पंक्ति 2: शर्त सत्य/असत्य (boolean) होनी चाहिए"
    );
    assert_eq!(
        crate::translate_error_hi("line 4: list index 5 is out of bounds"),
        "पंक्ति 4: सूची सूचकांक 5 सीमा से बाहर है"
    );
    assert_eq!(
        crate::translate_error_hi("line 1, column 1: unterminated block comment"),
        "ब्लॉक टिप्पणी (/* ... */) बंद नहीं हुई"
    );
    assert_eq!(
        crate::translate_error_hi("line 5: Secret.pin is private"),
        "पंक्ति 5: Secret.pin निजी (private) है"
    );
}

#[test]
fn reports_line_numbers_for_runtime_errors_in_interpreter_and_vm() {
    let source = "a = 1;\nb = 2;\nc = 1 / 0;\n";
    assert_eq!(run(source).unwrap_err(), "line 3: division by zero");
    assert_eq!(
        crate::run_vm(source, &crate::RuntimeConfig::default()).unwrap_err(),
        "line 3: division by zero"
    );

    let in_fn = "def boom(): int {\n    x = 1;\n    return x / 0;\n}\nprint(boom());\n";
    assert_eq!(run(in_fn).unwrap_err(), "line 3: division by zero");
    assert_eq!(
        crate::run_vm(in_fn, &crate::RuntimeConfig::default()).unwrap_err(),
        "line 3: division by zero"
    );

    let undef = "\n\nprint(missing);\n";
    assert_eq!(
        run(undef).unwrap_err(),
        "line 3: undefined variable 'missing'"
    );
    assert_eq!(
        crate::run_vm(undef, &crate::RuntimeConfig::default()).unwrap_err(),
        "line 3: undefined variable 'missing'"
    );

    let cond = "x = 1;\nif (x) {\n    print(1);\n}\n";
    assert_eq!(
        run(cond).unwrap_err(),
        "line 2: condition must be a boolean"
    );
    assert_eq!(
        crate::run_vm(cond, &crate::RuntimeConfig::default()).unwrap_err(),
        "line 2: condition must be a boolean"
    );
}

#[test]
fn supports_devanagari_digits_danda_bom_zwj_zwnj_and_nukta_normalization() {
    let source = "\u{FEFF}मान = १२३ + ४.५।\nदर्शय(मान)।\n";
    assert_eq!(run(source).unwrap(), "127.5\n");

    // Precomposed ड़ (\u{095C}) vs decomposed ड + ़ (\u{0921}\u{093C})
    let nukta = "ब\u{095C}ा = 42।\nदर्शय(ब\u{0921}\u{093C}ा)।\n";
    assert_eq!(run(nukta).unwrap(), "42\n");

    // Precomposed ढ़ (\u{095D}) vs decomposed ढ + ़ (\u{0922}\u{093C})
    let nukta_dha = "प\u{095D}ाई = 9।\nदर्शय(प\u{0922}\u{093C}ाई)।\n";
    assert_eq!(run(nukta_dha).unwrap(), "9\n");

    // ZWJ / ZWNJ in identifiers
    let zw = "अ\u{200D}ब = 1।\nक\u{200C}ख = 2।\nदर्शय(अ\u{200D}ब + क\u{200C}ख)।\n";
    assert_eq!(run(zw).unwrap(), "3\n");
}

#[test]
fn rejects_long_else_if_operator_and_index_member_chains() {
    let mut else_if = String::from("if (false) { print(0); }");
    for i in 1..=200 {
        else_if.push_str(&format!(" else if (false) {{ print({i}); }}"));
    }
    assert!(run(&else_if).unwrap_err().contains("maximum nesting depth"));

    let op_chain = format!("x = {};", vec!["1"; 200].join("+"));
    assert!(run(&op_chain)
        .unwrap_err()
        .contains("maximum nesting depth"));

    let index_chain = format!("x = a{};", "[0]".repeat(200));
    assert!(run(&index_chain)
        .unwrap_err()
        .contains("maximum nesting depth"));

    let member_chain = format!("x = a{};", ".b".repeat(200));
    assert!(run(&member_chain)
        .unwrap_err()
        .contains("maximum nesting depth"));
}

#[test]
fn accepts_double_danda_terminator() {
    let source = "मान = १० + २०॥\nदर्शय(मान)॥\n";
    assert_eq!(run(source).unwrap(), "30\n");
}

#[test]
fn preserves_thread_parallel_worker_output_on_error() {
    let source = r#"
        import thread;
        def fail_after_print() {
            print("from_worker");
            x = 1 / 0;
            return x;
        }
        thread.parallel(["fail_after_print"]);
    "#;
    let (out, res) = crate::run_source_with_output(source, &crate::RuntimeConfig::default());
    assert_eq!(out, "from_worker\n");
    assert!(res.unwrap_err().contains("division by zero"));
}

#[test]
fn rejects_deeply_nested_brackets_without_stack_overflow() {
    let nested_lists = format!("let x = {}1{};", "[".repeat(200), "]".repeat(200));
    let nested_list_error = run(&nested_lists).unwrap_err();
    assert!(
        nested_list_error.contains("maximum nesting depth"),
        "unexpected nested-list error: {nested_list_error}"
    );
    let nested_parens = format!("let x = {}1{};", "(".repeat(200), ")".repeat(200));
    assert!(run(&nested_parens)
        .unwrap_err()
        .contains("maximum nesting depth"));
    let nested_blocks = format!("{}print(1);{}", "if (true) {".repeat(200), "}".repeat(200));
    assert!(run(&nested_blocks)
        .unwrap_err()
        .contains("maximum nesting depth"));
}

#[test]
fn json_roundtrips_hindi_escapes_surrogates_and_utf8() {
    use crate::interop::{json_to_value, value_to_json};
    use crate::value::Value;

    assert_eq!(
        json_to_value(r#""\u0939\u093f\u0902\u0926\u0940""#).unwrap(),
        Value::String("हिंदी".to_string())
    );
    assert_eq!(
        json_to_value(r#""\uD83D\uDE00""#).unwrap(),
        Value::String("😀".to_string())
    );
    assert_eq!(
        json_to_value("\"नमस्ते\tदुनिया\"").unwrap_err(),
        "unescaped control character in JSON string"
    );
    assert_eq!(
        json_to_value(r#""नमस्ते\tदुनिया""#).unwrap(),
        Value::String("नमस्ते\tदुनिया".to_string())
    );
    let encoded =
        value_to_json(&Value::String("a\tb\rc\nd\u{08}\u{0C}\u{01}".to_string())).unwrap();
    assert_eq!(encoded, r#""a\tb\rc\nd\b\f\u0001""#);
    assert_eq!(
        json_to_value(&encoded).unwrap(),
        Value::String("a\tb\rc\nd\u{08}\u{0C}\u{01}".to_string())
    );
}

#[test]
fn loads_classes_and_interfaces_from_imported_module() {
    let dir = std::env::temp_dir().join("maya_test_imported_class");
    let _ = std::fs::create_dir_all(&dir);
    let mod_path = dir.join("shapes.maya");
    std::fs::write(
        &mod_path,
        "interface HasVal { def val(): int; }\nclass Box implements HasVal { def init(v: int) { this.v = v; } def val(): int { return this.v; } }\n",
    )
    .unwrap();
    let main_path = dir.join("main.maya");
    let source = "import shapes;\nb = new Box(7);\nprint(b.val());\n";
    let out = run_file(&main_path, source).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out, "7\n");
}

#[test]
fn preserves_output_printed_before_runtime_error() {
    let (out, res) = crate::run_source_with_output(
        "print(\"before\"); x = 1 / 0;",
        &crate::RuntimeConfig::default(),
    );
    assert_eq!(out, "before\n");
    assert!(res.unwrap_err().contains("division by zero"));

    let (vm_out, vm_res) = crate::run_vm_with_output(
        "print(\"vm_before\"); x = 1 / 0;",
        &crate::RuntimeConfig::default(),
    );
    assert_eq!(vm_out, "vm_before\n");
    assert!(vm_res.unwrap_err().contains("division by zero"));
}

#[test]
fn naam_can_be_used_as_variable() {
    assert_eq!(run(r#"नाम = "विधु"; दर्शय(नाम);"#).unwrap(), "विधु\n");
}

#[test]
fn run_file_handles_bare_filename_without_dot_slash() {
    let out = run_file(std::path::Path::new("test.maya"), "print(1);").unwrap();
    assert_eq!(out, "1\n");
}

#[test]
fn supports_math_sqrt_pow_floor_random_and_time() {
    let source = r#"
        import math;
        import time;
        print(math.sqrt(16), math.pow(2, 5), math.floor(3.9));
        r = math.random();
        print(r >= 0.0 && r < 1.0);
        print(time.now_secs() > 0, time.now_ms() > 0);
    "#;
    assert_eq!(run(source).unwrap(), "4 32 3\ntrue\ntrue true\n");
}

#[test]
fn io_module_requires_allow_interop_and_reads_writes_files() {
    assert!(run(r#"import io; print(io.exists("Cargo.toml"));"#)
        .unwrap_err()
        .contains("disabled in sandbox mode"));
    let path = std::env::temp_dir()
        .join("maya_io_test.txt")
        .to_string_lossy()
        .replace('\\', "/");
    let source = format!(
        "import io;\nio.write(\"{path}\", \"नमस्ते MAYA\");\nprint(io.exists(\"{path}\"), io.read(\"{path}\"));\n"
    );
    let config = crate::RuntimeConfig {
        allow_interop: true,
        ..crate::RuntimeConfig::default()
    };
    let out = crate::run_source(&source, &config).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(out, "true नमस्ते MAYA\n");
}

#[test]
fn supports_complete_hindi_logical_ops_init_and_boolean_output() {
    let source = r#"
        दर्शय(सत्य और असत्य, सत्य या असत्य, नहीं असत्य);
        वर्ग डिब्बा {
            फलनम् आरंभ(मान: पूर्णांक) {
                स्व.मान = मान;
            }
            फलनम् पढ़ा(): पूर्णांक {
                प्रत्यर्पय स्व.मान;
            }
        }
        ड = नव डिब्बा(77);
        दर्शय(ड.पढ़ा());
    "#;
    assert_eq!(run(source).unwrap(), "असत्य सत्य सत्य\n77\n");
}

#[test]
fn vm_and_interpreter_agree_on_max_call_depth() {
    let source = "def sum_to(int n): int {\n    if (n <= 0) { return 0; }\n    return n + sum_to(n - 1);\n}\nprint(sum_to(500));\n";
    let config = crate::RuntimeConfig::default();
    assert_eq!(
        run(source).unwrap_err(),
        "line 3: maximum function call depth (256) exceeded"
    );
    assert_eq!(
        crate::run_vm(source, &config).unwrap_err(),
        "line 3: maximum function call depth (256) exceeded"
    );

    let deep = "def sum_to(int n): int {\n    if (n <= 0) { return 0; }\n    return n + sum_to(n - 1);\n}\nprint(sum_to(5000));\n";
    let deep_cfg = crate::RuntimeConfig {
        max_steps: 200_000,
        max_call_depth: 5_001,
        ..crate::RuntimeConfig::default()
    };
    assert_eq!(crate::run_vm(deep, &deep_cfg).unwrap(), "12502500\n");
}

#[test]
fn supports_dict_literals_and_indexing() {
    let source = r#"
        d = {"naam": "Vidhu", "age": 20};
        print(d["naam"], d["age"], len(d));
        d["age"] = 21;
        print(d["age"]);
        empty = {};
        print(empty, len(empty));
    "#;
    assert_eq!(run(source).unwrap(), "Vidhu 20 2\n21\n{} 0\n");
}

#[test]
fn supports_for_in_loops_english_and_hindi() {
    let source = r#"
        total = 0;
        for (x in [10, 20, 30]) {
            total += x;
        }
        print(total);
        प्रत्येक (अक्षर में "कखग") {
            दर्शय(अक्षर);
        }
    "#;
    assert_eq!(run(source).unwrap(), "60\nक\nख\nग\n");
}

#[test]
fn supports_try_catch_and_throw() {
    let source = r#"
        try {
            x = 1 / 0;
        } catch (err) {
            print("caught:", err);
        }
        प्रयास {
            फेंक "समस्या";
        } पकड़ (त्रुटि) {
            दर्शय("पकड़ा:", त्रुटि);
        }
    "#;
    assert_eq!(
        run(source).unwrap(),
        "caught: line 3: division by zero\nपकड़ा: line 8: समस्या\n"
    );
}

#[test]
fn supports_do_while_loops() {
    let source = r#"
        n = 0;
        do {
            print(n);
            n += 1;
        } while (n < 3);
        do {
            print("once");
        } while (false);
    "#;
    assert_eq!(run(source).unwrap(), "0\n1\n2\nonce\n");
}

#[test]
fn supports_nested_member_assignment_chained_calls_and_shared_objects() {
    let source = r#"
        class Inner {
            def init(v: int) { this.v = v; }
            def get(): int { return this.v; }
        }
        class Outer {
            def init(v: int) { this.p = new Inner(v); }
            def read(): int { return this.p.get(); }
        }
        a = new Outer(1);
        b = a;
        b.p.v = 5;
        print(a.p.v, b.read());
        print(a == b);
    "#;
    assert_eq!(run(source).unwrap(), "5 5\ntrue\n");
}

#[test]
fn supports_super_calls_and_private_fields() {
    let source = r#"
        class Base {
            private pin;
            def init(p: int) { this.pin = p; }
            def get_pin(): int { return this.pin; }
        }
        class Child extends Base {
            def init(p: int) { super.init(p); }
            def read(): int { return super.get_pin(); }
        }
        c = new Child(42);
        print(c.read());
    "#;
    assert_eq!(run(source).unwrap(), "42\n");
    assert!(run(r#"
        class Box {
            private secret;
            def init(v: int) { this.secret = v; }
        }
        b = new Box(9);
        print(b.secret);
        "#)
    .unwrap_err()
    .contains("is private"));
}

#[test]
fn compiles_and_executes_bytecode_on_vm() {
    let source = r#"
        def twice(n: int): int { return n * 2; }
        total = 0;
        for (i = 0; i < 5; i = i + 1) {
            if (i == 2) { continue; }
            total = total + i;
        }
        print(1 + 2, twice(total));
    "#;
    let chunk = crate::compile_source(source).unwrap();
    assert!(chunk.disassemble().contains("Push(Integer(3))"));
    assert!(chunk.disassemble().contains("fn twice(n):"));
    let out = crate::run_vm(source, &crate::RuntimeConfig::default()).unwrap();
    assert_eq!(out, "3 16\n");
}

#[test]
fn runs_typed_functions_without_indentation_rules() {
    let source = "def add(int a, int b) {return a + b;}\nprint(add(2, 3));\n";
    assert_eq!(run(source).unwrap(), "5\n");
}

#[test]
fn stores_function_result_in_variable_before_printing() {
    let source = "def add(int a, int b) {return a + b;}\nlet result = add(2, 3);\nprint(result);\n";
    assert_eq!(run(source).unwrap(), "5\n");
}

#[test]
fn plain_assignment_creates_then_updates_variables() {
    let source = "count = 0;\ncount = count + 1;\nprint(count);\n";
    assert_eq!(run(source).unwrap(), "1\n");
}

#[test]
fn imports_builtin_math_module() {
    let source = "import math;\nprint(math.max(math.abs(-3), 2));\n";
    assert_eq!(run(source).unwrap(), "3\n");
}

#[test]
fn fits_and_predicts_single_feature_linear_regression() {
    let source = "import ml;\nlet model = ml.fit([1.0, 2.0, 3.0], [3.0, 5.0, 7.0]);\nprint(ml.predict(model, 4.0));\n";
    let prediction = run(source).unwrap().trim().parse::<f64>().unwrap();
    assert!((prediction - 9.0).abs() < 1e-10);
}

#[test]
fn runs_numpy_and_linear_regression_compatibility_example() {
    let source = r#"
import numpy as np;
from sklearn.linear_model import LinearRegression;
X = np.array([[1], [2], [3], [4], [5]]);
y = np.array([2, 4, 6, 8, 10]);
model = LinearRegression();
model.fit(X, y);
prediction = model.predict([[6]]);
print("Slope:", model.coef_[0]);
print("Intercept:", model.intercept_);
print("Prediction:", prediction[0]);
print("R2 Score:", model.score(X, y));
"#;
    let output = run(source).unwrap();
    let results = output
        .lines()
        .map(|line| line.split_once(": ").unwrap().1.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(results.len(), 4);
    for (actual, expected) in results.iter().zip([2.0, 0.0, 12.0, 1.0]) {
        assert!((actual - expected).abs() < 1e-10);
    }
}

#[test]
fn fits_multi_feature_linear_regression() {
    let source = r#"
import numpy as np;
from sklearn.linear_model import LinearRegression;
X = np.array([[1, 0], [0, 1], [1, 1], [2, 1]]);
y = np.array([4, 3, 6, 9]);
model = LinearRegression();
model.fit(X, y);
prediction = model.predict([[3, 4]]);
print(model.coef_[0], model.coef_[1], model.intercept_);
print(prediction[0]);
print(model.score(X, y));
"#;
    let output = run(source).unwrap();
    let mut lines = output.lines();
    let coefficients = lines
        .next()
        .unwrap()
        .split_whitespace()
        .map(|value| value.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(coefficients.len(), 3);
    for (actual, expected) in coefficients.iter().zip([3.0, 2.0, 1.0]) {
        assert!((actual - expected).abs() < 1e-10);
    }
    assert!((lines.next().unwrap().parse::<f64>().unwrap() - 18.0).abs() < 1e-10);
    assert!((lines.next().unwrap().parse::<f64>().unwrap() - 1.0).abs() < 1e-10);
}

#[test]
fn rejects_rank_deficient_regression_features() {
    let source = r#"
import numpy as np;
from sklearn.linear_model import LinearRegression;
X = np.array([[1, 1], [2, 2], [3, 3]]);
y = np.array([2, 4, 6]);
model = LinearRegression();
model.fit(X, y);
"#;
    assert!(run(source)
        .unwrap_err()
        .contains("linearly dependent features"));
}

#[test]
fn numpy_array_statistics_and_matrix_operations_work() {
    let source = r#"
import numpy as np;
values = np.array([1, 2, 3]);
matrix = np.array([[1, 2], [3, 4]]);
print(np.shape(values));
print(np.sum(values));
print(np.mean(values));
print(np.min(values), np.max(values));
print(np.dot(values, values));
print(np.dot(matrix, [5, 6]));
print(np.transpose(matrix));
"#;
    assert_eq!(
        run(source).unwrap(),
        "[3]\n6\n2\n1 3\n14\n[17, 39]\n[[1, 3], [2, 4]]\n"
    );
}

#[test]
fn numpy_standard_deviation_is_population_standard_deviation() {
    let source = "import numpy as np;\nprint(np.std([1, 2, 3]));\n";
    let result = run(source).unwrap().trim().parse::<f64>().unwrap();
    assert!((result - (2.0_f64 / 3.0).sqrt()).abs() < 1e-12);
}

#[test]
fn numpy_array_rejects_ragged_dimensions() {
    let source = "import numpy as np;\nvalues = np.array([[1], [2, 3]]);\n";
    assert!(run(source)
        .unwrap_err()
        .contains("ragged arrays are unsupported"));
}

#[test]
fn knn_classifier_fits_predicts_and_scores() {
    let source = r#"
import numpy as np;
from sklearn.neighbors import KNeighborsClassifier;
X = np.array([[0], [1], [2], [3]]);
y = np.array(["cold", "cold", "hot", "hot"]);
model = KNeighborsClassifier(3);
model.fit(X, y);
prediction = model.predict([[0], [3]]);
print(prediction[0], prediction[1]);
print(model.score([[0], [3]], ["cold", "hot"]));
"#;
    assert_eq!(run(source).unwrap(), "cold hot\n1\n");
}

#[test]
fn knn_classifier_rejects_neighbors_above_training_count() {
    let source = r#"
from sklearn.neighbors import KNeighborsClassifier;
model = KNeighborsClassifier(3);
model.fit([[0], [1]], ["left", "right"]);
"#;
    assert!(run(source)
        .unwrap_err()
        .contains("cannot exceed the number of training rows"));
}

#[test]
fn knn_classifier_requires_fit_before_prediction() {
    let source = r#"
from sklearn.neighbors import KNeighborsClassifier;
model = KNeighborsClassifier(1);
model.predict([[0]]);
"#;
    assert!(run(source)
        .unwrap_err()
        .contains("must be fitted before predict"));
}

#[test]
fn logistic_regression_fits_predicts_and_scores_binary_labels() {
    let source = r#"
import numpy as np;
from sklearn.linear_model import LogisticRegression;
X = np.array([[-2], [-1], [1], [2]]);
y = np.array(["no", "no", "yes", "yes"]);
model = LogisticRegression();
model.fit(X, y);
prediction = model.predict([[-1.5], [1.5]]);
probabilities = model.predict_proba([[0]]);
print(prediction[0], prediction[1]);
print(model.score(X, y));
print(probabilities[0][0] + probabilities[0][1]);
print(model.classes_[0], model.classes_[1]);
"#;
    assert_eq!(run(source).unwrap(), "no yes\n1\n1\nno yes\n");
}

#[test]
fn logistic_regression_rejects_non_binary_labels() {
    let source = r#"
from sklearn.linear_model import LogisticRegression;
model = LogisticRegression();
model.fit([[0], [1], [2]], ["a", "b", "c"]);
"#;
    assert!(run(source)
        .unwrap_err()
        .contains("currently supports exactly two classes"));
}

#[test]
fn gaussian_naive_bayes_fits_predicts_and_returns_probabilities() {
    let source = r#"
import numpy as np;
from sklearn.naive_bayes import GaussianNB;
X = np.array([[1], [1.2], [4], [4.2]]);
y = np.array(["A", "A", "B", "B"]);
model = GaussianNB();
model.fit(X, y);
prediction = model.predict([[1.1], [4.1]]);
probabilities = model.predict_proba([[1.1]]);
print(prediction[0], prediction[1]);
print(model.score(X, y));
print(probabilities[0][0] + probabilities[0][1]);
print(model.classes_[0], model.classes_[1]);
"#;
    assert_eq!(run(source).unwrap(), "A B\n1\n1\nA B\n");
}

#[test]
fn gaussian_naive_bayes_requires_multiple_classes() {
    let source = r#"
from sklearn.naive_bayes import GaussianNB;
model = GaussianNB();
model.fit([[0], [1]], ["same", "same"]);
"#;
    assert!(run(source)
        .unwrap_err()
        .contains("requires at least two classes"));
}

#[test]
fn gaussian_naive_bayes_supports_more_than_two_classes() {
    let source = r#"
from sklearn.naive_bayes import GaussianNB;
model = GaussianNB();
model.fit([[0], [1], [10], [11], [20], [21]], ["a", "a", "b", "b", "c", "c"]);
prediction = model.predict([[0.5], [10.5], [20.5]]);
print(prediction[0], prediction[1], prediction[2]);
"#;
    assert_eq!(run(source).unwrap(), "a b c\n");
}

#[test]
fn linear_regression_rejects_constant_x_values() {
    let source = "import ml;\nlet model = ml.fit([2.0, 2.0], [1.0, 3.0]);\n";
    assert!(run(source)
        .unwrap_err()
        .contains("ml.fit requires varying x values"));
}

#[test]
fn imports_project_local_maya_module() {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("maya-import-test-{unique}"));
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("utils.maya"),
        "def add(int a, int b) {return a + b;}\n",
    )
    .unwrap();
    let result = run_file(
        &root.join("main.maya"),
        "import utils;\nprint(utils.add(4, 5));\n",
    );
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(result.unwrap(), "9\n");
}

#[test]
fn requires_semicolons_after_simple_statements() {
    assert!(run("print(4)\n")
        .unwrap_err()
        .contains("expected ';' after print statement"));
}

#[test]
fn reports_division_by_zero() {
    assert_eq!(
        run("print(4 / 0);\n").unwrap_err(),
        "line 1: division by zero"
    );
}

#[test]
fn rejects_unclosed_blocks() {
    let source = "while (true) {\n    print(1);\n";
    assert!(run(source).unwrap_err().contains("expected '}'"));
}

#[test]
fn stops_non_terminating_programs() {
    let source = "while (true) {\n    print(1);\n}\n";
    assert!(run(source).unwrap_err().contains("statement limit"));
}
