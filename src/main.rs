use std::collections::HashMap;
use std::env;
use std::fmt::Write as FmtWrite;
use std::fs;
use std::process;

const MAX_STEPS: usize = 100_000;

const RESERVED_KEYWORDS: &[&str] = &[
    "abstract",
    "alignas",
    "alignof",
    "assert",
    "auto",
    "bool",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "constexpr",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "exports",
    "extends",
    "extern",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "inline",
    "instanceof",
    "int",
    "interface",
    "long",
    "module",
    "native",
    "new",
    "non-sealed",
    "nullptr",
    "open",
    "opens",
    "package",
    "permits",
    "private",
    "protected",
    "provides",
    "public",
    "record",
    "register",
    "requires",
    "restrict",
    "return",
    "sealed",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "strictfp",
    "struct",
    "super",
    "switch",
    "synchronized",
    "this",
    "thread_local",
    "throw",
    "throws",
    "to",
    "transient",
    "transitive",
    "try",
    "typedef",
    "typeof",
    "typeof_unqual",
    "union",
    "unsigned",
    "uses",
    "var",
    "void",
    "volatile",
    "when",
    "while",
    "with",
    "yield",
    "_",
    "_Alignas",
    "_Alignof",
    "_Atomic",
    "_BitInt",
    "_Bool",
    "_Complex",
    "_Decimal32",
    "_Decimal64",
    "_Decimal128",
    "_Generic",
    "_Imaginary",
    "_Noreturn",
    "_Static_assert",
    "_Thread_local",
    "true",
    "false",
];

fn is_reserved_keyword(word: &str) -> bool {
    RESERVED_KEYWORDS.contains(&word)
}

#[derive(Clone, Debug, PartialEq)]
enum TokenKind {
    Identifier(String),
    ReservedKeyword(String),
    Number(i64),
    Null,
    Let,
    While,
    Print,
    True,
    False,
    Plus,
    Minus,
    Star,
    Slash,
    Equal,
    EqualEqual,
    BangEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    Semicolon,
    Eof,
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokenKind,
    line: usize,
    column: usize,
}

fn lex(source: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();

    for (line_index, line) in source.lines().enumerate() {
        let line_number = line_index + 1;
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            if ch.is_whitespace() {
                i += 1;
                continue;
            }
            if ch == '#' || (ch == '/' && chars.get(i + 1) == Some(&'/')) {
                break;
            }

            let column = i + 1;
            let single = match ch {
                '+' => Some(TokenKind::Plus),
                '-' => Some(TokenKind::Minus),
                '*' => Some(TokenKind::Star),
                '/' => Some(TokenKind::Slash),
                '(' => Some(TokenKind::LeftParen),
                ')' => Some(TokenKind::RightParen),
                '{' => Some(TokenKind::LeftBrace),
                '}' => Some(TokenKind::RightBrace),
                ';' => Some(TokenKind::Semicolon),
                '=' if chars.get(i + 1) == Some(&'=') => {
                    i += 1;
                    Some(TokenKind::EqualEqual)
                }
                '=' => Some(TokenKind::Equal),
                '!' if chars.get(i + 1) == Some(&'=') => {
                    i += 1;
                    Some(TokenKind::BangEqual)
                }
                '<' if chars.get(i + 1) == Some(&'=') => {
                    i += 1;
                    Some(TokenKind::LessEqual)
                }
                '<' => Some(TokenKind::Less),
                '>' if chars.get(i + 1) == Some(&'=') => {
                    i += 1;
                    Some(TokenKind::GreaterEqual)
                }
                '>' => Some(TokenKind::Greater),
                _ => None,
            };

            if let Some(kind) = single {
                tokens.push(Token {
                    kind,
                    line: line_number,
                    column,
                });
                i += 1;
                continue;
            }

            if ch.is_ascii_digit() {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                let number = text.parse::<i64>().map_err(|_| {
                    format!("line {line_number}, column {column}: integer is out of range")
                })?;
                tokens.push(Token {
                    kind: TokenKind::Number(number),
                    line: line_number,
                    column,
                });
                continue;
            }

            if ch == '_' || ch.is_alphabetic() {
                let start = i;
                i += 1;
                while i < chars.len() && (chars[i] == '_' || chars[i].is_alphanumeric()) {
                    i += 1;
                }
                let mut name: String = chars[start..i].iter().collect();
                if name == "non"
                    && chars.get(i..).map_or(false, |suffix| {
                        suffix.starts_with(&['-', 's', 'e', 'a', 'l', 'e', 'd'])
                    })
                    && chars
                        .get(i + 7)
                        .map_or(true, |next| !next.is_alphanumeric() && *next != '_')
                {
                    name.push_str("-sealed");
                    i += 7;
                }
                let kind = match name.as_str() {
                    "let" => TokenKind::Let,
                    "while" => TokenKind::While,
                    "print" => TokenKind::Print,
                    "true" => TokenKind::True,
                    "false" => TokenKind::False,
                    "null" => TokenKind::Null,
                    _ if is_reserved_keyword(&name) => TokenKind::ReservedKeyword(name),
                    _ => TokenKind::Identifier(name),
                };
                tokens.push(Token {
                    kind,
                    line: line_number,
                    column,
                });
                continue;
            }

            return Err(format!(
                "line {line_number}, column {column}: unexpected character '{ch}'"
            ));
        }

    }

    let last_line = source.lines().count().max(1);
    tokens.push(Token {
        kind: TokenKind::Eof,
        line: last_line,
        column: 1,
    });
    Ok(tokens)
}

#[derive(Clone, Debug)]
enum Expr {
    Integer(i64),
    Boolean(bool),
    Variable(String),
    UnaryMinus(Box<Expr>),
    Binary(Box<Expr>, BinaryOp, Box<Expr>),
}

#[derive(Clone, Copy, Debug)]
enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

#[derive(Clone, Debug)]
enum Stmt {
    Let(String, Expr),
    Assign(String, Expr),
    Print(Expr),
    While(Expr, Vec<Stmt>),
}

struct Parser {
    tokens: Vec<Token>,
    current: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, current: 0 }
    }

    fn parse(&mut self) -> Result<Vec<Stmt>, String> {
        self.parse_statements(false)
    }

    fn parse_statements(&mut self, in_block: bool) -> Result<Vec<Stmt>, String> {
        let mut statements = Vec::new();
        loop {
            match self.peek().kind.clone() {
                TokenKind::Eof if !in_block => return Ok(statements),
                TokenKind::RightBrace if in_block => {
                    self.advance();
                    return Ok(statements);
                }
                TokenKind::Eof => return Err(self.error("expected '}' to close block")),
                TokenKind::RightBrace => return Err(self.error("unexpected '}'")),
                _ => statements.push(self.statement()?),
            }
        }
    }

    fn statement(&mut self) -> Result<Stmt, String> {
        match self.peek().kind.clone() {
            TokenKind::Let => {
                self.advance();
                let name = self.identifier("expected a variable name after 'let'")?;
                self.consume(TokenKind::Equal, "expected '=' after variable name")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after variable declaration")?;
                Ok(Stmt::Let(name, value))
            }
            TokenKind::Print => {
                self.advance();
                self.consume(TokenKind::LeftParen, "expected '(' after 'print'")?;
                let value = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')' after print value")?;
                self.consume(TokenKind::Semicolon, "expected ';' after print statement")?;
                Ok(Stmt::Print(value))
            }
            TokenKind::While => {
                self.advance();
                self.consume(TokenKind::LeftParen, "expected '(' after 'while'")?;
                let condition = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')' after while condition")?;
                self.consume(TokenKind::LeftBrace, "expected '{' before while block")?;
                let body = self.parse_statements(true)?;
                if body.is_empty() {
                    return Err(self.error("while block cannot be empty"));
                }
                Ok(Stmt::While(condition, body))
            }
            TokenKind::Identifier(name) if self.peek_next_is_equal() => {
                self.advance();
                self.consume(TokenKind::Equal, "expected '='")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after assignment")?;
                Ok(Stmt::Assign(name, value))
            }
            TokenKind::ReservedKeyword(name) => Err(self.error(&format!(
                "keyword '{name}' is recognized but not implemented yet"
            ))),
            TokenKind::Null => Err(self.error("null literal is recognized but not implemented yet")),
            _ => Err(self.error("expected 'let', 'print', 'while', or variable assignment")),
        }
    }

    fn expression(&mut self) -> Result<Expr, String> {
        self.comparison()
    }

    fn comparison(&mut self) -> Result<Expr, String> {
        let mut expr = self.addition()?;
        let op = match self.peek().kind.clone() {
            TokenKind::EqualEqual => Some(BinaryOp::Equal),
            TokenKind::BangEqual => Some(BinaryOp::NotEqual),
            TokenKind::Less => Some(BinaryOp::Less),
            TokenKind::LessEqual => Some(BinaryOp::LessEqual),
            TokenKind::Greater => Some(BinaryOp::Greater),
            TokenKind::GreaterEqual => Some(BinaryOp::GreaterEqual),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            expr = Expr::Binary(Box::new(expr), op, Box::new(self.addition()?));
        }
        Ok(expr)
    }

    fn addition(&mut self) -> Result<Expr, String> {
        let mut expr = self.multiplication()?;
        loop {
            let op = match self.peek().kind.clone() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Subtract,
                _ => break,
            };
            self.advance();
            expr = Expr::Binary(Box::new(expr), op, Box::new(self.multiplication()?));
        }
        Ok(expr)
    }

    fn multiplication(&mut self) -> Result<Expr, String> {
        let mut expr = self.unary()?;
        loop {
            let op = match self.peek().kind.clone() {
                TokenKind::Star => BinaryOp::Multiply,
                TokenKind::Slash => BinaryOp::Divide,
                _ => break,
            };
            self.advance();
            expr = Expr::Binary(Box::new(expr), op, Box::new(self.unary()?));
        }
        Ok(expr)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if self.matches(&TokenKind::Minus) {
            return Ok(Expr::UnaryMinus(Box::new(self.unary()?)));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, String> {
        let token = self.advance().clone();
        match token.kind {
            TokenKind::Number(value) => Ok(Expr::Integer(value)),
            TokenKind::True => Ok(Expr::Boolean(true)),
            TokenKind::False => Ok(Expr::Boolean(false)),
            TokenKind::Null => Err(format!(
                "line {}, column {}: null literal is recognized but not implemented yet",
                token.line, token.column
            )),
            TokenKind::Identifier(name) => Ok(Expr::Variable(name)),
            TokenKind::ReservedKeyword(name) => Err(format!(
                "line {}, column {}: keyword '{name}' is recognized but not implemented yet",
                token.line, token.column
            )),
            TokenKind::LeftParen => {
                let expr = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')' after expression")?;
                Ok(expr)
            }
            _ => Err(format!(
                "line {}, column {}: expected an expression",
                token.line, token.column
            )),
        }
    }

    fn identifier(&mut self, message: &str) -> Result<String, String> {
        let token = self.advance().clone();
        match token.kind {
            TokenKind::Identifier(name) => Ok(name),
            TokenKind::ReservedKeyword(name) => Err(format!(
                "line {}, column {}: keyword '{name}' is recognized but not implemented yet",
                token.line, token.column
            )),
            _ => Err(self.error(message)),
        }
    }

    fn consume(&mut self, expected: TokenKind, message: &str) -> Result<(), String> {
        if self.peek().kind == expected {
            self.advance();
            Ok(())
        } else {
            Err(self.error(message))
        }
    }

    fn matches(&mut self, expected: &TokenKind) -> bool {
        if &self.peek().kind == expected {
            self.advance();
            true
        } else {
            false
        }
    }

    fn peek_next_is_equal(&self) -> bool {
        self.tokens
            .get(self.current + 1)
            .is_some_and(|token| token.kind == TokenKind::Equal)
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.current]
    }

    fn advance(&mut self) -> &Token {
        let index = self.current;
        if self.tokens[index].kind != TokenKind::Eof {
            self.current += 1;
        }
        &self.tokens[index]
    }

    fn error(&self, message: &str) -> String {
        let token = self.peek();
        format!("line {}, column {}: {message}", token.line, token.column)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Integer(i64),
    Boolean(bool),
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Integer(value) => write!(f, "{value}"),
            Value::Boolean(value) => write!(f, "{value}"),
        }
    }
}

fn execute(statements: &[Stmt]) -> Result<String, String> {
    let mut variables = HashMap::new();
    let mut output = String::new();
    let mut steps_left = MAX_STEPS;
    execute_statements(statements, &mut variables, &mut output, &mut steps_left)?;
    Ok(output)
}

fn execute_statements(
    statements: &[Stmt],
    variables: &mut HashMap<String, Value>,
    output: &mut String,
    steps_left: &mut usize,
) -> Result<(), String> {
    for statement in statements {
        if *steps_left == 0 {
            return Err(format!(
                "execution stopped after reaching the {MAX_STEPS}-statement limit"
            ));
        }
        *steps_left -= 1;

        match statement {
            Stmt::Let(name, expr) => {
                let value = evaluate(expr, variables)?;
                variables.insert(name.clone(), value);
            }
            Stmt::Assign(name, expr) => {
                if !variables.contains_key(name) {
                    return Err(format!("cannot assign to undefined variable '{name}'"));
                }
                let value = evaluate(expr, variables)?;
                variables.insert(name.clone(), value);
            }
            Stmt::Print(expr) => {
                writeln!(output, "{}", evaluate(expr, variables)?)
                    .expect("writing to a String cannot fail");
            }
            Stmt::While(condition, body) => {
                while truthy(evaluate(condition, variables)?)? {
                    execute_statements(body, variables, output, steps_left)?;
                }
            }
        }
    }
    Ok(())
}

fn truthy(value: Value) -> Result<bool, String> {
    match value {
        Value::Boolean(value) => Ok(value),
        _ => Err("while condition must be a boolean".to_string()),
    }
}

fn evaluate(expr: &Expr, variables: &HashMap<String, Value>) -> Result<Value, String> {
    match expr {
        Expr::Integer(value) => Ok(Value::Integer(*value)),
        Expr::Boolean(value) => Ok(Value::Boolean(*value)),
        Expr::Variable(name) => variables
            .get(name)
            .copied()
            .ok_or_else(|| format!("undefined variable '{name}'")),
        Expr::UnaryMinus(expr) => match evaluate(expr, variables)? {
            Value::Integer(value) => value
                .checked_neg()
                .map(Value::Integer)
                .ok_or_else(|| "integer overflow".to_string()),
            Value::Boolean(_) => Err("unary '-' requires an integer".to_string()),
        },
        Expr::Binary(left, op, right) => {
            let left = evaluate(left, variables)?;
            let right = evaluate(right, variables)?;
            evaluate_binary(left, *op, right)
        }
    }
}

fn evaluate_binary(left: Value, op: BinaryOp, right: Value) -> Result<Value, String> {
    use BinaryOp::*;
    match (left, op, right) {
        (Value::Integer(a), Add, Value::Integer(b)) => checked(a.checked_add(b)),
        (Value::Integer(a), Subtract, Value::Integer(b)) => checked(a.checked_sub(b)),
        (Value::Integer(a), Multiply, Value::Integer(b)) => checked(a.checked_mul(b)),
        (Value::Integer(_), Divide, Value::Integer(0)) => Err("division by zero".to_string()),
        (Value::Integer(a), Divide, Value::Integer(b)) => checked(a.checked_div(b)),
        (Value::Integer(a), Equal, Value::Integer(b)) => Ok(Value::Boolean(a == b)),
        (Value::Boolean(a), Equal, Value::Boolean(b)) => Ok(Value::Boolean(a == b)),
        (Value::Integer(a), NotEqual, Value::Integer(b)) => Ok(Value::Boolean(a != b)),
        (Value::Boolean(a), NotEqual, Value::Boolean(b)) => Ok(Value::Boolean(a != b)),
        (Value::Integer(a), Less, Value::Integer(b)) => Ok(Value::Boolean(a < b)),
        (Value::Integer(a), LessEqual, Value::Integer(b)) => Ok(Value::Boolean(a <= b)),
        (Value::Integer(a), Greater, Value::Integer(b)) => Ok(Value::Boolean(a > b)),
        (Value::Integer(a), GreaterEqual, Value::Integer(b)) => Ok(Value::Boolean(a >= b)),
        _ => Err("operator cannot be used with these value types".to_string()),
    }
}

fn checked(value: Option<i64>) -> Result<Value, String> {
    value
        .map(Value::Integer)
        .ok_or_else(|| "integer overflow".to_string())
}

fn run(source: &str) -> Result<String, String> {
    let tokens = lex(source)?;
    let statements = Parser::new(tokens).parse()?;
    execute(&statements)
}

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
    match run(&source) {
        Ok(output) => print!("{output}"),
        Err(error) => {
            eprintln!("{error}");
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_reserved_keyword, lex, run, TokenKind, RESERVED_KEYWORDS};

    #[test]
    fn runs_braced_while_loop_with_semicolons() {
        let source = "let count = 0;\nwhile (count < 3) {\n    print(count);\n    count = count + 1;\n}\n";
        assert_eq!(run(source).unwrap(), "0\n1\n2\n");
    }

    #[test]
    fn lexer_recognizes_c_and_java_keywords() {
        for word in RESERVED_KEYWORDS {
            assert!(is_reserved_keyword(word));
            let token = lex(word).unwrap().remove(0);
            let expected = match *word {
                "while" => TokenKind::While,
                "true" => TokenKind::True,
                "false" => TokenKind::False,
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
        assert!(run("print(null);")
            .unwrap_err()
            .contains("null literal is recognized but not implemented yet"));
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
            "division by zero"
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
        assert!(run(source)
            .unwrap_err()
            .contains("statement limit"));
    }
}
