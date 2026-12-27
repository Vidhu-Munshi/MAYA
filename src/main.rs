use std::collections::{HashMap, HashSet};
use std::env;
use std::fmt::Write as FmtWrite;
use std::fs;
use std::path::{Path, PathBuf};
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
    Float(f64),
    Null,
    Import,
    Def,
    Return,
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
    LeftBracket,
    RightBracket,
    Comma,
    Dot,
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
                '[' => Some(TokenKind::LeftBracket),
                ']' => Some(TokenKind::RightBracket),
                ',' => Some(TokenKind::Comma),
                '.' => Some(TokenKind::Dot),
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
                if chars.get(i) == Some(&'.')
                    && chars.get(i + 1).is_some_and(|next| next.is_ascii_digit())
                {
                    i += 1;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    let text: String = chars[start..i].iter().collect();
                    let number = text.parse::<f64>().map_err(|_| {
                        format!("line {line_number}, column {column}: invalid float")
                    })?;
                    if !number.is_finite() {
                        return Err(format!(
                            "line {line_number}, column {column}: float is out of range"
                        ));
                    }
                    tokens.push(Token {
                        kind: TokenKind::Float(number),
                        line: line_number,
                        column,
                    });
                    continue;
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
                    "import" => TokenKind::Import,
                    "def" => TokenKind::Def,
                    "return" => TokenKind::Return,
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
    Float(f64),
    Boolean(bool),
    Variable(String),
    Call(String, Vec<Expr>),
    List(Vec<Expr>),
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
    Return(Expr),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ValueType {
    Integer,
    Float,
    Boolean,
}

#[derive(Clone, Debug, PartialEq)]
struct LinearModel {
    slope: f64,
    intercept: f64,
}

#[derive(Clone, Debug)]
struct Function {
    parameters: Vec<(String, ValueType)>,
    body: Vec<Stmt>,
    module: Option<String>,
}

#[derive(Debug)]
struct Program {
    imports: Vec<String>,
    functions: HashMap<String, Function>,
    statements: Vec<Stmt>,
}

struct Parser {
    tokens: Vec<Token>,
    current: usize,
    in_function: bool,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            current: 0,
            in_function: false,
        }
    }

    fn parse(&mut self) -> Result<Program, String> {
        let mut program = Program {
            imports: Vec::new(),
            functions: HashMap::new(),
            statements: Vec::new(),
        };
        let mut code_started = false;
        while !matches!(&self.peek().kind, TokenKind::Eof) {
            match self.peek().kind.clone() {
                TokenKind::Import if !code_started => {
                    program.imports.push(self.import_declaration()?)
                }
                TokenKind::Import => {
                    return Err(self.error("imports must appear before declarations and code"))
                }
                TokenKind::Def => {
                    code_started = true;
                    let (name, function) = self.function_declaration()?;
                    if program.functions.insert(name.clone(), function).is_some() {
                        return Err(self.error(&format!("function '{name}' is already defined")));
                    }
                }
                _ => {
                    code_started = true;
                    program.statements.push(self.statement()?);
                }
            }
        }
        Ok(program)
    }

    fn import_declaration(&mut self) -> Result<String, String> {
        self.advance();
        let module = self.identifier("expected a module name after 'import'")?;
        self.consume(TokenKind::Semicolon, "expected ';' after import")?;
        Ok(module)
    }

    fn function_declaration(&mut self) -> Result<(String, Function), String> {
        self.advance();
        let name = self.identifier("expected a function name after 'def'")?;
        self.consume(TokenKind::LeftParen, "expected '(' after function name")?;
        let mut parameters: Vec<(String, ValueType)> = Vec::new();
        if !self.matches(&TokenKind::RightParen) {
            loop {
                let value_type = match self.peek().kind.clone() {
                    TokenKind::ReservedKeyword(ref name) if name == "int" => {
                        self.advance();
                        ValueType::Integer
                    }
                    TokenKind::ReservedKeyword(ref name) if name == "bool" => {
                        self.advance();
                        ValueType::Boolean
                    }
                    TokenKind::ReservedKeyword(ref name)
                        if name == "float" || name == "double" =>
                    {
                        self.advance();
                        ValueType::Float
                    }
                    TokenKind::ReservedKeyword(name) => {
                        return Err(self.error(&format!(
                            "parameter type '{name}' is recognized but not supported"
                        )))
                    }
                    _ => {
                        return Err(self.error(
                            "expected a parameter type such as 'int', 'float', or 'bool'",
                        ))
                    }
                };
                let parameter = self.identifier("expected a parameter name after its type")?;
                if parameters.iter().any(|(existing, _)| existing == &parameter) {
                    return Err(self.error(&format!(
                        "parameter '{parameter}' is declared more than once"
                    )));
                }
                parameters.push((parameter, value_type));
                if self.matches(&TokenKind::RightParen) {
                    break;
                }
                self.consume(TokenKind::Comma, "expected ',' between parameters")?;
            }
        }
        self.consume(TokenKind::LeftBrace, "expected '{' before function body")?;
        self.in_function = true;
        let body = self.parse_statements(true);
        self.in_function = false;
        Ok((
            name,
            Function {
                parameters,
                body: body?,
                module: None,
            },
        ))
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
            TokenKind::Return if self.in_function => {
                self.advance();
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after return value")?;
                Ok(Stmt::Return(value))
            }
            TokenKind::Return => Err(self.error("'return' can only be used inside a function")),
            TokenKind::Import => Err(self.error("'import' is only allowed at the top level")),
            TokenKind::Def => Err(self.error("functions can only be defined at the top level")),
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
            TokenKind::Float(value) => Ok(Expr::Float(value)),
            TokenKind::True => Ok(Expr::Boolean(true)),
            TokenKind::False => Ok(Expr::Boolean(false)),
            TokenKind::Null => Err(format!(
                "line {}, column {}: null literal is recognized but not implemented yet",
                token.line, token.column
            )),
            TokenKind::Identifier(mut name) => {
                if self.matches(&TokenKind::Dot) {
                    name.push('.');
                    name.push_str(&self.identifier("expected a function name after '.'")?);
                    self.consume(
                        TokenKind::LeftParen,
                        "expected '(' after qualified function name",
                    )?;
                    return Ok(Expr::Call(name, self.arguments()?));
                }
                if self.matches(&TokenKind::LeftParen) {
                    return Ok(Expr::Call(name, self.arguments()?));
                }
                Ok(Expr::Variable(name))
            }
            TokenKind::ReservedKeyword(name) => Err(format!(
                "line {}, column {}: keyword '{name}' is recognized but not implemented yet",
                token.line, token.column
            )),
            TokenKind::LeftParen => {
                let expr = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')' after expression")?;
                Ok(expr)
            }
            TokenKind::LeftBracket => {
                let mut values = Vec::new();
                if self.matches(&TokenKind::RightBracket) {
                    return Ok(Expr::List(values));
                }
                loop {
                    values.push(self.expression()?);
                    if self.matches(&TokenKind::RightBracket) {
                        return Ok(Expr::List(values));
                    }
                    self.consume(TokenKind::Comma, "expected ',' between list values")?;
                }
            }
            _ => Err(format!(
                "line {}, column {}: expected an expression",
                token.line, token.column
            )),
        }
    }

    fn arguments(&mut self) -> Result<Vec<Expr>, String> {
        let mut arguments = Vec::new();
        if self.matches(&TokenKind::RightParen) {
            return Ok(arguments);
        }
        loop {
            arguments.push(self.expression()?);
            if self.matches(&TokenKind::RightParen) {
                return Ok(arguments);
            }
            self.consume(TokenKind::Comma, "expected ',' between arguments")?;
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

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    List(Vec<Value>),
    LinearModel(LinearModel),
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Integer(value) => write!(f, "{value}"),
            Value::Float(value) => write!(f, "{value}"),
            Value::Boolean(value) => write!(f, "{value}"),
            Value::List(values) => {
                write!(f, "[")?;
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{value}")?;
                }
                write!(f, "]")
            }
            Value::LinearModel(model) => {
                write!(f, "LinearModel(slope={}, intercept={})", model.slope, model.intercept)
            }
        }
    }
}

const MAX_CALL_DEPTH: usize = 64;
const MAX_IMPORTED_MODULES: usize = 256;

struct Runtime {
    functions: HashMap<String, Function>,
    modules: HashSet<String>,
    module_stack: Vec<Option<String>>,
    output: String,
    steps_left: usize,
    call_depth: usize,
}

impl Runtime {
    fn new(functions: HashMap<String, Function>, modules: HashSet<String>) -> Self {
        Self {
            functions,
            modules,
            module_stack: Vec::new(),
            output: String::new(),
            steps_left: MAX_STEPS,
            call_depth: 0,
        }
    }

    fn execute_statements(
        &mut self,
        statements: &[Stmt],
        variables: &mut HashMap<String, Value>,
    ) -> Result<Option<Value>, String> {
        for statement in statements {
            if self.steps_left == 0 {
                return Err(format!(
                    "execution stopped after reaching the {MAX_STEPS}-statement limit"
                ));
            }
            self.steps_left -= 1;

            match statement {
                Stmt::Let(name, expr) => {
                    let value = self.evaluate(expr, variables)?;
                    variables.insert(name.clone(), value);
                }
                Stmt::Assign(name, expr) => {
                    if !variables.contains_key(name) {
                        return Err(format!("cannot assign to undefined variable '{name}'"));
                    }
                    let value = self.evaluate(expr, variables)?;
                    variables.insert(name.clone(), value);
                }
                Stmt::Print(expr) => {
                    let value = self.evaluate(expr, variables)?;
                    writeln!(self.output, "{value}")
                        .expect("writing to a String cannot fail");
                }
                Stmt::While(condition, body) => {
                    while truthy(self.evaluate(condition, variables)?)? {
                        if let Some(value) = self.execute_statements(body, variables)? {
                            return Ok(Some(value));
                        }
                    }
                }
                Stmt::Return(expr) => {
                    return Ok(Some(self.evaluate(expr, variables)?));
                }
            }
        }
        Ok(None)
    }

    fn evaluate(
        &mut self,
        expr: &Expr,
        variables: &mut HashMap<String, Value>,
    ) -> Result<Value, String> {
        match expr {
            Expr::Integer(value) => Ok(Value::Integer(*value)),
            Expr::Float(value) => Ok(Value::Float(*value)),
            Expr::Boolean(value) => Ok(Value::Boolean(*value)),
            Expr::Variable(name) => variables
                .get(name)
                .cloned()
                .ok_or_else(|| format!("undefined variable '{name}'")),
            Expr::Call(name, arguments) => self.call(name, arguments, variables),
            Expr::List(expressions) => expressions
                .iter()
                .map(|expression| self.evaluate(expression, variables))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List),
            Expr::UnaryMinus(expr) => match self.evaluate(expr, variables)? {
                Value::Integer(value) => value
                    .checked_neg()
                    .map(Value::Integer)
                    .ok_or_else(|| "integer overflow".to_string()),
                Value::Float(value) => finite_float(-value),
                Value::Boolean(_) => Err("unary '-' requires a number".to_string()),
            },
            Expr::Binary(left, op, right) => {
                let left = self.evaluate(left, variables)?;
                let right = self.evaluate(right, variables)?;
                evaluate_binary(left, *op, right)
            }
        }
    }

    fn call(
        &mut self,
        name: &str,
        arguments: &[Expr],
        caller_variables: &mut HashMap<String, Value>,
    ) -> Result<Value, String> {
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(format!("maximum function call depth ({MAX_CALL_DEPTH}) exceeded"));
        }
        if let Some((module, _)) = name.split_once('.') {
            if !self.modules.contains(module) {
                return Err(format!("module '{module}' has not been imported"));
            }
        }
        let values = arguments
            .iter()
            .map(|argument| self.evaluate(argument, caller_variables))
            .collect::<Result<Vec<_>, _>>()?;

        if let Some((module, function_name)) = name.split_once('.') {
            if module == "math" {
                return call_math(function_name, &values);
            }
            if module == "ml" {
                return call_ml(function_name, &values);
            }
        }

        let lookup = if !name.contains('.') {
            self.module_stack
                .last()
                .and_then(|module| module.as_ref())
                .map(|module| format!("{module}.{name}"))
                .filter(|candidate| self.functions.contains_key(candidate))
                .unwrap_or_else(|| name.to_string())
        } else {
            name.to_string()
        };
        let function = self
            .functions
            .get(&lookup)
            .cloned()
            .ok_or_else(|| format!("undefined function '{name}'"))?;

        if values.len() != function.parameters.len() {
            return Err(format!(
                "function '{name}' expects {} argument(s), got {}",
                function.parameters.len(),
                values.len()
            ));
        }
        for ((parameter, expected), value) in function.parameters.iter().zip(&values) {
            let matches = match expected {
                ValueType::Integer => matches!(value, Value::Integer(_)),
                ValueType::Float => matches!(value, Value::Integer(_) | Value::Float(_)),
                ValueType::Boolean => matches!(value, Value::Boolean(_)),
            };
            if !matches {
                return Err(format!(
                    "argument for '{parameter}' has the wrong type"
                ));
            }
        }
        let mut local_variables = caller_variables.clone();
        for ((name, _), value) in function.parameters.iter().zip(values) {
            local_variables.insert(name.clone(), value);
        }
        self.call_depth += 1;
        self.module_stack.push(function.module.clone());
        let result = self.execute_statements(&function.body, &mut local_variables);
        self.module_stack.pop();
        self.call_depth -= 1;
        result?.ok_or_else(|| format!("function '{name}' finished without returning a value"))
    }
}

fn truthy(value: Value) -> Result<bool, String> {
    match value {
        Value::Boolean(value) => Ok(value),
        _ => Err("while condition must be a boolean".to_string()),
    }
}

fn call_math(name: &str, arguments: &[Value]) -> Result<Value, String> {
    match (name, arguments) {
        ("abs", [Value::Integer(value)]) => value
            .checked_abs()
            .map(Value::Integer)
            .ok_or_else(|| "integer overflow".to_string()),
        ("abs", [Value::Float(value)]) => finite_float(value.abs()),
        ("abs", [_]) => Err("math.abs expects a number".to_string()),
        ("abs", _) => Err("math.abs expects one number argument".to_string()),
        ("min" | "max", [left, right]) => {
            let left_number = numeric_value(left)
                .ok_or_else(|| format!("math.{name} expects numeric arguments"))?;
            let right_number = numeric_value(right)
                .ok_or_else(|| format!("math.{name} expects numeric arguments"))?;
            if let (Value::Integer(left), Value::Integer(right)) = (left, right) {
                Ok(Value::Integer(if name == "min" {
                    (*left).min(*right)
                } else {
                    (*left).max(*right)
                }))
            } else {
                finite_float(if name == "min" {
                    left_number.min(right_number)
                } else {
                    left_number.max(right_number)
                })
            }
        }
        ("min" | "max", _) => Err(format!("math.{name} expects two number arguments")),
        _ => Err(format!("unknown built-in function 'math.{name}'")),
    }
}

fn evaluate_binary(left: Value, op: BinaryOp, right: Value) -> Result<Value, String> {
    use BinaryOp::*;
    if let (Value::Integer(a), Value::Integer(b)) = (&left, &right) {
        return match op {
            Add => checked(a.checked_add(*b)),
            Subtract => checked(a.checked_sub(*b)),
            Multiply => checked(a.checked_mul(*b)),
            Divide if *b == 0 => Err("division by zero".to_string()),
            Divide => checked(a.checked_div(*b)),
            Equal => Ok(Value::Boolean(a == b)),
            NotEqual => Ok(Value::Boolean(a != b)),
            Less => Ok(Value::Boolean(a < b)),
            LessEqual => Ok(Value::Boolean(a <= b)),
            Greater => Ok(Value::Boolean(a > b)),
            GreaterEqual => Ok(Value::Boolean(a >= b)),
        };
    }

    match (&left, &right) {
        (Value::Boolean(a), Value::Boolean(b)) if matches!(op, Equal | NotEqual) => {
            Ok(Value::Boolean(if matches!(op, Equal) { a == b } else { a != b }))
        }
        (Value::List(a), Value::List(b)) if matches!(op, Equal | NotEqual) => {
            Ok(Value::Boolean(if matches!(op, Equal) { a == b } else { a != b }))
        }
        _ => {
            let (Some(a), Some(b)) = (numeric_value(&left), numeric_value(&right)) else {
                return Err("operator cannot be used with these value types".to_string());
            };
            match op {
                Add => finite_float(a + b),
                Subtract => finite_float(a - b),
                Multiply => finite_float(a * b),
                Divide if b == 0.0 => Err("division by zero".to_string()),
                Divide => finite_float(a / b),
                Equal => Ok(Value::Boolean(a == b)),
                NotEqual => Ok(Value::Boolean(a != b)),
                Less => Ok(Value::Boolean(a < b)),
                LessEqual => Ok(Value::Boolean(a <= b)),
                Greater => Ok(Value::Boolean(a > b)),
                GreaterEqual => Ok(Value::Boolean(a >= b)),
            }
        }
    }
}

fn numeric_value(value: &Value) -> Option<f64> {
    match value {
        Value::Integer(value) => Some(*value as f64),
        Value::Float(value) if value.is_finite() => Some(*value),
        _ => None,
    }
}

fn finite_float(value: f64) -> Result<Value, String> {
    if value.is_finite() {
        Ok(Value::Float(value))
    } else {
        Err("floating-point result is out of range".to_string())
    }
}

fn numeric_list(value: &Value, argument_name: &str) -> Result<Vec<f64>, String> {
    let Value::List(values) = value else {
        return Err(format!("{argument_name} must be a list of numbers"));
    };
    values
        .iter()
        .map(|value| {
            numeric_value(value)
                .ok_or_else(|| format!("{argument_name} must contain only finite numbers"))
        })
        .collect()
}

fn linear_regression(x_values: &[f64], y_values: &[f64]) -> Result<Value, String> {
    if x_values.len() != y_values.len() {
        return Err("ml.fit requires x and y lists of equal length".to_string());
    }
    if x_values.len() < 2 {
        return Err("ml.fit requires at least two data points".to_string());
    }
    let count = x_values.len() as f64;
    let mean_x = x_values.iter().copied().sum::<f64>() / count;
    let mean_y = y_values.iter().copied().sum::<f64>() / count;
    let mut covariance = 0.0;
    let mut variance = 0.0;
    for (x, y) in x_values.iter().zip(y_values) {
        let x_delta = *x - mean_x;
        let y_delta = *y - mean_y;
        covariance += x_delta * y_delta;
        variance += x_delta.powi(2);
    }
    if !mean_x.is_finite()
        || !mean_y.is_finite()
        || !covariance.is_finite()
        || !variance.is_finite()
    {
        return Err("ml.fit encountered floating-point overflow".to_string());
    }
    if variance == 0.0 {
        return Err("ml.fit requires varying x values".to_string());
    }
    let slope = covariance / variance;
    let intercept = mean_y - slope * mean_x;
    if !slope.is_finite() || !intercept.is_finite() {
        return Err("ml.fit encountered floating-point overflow".to_string());
    }
    Ok(Value::LinearModel(LinearModel { slope, intercept }))
}

fn call_ml(name: &str, arguments: &[Value]) -> Result<Value, String> {
    match (name, arguments) {
        ("fit", [x_values, y_values]) => {
            let x_values = numeric_list(x_values, "x values")?;
            let y_values = numeric_list(y_values, "y values")?;
            linear_regression(&x_values, &y_values)
        }
        ("predict", [Value::LinearModel(model), x_value]) => {
            let x_value = numeric_value(x_value)
                .ok_or_else(|| "ml.predict expects a numeric x value".to_string())?;
            finite_float(model.slope * x_value + model.intercept)
        }
        ("fit", _) => Err("ml.fit expects two numeric lists".to_string()),
        ("predict", _) => Err("ml.predict expects a model and a numeric x value".to_string()),
        _ => Err(format!("unknown built-in function 'ml.{name}'")),
    }
}

fn checked(value: Option<i64>) -> Result<Value, String> {
    value
        .map(Value::Integer)
        .ok_or_else(|| "integer overflow".to_string())
}

fn run(source: &str) -> Result<String, String> {
    let program = Parser::new(lex(source)?).parse()?;
    execute_program(program, None)
}

fn run_file(path: &Path, source: &str) -> Result<String, String> {
    let program = Parser::new(lex(source)?).parse()?;
    let project_root = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
        .map_err(|error| format!("cannot resolve project directory: {error}"))?;
    execute_program(program, Some(&project_root))
}

fn execute_program(program: Program, project_root: Option<&Path>) -> Result<String, String> {
    let Program {
        imports,
        mut functions,
        statements,
    } = program;
    for function in functions.values_mut() {
        function.module = None;
    }

    let mut modules = HashSet::new();
    let mut loaded_modules = HashSet::new();
    let mut loading_modules = HashSet::new();
    for module in imports {
        load_module(
            &module,
            project_root,
            &mut functions,
            &mut modules,
            &mut loaded_modules,
            &mut loading_modules,
        )?;
    }

    let mut runtime = Runtime::new(functions, modules);
    let mut variables = HashMap::new();
    if runtime
        .execute_statements(&statements, &mut variables)?
        .is_some()
    {
        return Err("return cannot be used outside a function".to_string());
    }
    Ok(runtime.output)
}

fn load_module(
    module: &str,
    project_root: Option<&Path>,
    functions: &mut HashMap<String, Function>,
    modules: &mut HashSet<String>,
    loaded_modules: &mut HashSet<String>,
    loading_modules: &mut HashSet<String>,
) -> Result<(), String> {
    if module == "math" || module == "ml" {
        modules.insert(module.to_string());
        return Ok(());
    }
    if loaded_modules.contains(module) {
        return Ok(());
    }
    if loading_modules.contains(module) {
        return Err(format!("cyclic import detected for module '{module}'"));
    }
    if loaded_modules.len() + loading_modules.len() >= MAX_IMPORTED_MODULES {
        return Err(format!(
            "project exceeded the {MAX_IMPORTED_MODULES}-module import limit"
        ));
    }
    let root = project_root.ok_or_else(|| {
        format!("cannot import local module '{module}' without a source-file path")
    })?;
    let mut module_path = PathBuf::from(root);
    module_path.push(format!("{module}.maya"));
    let module_path = module_path
        .canonicalize()
        .map_err(|error| format!("cannot import '{module}.maya': {error}"))?;
    if !module_path.starts_with(root) {
        return Err(format!("module '{module}' is outside the project directory"));
    }

    loading_modules.insert(module.to_string());
    let result = (|| {
        let source = fs::read_to_string(&module_path)
            .map_err(|error| format!("cannot read module '{module}': {error}"))?;
        let imported = Parser::new(lex(&source)?).parse()?;
        if !imported.statements.is_empty() {
            return Err(format!(
                "module '{module}' may contain imports and functions, not top-level statements"
            ));
        }
        for dependency in imported.imports {
            load_module(
                &dependency,
                project_root,
                functions,
                modules,
                loaded_modules,
                loading_modules,
            )?;
        }
        for (name, mut function) in imported.functions {
            let qualified_name = format!("{module}.{name}");
            function.module = Some(module.to_string());
            if functions.insert(qualified_name.clone(), function).is_some() {
                return Err(format!("function '{qualified_name}' is already defined"));
            }
        }
        Ok(())
    })();
    loading_modules.remove(module);
    result?;
    modules.insert(module.to_string());
    loaded_modules.insert(module.to_string());
    Ok(())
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
    match run_file(Path::new(&path), &source) {
        Ok(output) => print!("{output}"),
        Err(error) => {
            eprintln!("{error}");
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_reserved_keyword, lex, run, run_file, TokenKind, RESERVED_KEYWORDS};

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
                "import" => TokenKind::Import,
                "return" => TokenKind::Return,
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
    fn runs_typed_functions_without_indentation_rules() {
        let source = "def add(int a, int b) {return a + b;}\nprint(add(2, 3));\n";
        assert_eq!(run(source).unwrap(), "5\n");
    }

    #[test]
    fn stores_function_result_in_variable_before_printing() {
        let source =
            "def add(int a, int b) {return a + b;}\nlet result = add(2, 3);\nprint(result);\n";
        assert_eq!(run(source).unwrap(), "5\n");
    }

    #[test]
    fn imports_builtin_math_module() {
        let source = "import math;\nprint(math.max(math.abs(-3), 2));\n";
        assert_eq!(run(source).unwrap(), "3\n");
    }

    #[test]
    fn fits_and_predicts_single_feature_linear_regression() {
        let source = "import ml;\nlet model = ml.fit([1.0, 2.0, 3.0], [3.0, 5.0, 7.0]);\nprint(ml.predict(model, 4.0));\n";
        let prediction = run(source)
            .unwrap()
            .trim()
            .parse::<f64>()
            .unwrap();
        assert!((prediction - 9.0).abs() < 1e-10);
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
