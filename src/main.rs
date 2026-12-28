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
    From,
    As,
    Def,
    Return,
    If,
    Else,
    For,
    Break,
    Continue,
    Let,
    While,
    Print,
    String(String),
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
            if ch == '"' {
                i += 1;
                let mut value = String::new();
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' {
                        i += 1;
                        let escaped = chars.get(i).ok_or_else(|| {
                            format!("line {line_number}, column {column}: unterminated string")
                        })?;
                        value.push(match escaped {
                            'n' => '\n',
                            't' => '\t',
                            '"' => '"',
                            '\\' => '\\',
                            other => {
                                return Err(format!(
                                    "line {line_number}, column {}: unsupported escape '\\{other}'",
                                    i + 1
                                ))
                            }
                        });
                    } else {
                        value.push(chars[i]);
                    }
                    i += 1;
                }
                if i == chars.len() {
                    return Err(format!(
                        "line {line_number}, column {column}: unterminated string"
                    ));
                }
                i += 1;
                tokens.push(Token {
                    kind: TokenKind::String(value),
                    line: line_number,
                    column,
                });
                continue;
            }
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
                    "from" => TokenKind::From,
                    "as" => TokenKind::As,
                    "def" => TokenKind::Def,
                    "return" => TokenKind::Return,
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
                    "for" => TokenKind::For,
                    "break" => TokenKind::Break,
                    "continue" => TokenKind::Continue,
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
    String(String),
    Variable(String),
    Call(String, Vec<Expr>),
    CallMember(Box<Expr>, String, Vec<Expr>),
    Member(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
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
    Print(Vec<Expr>),
    Expression(Expr),
    If {
        condition: Expr,
        then_body: Vec<Stmt>,
        else_body: Option<Vec<Stmt>>,
    },
    For {
        initializer: (String, Expr),
        condition: Expr,
        update: (String, Expr),
        body: Vec<Stmt>,
    },
    While(Expr, Vec<Stmt>),
    Break,
    Continue,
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
    coefficients: Vec<f64>,
    intercept: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct KnnTrainingData {
    features: Vec<Vec<f64>>,
    labels: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq)]
struct KnnClassifierState {
    neighbors: usize,
    training: Option<KnnTrainingData>,
}

#[derive(Clone, Debug, PartialEq)]
struct LogisticModel {
    coefficients: Vec<f64>,
    intercept: f64,
    classes: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq)]
struct GaussianNbModel {
    classes: Vec<Value>,
    means: Vec<Vec<f64>>,
    variances: Vec<Vec<f64>>,
    priors: Vec<f64>,
}

#[derive(Clone, Debug)]
struct Function {
    parameters: Vec<(String, ValueType)>,
    body: Vec<Stmt>,
    module: Option<String>,
}

#[derive(Debug)]
struct Program {
    imports: Vec<ImportDecl>,
    functions: HashMap<String, Function>,
    statements: Vec<Stmt>,
}

#[derive(Clone, Debug)]
struct ImportDecl {
    module: String,
    alias: Option<String>,
    symbol: Option<String>,
}

struct Parser {
    tokens: Vec<Token>,
    current: usize,
    in_function: bool,
    loop_depth: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            current: 0,
            in_function: false,
            loop_depth: 0,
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
                TokenKind::Import | TokenKind::From if !code_started => {
                    program.imports.push(self.import_declaration()?)
                }
                TokenKind::Import | TokenKind::From => {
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

    fn import_declaration(&mut self) -> Result<ImportDecl, String> {
        if self.matches(&TokenKind::From) {
            let module = self.module_path("expected a module name after 'from'")?;
            self.consume(TokenKind::Import, "expected 'import' after module name")?;
            let symbol = self.identifier("expected a name after 'import'")?;
            self.consume(TokenKind::Semicolon, "expected ';' after import")?;
            Ok(ImportDecl {
                module,
                alias: None,
                symbol: Some(symbol),
            })
        } else {
            self.consume(TokenKind::Import, "expected 'import'")?;
            let module = self.module_path("expected a module name after 'import'")?;
            let alias = if self.matches(&TokenKind::As) {
                Some(self.identifier("expected an alias after 'as'")?)
            } else {
                None
            };
            self.consume(TokenKind::Semicolon, "expected ';' after import")?;
            Ok(ImportDecl {
                module,
                alias,
                symbol: None,
            })
        }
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
                let values = self.arguments()?;
                self.consume(TokenKind::Semicolon, "expected ';' after print statement")?;
                Ok(Stmt::Print(values))
            }
            TokenKind::While => {
                self.advance();
                self.consume(TokenKind::LeftParen, "expected '(' after 'while'")?;
                let condition = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')' after while condition")?;
                self.consume(TokenKind::LeftBrace, "expected '{' before while block")?;
                self.loop_depth += 1;
                let body = self.parse_statements(true);
                self.loop_depth -= 1;
                let body = body?;
                if body.is_empty() {
                    return Err(self.error("while block cannot be empty"));
                }
                Ok(Stmt::While(condition, body))
            }
            TokenKind::If => self.if_statement(),
            TokenKind::For => {
                self.advance();
                self.consume(TokenKind::LeftParen, "expected '(' after 'for'")?;
                let initializer = self.assignment_clause("expected a for-loop initializer")?;
                self.consume(
                    TokenKind::Semicolon,
                    "expected ';' after for-loop initializer",
                )?;
                let condition = self.expression()?;
                self.consume(
                    TokenKind::Semicolon,
                    "expected ';' after for-loop condition",
                )?;
                let update = self.assignment_clause("expected a for-loop update")?;
                self.consume(TokenKind::RightParen, "expected ')' after for-loop clauses")?;
                self.consume(TokenKind::LeftBrace, "expected '{' before for-loop body")?;
                self.loop_depth += 1;
                let body = self.parse_statements(true);
                self.loop_depth -= 1;
                Ok(Stmt::For {
                    initializer,
                    condition,
                    update,
                    body: body?,
                })
            }
            TokenKind::Identifier(name) if self.peek_next_is_equal() => {
                self.advance();
                self.consume(TokenKind::Equal, "expected '='")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after assignment")?;
                Ok(Stmt::Assign(name, value))
            }
            TokenKind::Identifier(_) => {
                let expression = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after expression")?;
                Ok(Stmt::Expression(expression))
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
            TokenKind::Break => {
                self.advance();
                if self.loop_depth == 0 {
                    return Err(self.error("'break' can only be used inside a loop"));
                }
                self.consume(TokenKind::Semicolon, "expected ';' after 'break'")?;
                Ok(Stmt::Break)
            }
            TokenKind::Continue => {
                self.advance();
                if self.loop_depth == 0 {
                    return Err(self.error("'continue' can only be used inside a loop"));
                }
                self.consume(TokenKind::Semicolon, "expected ';' after 'continue'")?;
                Ok(Stmt::Continue)
            }
            TokenKind::Import => Err(self.error("'import' is only allowed at the top level")),
            TokenKind::Def => Err(self.error("functions can only be defined at the top level")),
            TokenKind::Else => Err(self.error("'else' must follow an 'if' block")),
            _ => Err(self.error("expected an assignment, function call, 'if', 'for', or 'while'")),
        }
    }

    fn if_statement(&mut self) -> Result<Stmt, String> {
        self.advance();
        self.consume(TokenKind::LeftParen, "expected '(' after 'if'")?;
        let condition = self.expression()?;
        self.consume(TokenKind::RightParen, "expected ')' after if condition")?;
        self.consume(TokenKind::LeftBrace, "expected '{' before if block")?;
        let then_body = self.parse_statements(true)?;
        let else_body = if self.matches(&TokenKind::Else) {
            if matches!(&self.peek().kind, TokenKind::If) {
                Some(vec![self.statement()?])
            } else {
                self.consume(TokenKind::LeftBrace, "expected '{' after 'else'")?;
                Some(self.parse_statements(true)?)
            }
        } else {
            None
        };
        Ok(Stmt::If {
            condition,
            then_body,
            else_body,
        })
    }

    fn assignment_clause(&mut self, message: &str) -> Result<(String, Expr), String> {
        let name = self.identifier(message)?;
        self.consume(TokenKind::Equal, "expected '=' in for-loop assignment")?;
        let value = self.expression()?;
        Ok((name, value))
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
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.primary()?;
        loop {
            if self.matches(&TokenKind::Dot) {
                let member = self.identifier("expected a member name after '.'")?;
                if self.matches(&TokenKind::LeftParen) {
                    expr = Expr::CallMember(Box::new(expr), member, self.arguments()?);
                } else {
                    expr = Expr::Member(Box::new(expr), member);
                }
            } else if self.matches(&TokenKind::LeftBracket) {
                let index = self.expression()?;
                self.consume(TokenKind::RightBracket, "expected ']' after index")?;
                expr = Expr::Index(Box::new(expr), Box::new(index));
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn primary(&mut self) -> Result<Expr, String> {
        let token = self.advance().clone();
        match token.kind {
            TokenKind::Number(value) => Ok(Expr::Integer(value)),
            TokenKind::Float(value) => Ok(Expr::Float(value)),
            TokenKind::True => Ok(Expr::Boolean(true)),
            TokenKind::False => Ok(Expr::Boolean(false)),
            TokenKind::String(value) => Ok(Expr::String(value)),
            TokenKind::Null => Err(format!(
                "line {}, column {}: null literal is recognized but not implemented yet",
                token.line, token.column
            )),
            TokenKind::Identifier(name) => {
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

    fn module_path(&mut self, message: &str) -> Result<String, String> {
        let mut path = self.identifier(message)?;
        while self.matches(&TokenKind::Dot) {
            path.push('.');
            path.push_str(&self.identifier("expected a module name after '.'")?);
        }
        Ok(path)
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
    String(String),
    List(Vec<Value>),
    LinearModel(LinearModel),
    RegressionEstimator(Option<LinearModel>),
    KnnClassifier(KnnClassifierState),
    LogisticEstimator(Option<LogisticModel>),
    GaussianNbEstimator(Option<GaussianNbModel>),
}

#[derive(Clone, Debug)]
struct Variables {
    scopes: Vec<HashMap<String, Value>>,
}

impl Variables {
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    fn get(&self, name: &str) -> Option<&Value> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    fn assign(&mut self, name: &str, value: Value) {
        if let Some(scope) = self
            .scopes
            .iter_mut()
            .rev()
            .find(|scope| scope.contains_key(name))
        {
            scope.insert(name.to_string(), value);
        } else if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), value);
        }
    }

    fn declare(&mut self, name: &str, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), value);
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    fn global_values(&self) -> HashMap<String, Value> {
        self.scopes.first().cloned().unwrap_or_default()
    }

    fn replace_global_values(&mut self, values: HashMap<String, Value>) {
        if let Some(global) = self.scopes.first_mut() {
            *global = values;
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum ControlFlow {
    Return(Value),
    Break,
    Continue,
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Integer(value) => write!(f, "{value}"),
            Value::Float(value) => write!(f, "{value}"),
            Value::Boolean(value) => write!(f, "{value}"),
            Value::String(value) => write!(f, "{value}"),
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
                write!(
                    f,
                    "LinearModel(coefficients={:?}, intercept={})",
                    model.coefficients, model.intercept
                )
            }
            Value::RegressionEstimator(Some(model)) => {
                write!(
                    f,
                    "LinearRegression(coefficients={:?}, intercept={})",
                    model.coefficients, model.intercept
                )
            }
            Value::RegressionEstimator(None) => write!(f, "LinearRegression(untrained)"),
            Value::KnnClassifier(state) => {
                if state.training.is_some() {
                    write!(f, "KNeighborsClassifier(n_neighbors={})", state.neighbors)
                } else {
                    write!(
                        f,
                        "KNeighborsClassifier(untrained, n_neighbors={})",
                        state.neighbors
                    )
                }
            }
            Value::LogisticEstimator(Some(model)) => {
                write!(f, "LogisticRegression(classes={})", model.classes.len())
            }
            Value::LogisticEstimator(None) => write!(f, "LogisticRegression(untrained)"),
            Value::GaussianNbEstimator(Some(model)) => {
                write!(f, "GaussianNB(classes={})", model.classes.len())
            }
            Value::GaussianNbEstimator(None) => write!(f, "GaussianNB(untrained)"),
        }
    }
}

const MAX_CALL_DEPTH: usize = 64;
const MAX_IMPORTED_MODULES: usize = 256;

struct Runtime {
    functions: HashMap<String, Function>,
    modules: HashSet<String>,
    aliases: HashMap<String, String>,
    imported_symbols: HashMap<String, String>,
    module_stack: Vec<Option<String>>,
    output: String,
    steps_left: usize,
    call_depth: usize,
}

impl Runtime {
    fn new(
        functions: HashMap<String, Function>,
        modules: HashSet<String>,
        aliases: HashMap<String, String>,
        imported_symbols: HashMap<String, String>,
    ) -> Self {
        Self {
            functions,
            modules,
            aliases,
            imported_symbols,
            module_stack: Vec::new(),
            output: String::new(),
            steps_left: MAX_STEPS,
            call_depth: 0,
        }
    }

    fn execute_statements(
        &mut self,
        statements: &[Stmt],
        variables: &mut Variables,
    ) -> Result<Option<ControlFlow>, String> {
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
                    variables.declare(name, value);
                }
                Stmt::Assign(name, expr) => {
                    let value = self.evaluate(expr, variables)?;
                    variables.assign(name, value);
                }
                Stmt::Print(expressions) => {
                    for (index, expression) in expressions.iter().enumerate() {
                        if index > 0 {
                            self.output.push(' ');
                        }
                        let value = self.evaluate(expression, variables)?;
                        write!(self.output, "{value}").expect("writing to a String cannot fail");
                    }
                    self.output.push('\n');
                }
                Stmt::Expression(expr) => {
                    self.evaluate(expr, variables)?;
                }
                Stmt::If {
                    condition,
                    then_body,
                    else_body,
                } => {
                    let body = if truthy(self.evaluate(condition, variables)?)? {
                        Some(then_body)
                    } else {
                        else_body.as_ref()
                    };
                    if let Some(body) = body {
                        variables.push_scope();
                        let result = self.execute_statements(body, variables);
                        variables.pop_scope();
                        if let Some(flow) = result? {
                            return Ok(Some(flow));
                        }
                    }
                }
                Stmt::While(condition, body) => {
                    while truthy(self.evaluate(condition, variables)?)? {
                        variables.push_scope();
                        let result = self.execute_statements(body, variables);
                        variables.pop_scope();
                        match result? {
                            Some(ControlFlow::Break) => break,
                            Some(ControlFlow::Continue) | None => {}
                            Some(flow @ ControlFlow::Return(_)) => return Ok(Some(flow)),
                        }
                    }
                }
                Stmt::For {
                    initializer,
                    condition,
                    update,
                    body,
                } => {
                    variables.push_scope();
                    let loop_result = (|| {
                        let initial_value = self.evaluate(&initializer.1, variables)?;
                        variables.declare(&initializer.0, initial_value);
                        while truthy(self.evaluate(condition, variables)?)? {
                            if self.steps_left == 0 {
                                return Err(format!(
                                    "execution stopped after reaching the {MAX_STEPS}-statement limit"
                                ));
                            }
                            self.steps_left -= 1;
                            variables.push_scope();
                            let result = self.execute_statements(body, variables);
                            variables.pop_scope();
                            match result? {
                                Some(ControlFlow::Break) => break,
                                Some(ControlFlow::Return(value)) => {
                                    return Ok(Some(ControlFlow::Return(value)))
                                }
                                Some(ControlFlow::Continue) | None => {}
                            }
                            let update_value = self.evaluate(&update.1, variables)?;
                            variables.assign(&update.0, update_value);
                        }
                        Ok(None)
                    })();
                    variables.pop_scope();
                    if let Some(flow) = loop_result? {
                        return Ok(Some(flow));
                    }
                }
                Stmt::Break => return Ok(Some(ControlFlow::Break)),
                Stmt::Continue => return Ok(Some(ControlFlow::Continue)),
                Stmt::Return(expr) => {
                    return Ok(Some(ControlFlow::Return(self.evaluate(expr, variables)?)));
                }
            }
        }
        Ok(None)
    }

    fn evaluate(&mut self, expr: &Expr, variables: &mut Variables) -> Result<Value, String> {
        match expr {
            Expr::Integer(value) => Ok(Value::Integer(*value)),
            Expr::Float(value) => Ok(Value::Float(*value)),
            Expr::Boolean(value) => Ok(Value::Boolean(*value)),
            Expr::String(value) => Ok(Value::String(value.clone())),
            Expr::Variable(name) => variables
                .get(name)
                .cloned()
                .ok_or_else(|| format!("undefined variable '{name}'")),
            Expr::Call(name, arguments) => self.call(name, arguments, variables),
            Expr::CallMember(receiver, member, arguments) => {
                if let Expr::Variable(name) = receiver.as_ref() {
                    if let Some(module) = self.aliases.get(name).cloned() {
                        if !matches!(
                            module.as_str(),
                            "math"
                                | "ml"
                                | "numpy"
                                | "sklearn.linear_model"
                                | "sklearn.neighbors"
                                | "sklearn.naive_bayes"
                        ) {
                            return self.call(
                                &format!("{module}.{member}"),
                                arguments,
                                variables,
                            );
                        }
                        let values = arguments
                            .iter()
                            .map(|argument| self.evaluate(argument, variables))
                            .collect::<Result<Vec<_>, _>>()?;
                        return call_native_module(&module, member, &values);
                    }
                    if !variables.contains_key(name) {
                        return Err(format!("undefined module or variable '{name}'"));
                    }
                }
                let Expr::Variable(name) = receiver.as_ref() else {
                    return Err("method calls require a variable receiver".to_string());
                };
                let arguments = arguments
                    .iter()
                    .map(|argument| self.evaluate(argument, variables))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call_estimator_method(name, member, arguments, variables)
            }
            Expr::Member(receiver, member) => {
                let receiver = self.evaluate(receiver, variables)?;
                match (receiver, member.as_str()) {
                    (Value::RegressionEstimator(Some(model)), "coef_") => {
                        Ok(Value::List(
                            model
                                .coefficients
                                .into_iter()
                                .map(Value::Float)
                                .collect(),
                        ))
                    }
                    (Value::RegressionEstimator(Some(model)), "intercept_") => {
                        Ok(Value::Float(model.intercept))
                    }
                    (Value::RegressionEstimator(None), "coef_" | "intercept_") => {
                        Err("LinearRegression must be fitted before reading model attributes".to_string())
                    }
                    (Value::LogisticEstimator(Some(model)), "coef_") => Ok(Value::List(
                        model
                            .coefficients
                            .into_iter()
                            .map(Value::Float)
                            .collect(),
                    )),
                    (Value::LogisticEstimator(Some(model)), "intercept_") => {
                        Ok(Value::Float(model.intercept))
                    }
                    (Value::LogisticEstimator(Some(model)), "classes_") => {
                        Ok(Value::List(model.classes))
                    }
                    (Value::LogisticEstimator(None), "coef_" | "intercept_" | "classes_") => {
                        Err("LogisticRegression must be fitted before reading model attributes".to_string())
                    }
                    (Value::GaussianNbEstimator(Some(model)), "classes_") => {
                        Ok(Value::List(model.classes))
                    }
                    (Value::GaussianNbEstimator(None), "classes_") => {
                        Err("GaussianNB must be fitted before reading classes_".to_string())
                    }
                    (_, _) => Err(format!("unknown model attribute '{member}'")),
                }
            }
            Expr::Index(value, index) => {
                let value = self.evaluate(value, variables)?;
                let index = self.evaluate(index, variables)?;
                let Value::List(values) = value else {
                    return Err("indexing requires an array or list".to_string());
                };
                let Value::Integer(index) = index else {
                    return Err("list index must be an integer".to_string());
                };
                let index = usize::try_from(index)
                    .map_err(|_| "list index must not be negative".to_string())?;
                values
                    .get(index)
                    .cloned()
                    .ok_or_else(|| format!("list index {index} is out of bounds"))
            }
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
                _ => Err("unary '-' requires a number".to_string()),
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
        caller_variables: &mut Variables,
    ) -> Result<Value, String> {
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(format!("maximum function call depth ({MAX_CALL_DEPTH}) exceeded"));
        }
        let values = arguments
            .iter()
            .map(|argument| self.evaluate(argument, caller_variables))
            .collect::<Result<Vec<_>, _>>()?;

        if let Some(symbol) = self.imported_symbols.get(name) {
            return match symbol.as_str() {
                "sklearn.linear_model.LinearRegression" if values.is_empty() => {
                    Ok(Value::RegressionEstimator(None))
                }
                "sklearn.linear_model.LinearRegression" => {
                    Err("LinearRegression expects no arguments".to_string())
                }
                "sklearn.neighbors.KNeighborsClassifier" => call_native_module(
                    "sklearn.neighbors",
                    "KNeighborsClassifier",
                    &values,
                ),
                "sklearn.linear_model.LogisticRegression" => {
                    call_native_module("sklearn.linear_model", "LogisticRegression", &values)
                }
                "sklearn.naive_bayes.GaussianNB" => {
                    call_native_module("sklearn.naive_bayes", "GaussianNB", &values)
                }
                _ => Err(format!("unsupported imported symbol '{symbol}'")),
            };
        }

        let lookup_name = if let Some((prefix, member)) = name.split_once('.') {
            let module = self
                .aliases
                .get(prefix)
                .map(String::as_str)
                .unwrap_or(prefix);
            if !self.modules.contains(module) {
                return Err(format!("module '{prefix}' has not been imported"));
            }
            if matches!(
                module,
                "math"
                    | "ml"
                    | "numpy"
                    | "sklearn.linear_model"
                    | "sklearn.neighbors"
                    | "sklearn.naive_bayes"
            ) {
                return call_native_module(module, member, &values);
            }
            format!("{module}.{member}")
        } else {
            name.to_string()
        };

        let lookup = if !lookup_name.contains('.') {
            self.module_stack
                .last()
                .and_then(|module| module.as_ref())
                .map(|module| format!("{module}.{name}"))
                .filter(|candidate| self.functions.contains_key(candidate))
                .unwrap_or(lookup_name)
        } else {
            lookup_name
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
        let mut local_variables = Variables::new();
        local_variables.replace_global_values(caller_variables.global_values());
        local_variables.push_scope();
        for ((name, _), value) in function.parameters.iter().zip(values) {
            local_variables.declare(name, value);
        }
        self.call_depth += 1;
        self.module_stack.push(function.module.clone());
        let result = self.execute_statements(&function.body, &mut local_variables);
        caller_variables.replace_global_values(local_variables.global_values());
        self.module_stack.pop();
        self.call_depth -= 1;
        match result? {
            Some(ControlFlow::Return(value)) => Ok(value),
            Some(ControlFlow::Break) => Err("'break' cannot escape a function".to_string()),
            Some(ControlFlow::Continue) => Err("'continue' cannot escape a function".to_string()),
            None => Err(format!(
                "function '{name}' finished without returning a value"
            )),
        }
    }

    fn call_estimator_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
    ) -> Result<Value, String> {
        let current = variables
            .get(receiver_name)
            .cloned()
            .ok_or_else(|| format!("undefined variable '{receiver_name}'"))?;
        match current {
            Value::RegressionEstimator(fitted_model) => self.call_regression_method(
                receiver_name,
                method,
                arguments,
                variables,
                fitted_model,
            ),
            Value::KnnClassifier(classifier) => self.call_knn_classifier_method(
                receiver_name,
                method,
                arguments,
                variables,
                classifier,
            ),
            Value::LogisticEstimator(model) => self.call_logistic_method(
                receiver_name,
                method,
                arguments,
                variables,
                model,
            ),
            Value::GaussianNbEstimator(model) => self.call_gaussian_nb_method(
                receiver_name,
                method,
                arguments,
                variables,
                model,
            ),
            _ => Err(format!("'{receiver_name}' does not support method '{method}'")),
        }
    }

    fn call_regression_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
        fitted_model: Option<LinearModel>,
    ) -> Result<Value, String> {
        match (method, arguments.as_slice()) {
            ("fit", [x, y]) => {
                let x_values = numeric_matrix(x, "X")?;
                let y_values = numeric_list(y, "y")?;
                let Value::LinearModel(model) = linear_regression(&x_values, &y_values)? else {
                    unreachable!("linear_regression returns a linear model")
                };
                let fitted = Value::RegressionEstimator(Some(model));
                variables.assign(receiver_name, fitted.clone());
                Ok(fitted)
            }
            ("fit", _) => Err("LinearRegression.fit expects X and y arrays".to_string()),
            ("predict", [x]) => {
                let model = fitted_model
                    .ok_or_else(|| "LinearRegression must be fitted before predict".to_string())?;
                let x_values = numeric_matrix(x, "X")?;
                x_values
                    .iter()
                    .map(|row| predict_row(&model, row))
                    .collect::<Result<Vec<_>, _>>()
                    .map(Value::List)
            }
            ("predict", _) => Err("LinearRegression.predict expects one X array".to_string()),
            ("score", [x, y]) => {
                let model = fitted_model
                    .ok_or_else(|| "LinearRegression must be fitted before score".to_string())?;
                let x_values = numeric_matrix(x, "X")?;
                let y_values = numeric_list(y, "y")?;
                if x_values.len() != y_values.len() || y_values.is_empty() {
                    return Err("LinearRegression.score requires matching, non-empty X and y".to_string());
                }
                let mean_y = y_values.iter().sum::<f64>() / y_values.len() as f64;
                let mut residual_sum = 0.0;
                for (row, expected) in x_values.iter().zip(&y_values) {
                    let Value::Float(prediction) = predict_row(&model, row)? else {
                        unreachable!("predict_row returns a float")
                    };
                    let error = expected - prediction;
                    residual_sum += error * error;
                }
                let total_sum = y_values
                    .iter()
                    .map(|y| {
                        let delta = y - mean_y;
                        delta * delta
                    })
                    .sum::<f64>();
                if !residual_sum.is_finite() || !total_sum.is_finite() {
                    return Err("LinearRegression.score encountered floating-point overflow".to_string());
                }
                let score = if total_sum == 0.0 {
                    if residual_sum == 0.0 { 1.0 } else { 0.0 }
                } else {
                    1.0 - residual_sum / total_sum
                };
                finite_float(score)
            }
            ("score", _) => Err("LinearRegression.score expects X and y arrays".to_string()),
            _ => Err(format!("unknown LinearRegression method '{method}'")),
        }
    }

    fn call_knn_classifier_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
        classifier: KnnClassifierState,
    ) -> Result<Value, String> {
        match (method, arguments.as_slice()) {
            ("fit", [x, y]) => {
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                if features.len() != labels.len() {
                    return Err("KNeighborsClassifier.fit requires matching X and y lengths".to_string());
                }
                if classifier.neighbors > features.len() {
                    return Err(format!(
                        "n_neighbors ({}) cannot exceed the number of training rows ({})",
                        classifier.neighbors,
                        features.len()
                    ));
                }
                let fitted = Value::KnnClassifier(KnnClassifierState {
                    neighbors: classifier.neighbors,
                    training: Some(KnnTrainingData { features, labels }),
                });
                variables.assign(receiver_name, fitted.clone());
                Ok(fitted)
            }
            ("fit", _) => {
                Err("KNeighborsClassifier.fit expects X and y arrays".to_string())
            }
            ("predict", [x]) => {
                let training = classifier
                    .training
                    .as_ref()
                    .ok_or_else(|| "KNeighborsClassifier must be fitted before predict".to_string())?;
                let features = numeric_matrix(x, "X")?;
                knn_predictions(&classifier, training, &features).map(Value::List)
            }
            ("predict", _) => Err("KNeighborsClassifier.predict expects one X array".to_string()),
            ("score", [x, y]) => {
                let training = classifier
                    .training
                    .as_ref()
                    .ok_or_else(|| "KNeighborsClassifier must be fitted before score".to_string())?;
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                if features.len() != labels.len() {
                    return Err("KNeighborsClassifier.score requires matching X and y lengths".to_string());
                }
                let predictions = knn_predictions(&classifier, training, &features)?;
                let correct = predictions
                    .iter()
                    .zip(&labels)
                    .filter(|(prediction, expected)| prediction == expected)
                    .count();
                finite_float(correct as f64 / labels.len() as f64)
            }
            ("score", _) => Err("KNeighborsClassifier.score expects X and y arrays".to_string()),
            _ => Err(format!("unknown KNeighborsClassifier method '{method}'")),
        }
    }

    fn call_logistic_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
        fitted_model: Option<LogisticModel>,
    ) -> Result<Value, String> {
        match (method, arguments.as_slice()) {
            ("fit", [x, y]) => {
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                let model = train_logistic_regression(&features, &labels)?;
                let fitted = Value::LogisticEstimator(Some(model));
                variables.assign(receiver_name, fitted.clone());
                Ok(fitted)
            }
            ("fit", _) => Err("LogisticRegression.fit expects X and y arrays".to_string()),
            ("predict" | "predict_proba", [x]) => {
                let model = fitted_model
                    .as_ref()
                    .ok_or_else(|| "LogisticRegression must be fitted before prediction".to_string())?;
                let features = numeric_matrix(x, "X")?;
                let probabilities = features
                    .iter()
                    .map(|row| logistic_probability(model, row))
                    .collect::<Result<Vec<_>, _>>()?;
                if method == "predict_proba" {
                    Ok(Value::List(
                        probabilities
                            .into_iter()
                            .map(|positive| {
                                Value::List(vec![
                                    Value::Float(1.0 - positive),
                                    Value::Float(positive),
                                ])
                            })
                            .collect(),
                    ))
                } else {
                    Ok(Value::List(
                        probabilities
                            .into_iter()
                            .map(|positive| {
                                model.classes[if positive >= 0.5 { 1 } else { 0 }].clone()
                            })
                            .collect(),
                    ))
                }
            }
            ("predict" | "predict_proba", _) => {
                Err(format!("LogisticRegression.{method} expects one X array"))
            }
            ("score", [x, y]) => {
                let model = fitted_model
                    .as_ref()
                    .ok_or_else(|| "LogisticRegression must be fitted before score".to_string())?;
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                let probabilities = features
                    .iter()
                    .map(|row| logistic_probability(model, row))
                    .collect::<Result<Vec<_>, _>>()?;
                let predictions = probabilities
                    .iter()
                    .map(|positive| {
                        model.classes[if *positive >= 0.5 { 1 } else { 0 }].clone()
                    })
                    .collect::<Vec<_>>();
                classification_accuracy(&predictions, &labels)
            }
            ("score", _) => Err("LogisticRegression.score expects X and y arrays".to_string()),
            _ => Err(format!("unknown LogisticRegression method '{method}'")),
        }
    }

    fn call_gaussian_nb_method(
        &mut self,
        receiver_name: &str,
        method: &str,
        arguments: Vec<Value>,
        variables: &mut Variables,
        fitted_model: Option<GaussianNbModel>,
    ) -> Result<Value, String> {
        match (method, arguments.as_slice()) {
            ("fit", [x, y]) => {
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                let model = train_gaussian_nb(&features, &labels)?;
                let fitted = Value::GaussianNbEstimator(Some(model));
                variables.assign(receiver_name, fitted.clone());
                Ok(fitted)
            }
            ("fit", _) => Err("GaussianNB.fit expects X and y arrays".to_string()),
            ("predict" | "predict_proba", [x]) => {
                let model = fitted_model
                    .as_ref()
                    .ok_or_else(|| "GaussianNB must be fitted before prediction".to_string())?;
                let features = numeric_matrix(x, "X")?;
                let probabilities = features
                    .iter()
                    .map(|row| gaussian_nb_probabilities(model, row))
                    .collect::<Result<Vec<_>, _>>()?;
                if method == "predict_proba" {
                    Ok(Value::List(
                        probabilities
                            .into_iter()
                            .map(|row| {
                                Value::List(row.into_iter().map(Value::Float).collect())
                            })
                            .collect(),
                    ))
                } else {
                    Ok(Value::List(
                        probabilities
                            .into_iter()
                            .map(|row| {
                                let best = row
                                    .iter()
                                    .enumerate()
                                    .max_by(|(_, left), (_, right)| left.total_cmp(right))
                                    .map(|(index, _)| index)
                                    .expect("GaussianNB requires at least two classes");
                                model.classes[best].clone()
                            })
                            .collect(),
                    ))
                }
            }
            ("predict" | "predict_proba", _) => {
                Err(format!("GaussianNB.{method} expects one X array"))
            }
            ("score", [x, y]) => {
                let model = fitted_model
                    .as_ref()
                    .ok_or_else(|| "GaussianNB must be fitted before score".to_string())?;
                let features = numeric_matrix(x, "X")?;
                let labels = class_labels(y)?;
                let predictions = features
                    .iter()
                    .map(|row| {
                        let probabilities = gaussian_nb_probabilities(model, row)?;
                        let best = probabilities
                            .iter()
                            .enumerate()
                            .max_by(|(_, left), (_, right)| left.total_cmp(right))
                            .map(|(index, _)| index)
                            .expect("GaussianNB requires at least two classes");
                        Ok(model.classes[best].clone())
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                classification_accuracy(&predictions, &labels)
            }
            ("score", _) => Err("GaussianNB.score expects X and y arrays".to_string()),
            _ => Err(format!("unknown GaussianNB method '{method}'")),
        }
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
        (Value::String(a), Value::String(b)) if matches!(op, Equal | NotEqual) => {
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

fn numeric_matrix(value: &Value, argument_name: &str) -> Result<Vec<Vec<f64>>, String> {
    let Value::List(rows) = value else {
        return Err(format!("{argument_name} must be a two-dimensional array"));
    };
    if rows.is_empty() {
        return Err(format!("{argument_name} must contain at least one row"));
    }
    let mut matrix = Vec::with_capacity(rows.len());
    let mut feature_count = None;
    for row in rows {
        let Value::List(features) = row else {
            return Err(format!("{argument_name} must contain rows of numeric values"));
        };
        if features.is_empty() {
            return Err(format!("{argument_name} rows must contain at least one feature"));
        }
        if feature_count.is_some_and(|count| count != features.len()) {
            return Err(format!("{argument_name} rows must all have the same number of features"));
        }
        feature_count = Some(features.len());
        matrix.push(
            features
                .iter()
                .map(|value| {
                    numeric_value(value).ok_or_else(|| {
                        format!("{argument_name} must contain only finite numbers")
                    })
                })
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    Ok(matrix)
}

fn class_labels(value: &Value) -> Result<Vec<Value>, String> {
    let Value::List(labels) = value else {
        return Err("y must be a list of class labels".to_string());
    };
    if labels.iter().any(|label| {
        !matches!(
            label,
            Value::Integer(_) | Value::Float(_) | Value::Boolean(_) | Value::String(_)
        )
    }) {
        return Err("class labels must be numbers, booleans, or strings".to_string());
    }
    Ok(labels.clone())
}

fn unique_classes(labels: &[Value]) -> Vec<Value> {
    let mut classes = Vec::new();
    for label in labels {
        if !classes.contains(label) {
            classes.push(label.clone());
        }
    }
    classes
}

fn classification_accuracy(predictions: &[Value], expected: &[Value]) -> Result<Value, String> {
    if predictions.len() != expected.len() || expected.is_empty() {
        return Err("classifier score requires matching, non-empty predictions and labels".to_string());
    }
    let correct = predictions
        .iter()
        .zip(expected)
        .filter(|(prediction, expected)| prediction == expected)
        .count();
    finite_float(correct as f64 / expected.len() as f64)
}

fn train_logistic_regression(
    features: &[Vec<f64>],
    labels: &[Value],
) -> Result<LogisticModel, String> {
    if features.len() != labels.len() {
        return Err("LogisticRegression.fit requires matching X and y lengths".to_string());
    }
    let classes = unique_classes(labels);
    if classes.len() != 2 {
        return Err("LogisticRegression currently supports exactly two classes".to_string());
    }
    let feature_count = features[0].len();
    let sample_count = features.len();
    let mut means = vec![0.0; feature_count];
    for row in features {
        for (index, value) in row.iter().enumerate() {
            means[index] += value;
        }
    }
    for mean in &mut means {
        *mean /= sample_count as f64;
    }
    let mut scales = vec![1.0; feature_count];
    for index in 0..feature_count {
        let variance = features
            .iter()
            .map(|row| {
                let delta = row[index] - means[index];
                delta * delta
            })
            .sum::<f64>()
            / sample_count as f64;
        let scale = variance.sqrt();
        if !variance.is_finite() {
            return Err("LogisticRegression.fit encountered floating-point overflow".to_string());
        }
        if scale > f64::EPSILON {
            scales[index] = scale;
        }
    }
    let normalized = features
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(index, value)| (value - means[index]) / scales[index])
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let targets = labels
        .iter()
        .map(|label| if label == &classes[1] { 1.0 } else { 0.0 })
        .collect::<Vec<_>>();
    let mut weights = vec![0.0; feature_count];
    let mut intercept = 0.0;
    let learning_rate = 0.1;
    let regularization = 0.01;
    for _ in 0..3_000 {
        let mut weight_gradient = vec![0.0; feature_count];
        let mut intercept_gradient = 0.0;
        for (row, target) in normalized.iter().zip(&targets) {
            let linear = weights
                .iter()
                .zip(row)
                .map(|(weight, value)| weight * value)
                .sum::<f64>()
                + intercept;
            if !linear.is_finite() {
                return Err("LogisticRegression.fit encountered floating-point overflow".to_string());
            }
            let error = sigmoid(linear) - target;
            for (gradient, value) in weight_gradient.iter_mut().zip(row) {
                *gradient += error * value;
            }
            intercept_gradient += error;
        }
        let sample_count = sample_count as f64;
        for (gradient, weight) in weight_gradient.iter_mut().zip(&weights) {
            *gradient = *gradient / sample_count + regularization * weight;
        }
        intercept_gradient /= sample_count;
        let max_gradient = weight_gradient
            .iter()
            .map(|gradient| gradient.abs())
            .fold(intercept_gradient.abs(), f64::max);
        if max_gradient < 1e-8 {
            break;
        }
        for (weight, gradient) in weights.iter_mut().zip(weight_gradient) {
            *weight -= learning_rate * gradient;
        }
        intercept -= learning_rate * intercept_gradient;
    }

    let coefficients = weights
        .iter()
        .zip(&scales)
        .map(|(weight, scale)| weight / scale)
        .collect::<Vec<_>>();
    let intercept = intercept
        - coefficients
            .iter()
            .zip(&means)
            .map(|(coefficient, mean)| coefficient * mean)
            .sum::<f64>();
    if !intercept.is_finite() || coefficients.iter().any(|coefficient| !coefficient.is_finite()) {
        return Err("LogisticRegression.fit encountered floating-point overflow".to_string());
    }
    Ok(LogisticModel {
        coefficients,
        intercept,
        classes,
    })
}

fn sigmoid(value: f64) -> f64 {
    if value >= 0.0 {
        1.0 / (1.0 + (-value).exp())
    } else {
        let exponential = value.exp();
        exponential / (1.0 + exponential)
    }
}

fn logistic_probability(model: &LogisticModel, row: &[f64]) -> Result<f64, String> {
    if row.len() != model.coefficients.len() {
        return Err(format!(
            "prediction row has {} feature(s), but classifier expects {}",
            row.len(),
            model.coefficients.len()
        ));
    }
    let linear = model
        .coefficients
        .iter()
        .zip(row)
        .map(|(coefficient, value)| coefficient * value)
        .sum::<f64>()
        + model.intercept;
    if !linear.is_finite() {
        return Err("LogisticRegression prediction overflow".to_string());
    }
    Ok(sigmoid(linear))
}

fn train_gaussian_nb(
    features: &[Vec<f64>],
    labels: &[Value],
) -> Result<GaussianNbModel, String> {
    if features.len() != labels.len() {
        return Err("GaussianNB.fit requires matching X and y lengths".to_string());
    }
    let classes = unique_classes(labels);
    if classes.len() < 2 {
        return Err("GaussianNB.fit requires at least two classes".to_string());
    }
    let feature_count = features[0].len();
    let mut counts = vec![0usize; classes.len()];
    let mut means = vec![vec![0.0; feature_count]; classes.len()];
    for (row, label) in features.iter().zip(labels) {
        let class_index = classes
            .iter()
            .position(|class| class == label)
            .expect("every label belongs to a class");
        counts[class_index] += 1;
        for (mean, value) in means[class_index].iter_mut().zip(row) {
            *mean += value;
        }
    }
    for class_index in 0..classes.len() {
        for mean in &mut means[class_index] {
            *mean /= counts[class_index] as f64;
        }
    }
    let mut variances = vec![vec![0.0; feature_count]; classes.len()];
    for (row, label) in features.iter().zip(labels) {
        let class_index = classes
            .iter()
            .position(|class| class == label)
            .expect("every label belongs to a class");
        for (feature_index, value) in row.iter().enumerate() {
            let delta = value - means[class_index][feature_index];
            variances[class_index][feature_index] += delta * delta;
        }
    }
    for class_index in 0..classes.len() {
        for variance in &mut variances[class_index] {
            *variance /= counts[class_index] as f64;
        }
    }
    if means
        .iter()
        .flatten()
        .chain(variances.iter().flatten())
        .any(|value| !value.is_finite())
    {
        return Err("GaussianNB.fit encountered floating-point overflow".to_string());
    }
    let max_variance = variances
        .iter()
        .flatten()
        .copied()
        .fold(0.0_f64, f64::max);
    if !max_variance.is_finite() {
        return Err("GaussianNB.fit encountered floating-point overflow".to_string());
    }
    let epsilon = (max_variance * 1e-9).max(f64::MIN_POSITIVE);
    for variance in variances.iter_mut().flatten() {
        *variance += epsilon;
    }
    let priors = counts
        .iter()
        .map(|count| *count as f64 / features.len() as f64)
        .collect();
    Ok(GaussianNbModel {
        classes,
        means,
        variances,
        priors,
    })
}

fn gaussian_nb_probabilities(model: &GaussianNbModel, row: &[f64]) -> Result<Vec<f64>, String> {
    let feature_count = model.means[0].len();
    if row.len() != feature_count {
        return Err(format!(
            "prediction row has {} feature(s), but classifier expects {feature_count}",
            row.len()
        ));
    }
    let mut scores = Vec::with_capacity(model.classes.len());
    for class_index in 0..model.classes.len() {
        let mut score = model.priors[class_index].ln();
        for feature_index in 0..feature_count {
            let variance = model.variances[class_index][feature_index];
            let delta = row[feature_index] - model.means[class_index][feature_index];
            score -= 0.5
                * (std::f64::consts::TAU.ln()
                    + variance.ln()
                    + (delta * delta) / variance);
        }
        if !score.is_finite() {
            return Err("GaussianNB prediction encountered floating-point overflow".to_string());
        }
        scores.push(score);
    }
    let max_score = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut probabilities = scores
        .iter()
        .map(|score| (score - max_score).exp())
        .collect::<Vec<_>>();
    let total = probabilities.iter().sum::<f64>();
    if !total.is_finite() || total == 0.0 {
        return Err("GaussianNB could not normalize class probabilities".to_string());
    }
    for probability in &mut probabilities {
        *probability /= total;
    }
    Ok(probabilities)
}

fn knn_predictions(
    classifier: &KnnClassifierState,
    training: &KnnTrainingData,
    features: &[Vec<f64>],
) -> Result<Vec<Value>, String> {
    let expected_features = training
        .features
        .first()
        .map(Vec::len)
        .ok_or_else(|| "KNeighborsClassifier has no training data".to_string())?;
    let mut predictions = Vec::with_capacity(features.len());
    for row in features {
        if row.len() != expected_features {
            return Err(format!(
                "prediction row has {} feature(s), but classifier expects {expected_features}",
                row.len()
            ));
        }
        let mut distances = training
            .features
            .iter()
            .enumerate()
            .map(|(index, training_row)| {
                let distance = row
                    .iter()
                    .zip(training_row)
                    .map(|(value, trained)| {
                        let delta = value - trained;
                        delta * delta
                    })
                    .sum::<f64>();
                if distance.is_finite() {
                    Ok((distance, index))
                } else {
                    Err("KNeighborsClassifier distance overflow".to_string())
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        distances.sort_by(|(left_distance, left_index), (right_distance, right_index)| {
            left_distance
                .total_cmp(right_distance)
                .then_with(|| left_index.cmp(right_index))
        });

        let mut votes: Vec<(Value, usize)> = Vec::new();
        for (_, index) in distances.into_iter().take(classifier.neighbors) {
            let label = &training.labels[index];
            if let Some((_, count)) = votes.iter_mut().find(|(candidate, _)| candidate == label) {
                *count += 1;
            } else {
                votes.push((label.clone(), 1));
            }
        }
        let mut winner = votes
            .first()
            .ok_or_else(|| "KNeighborsClassifier has no neighbors to vote".to_string())?;
        for vote in votes.iter().skip(1) {
            if vote.1 > winner.1 {
                winner = vote;
            }
        }
        predictions.push(winner.0.clone());
    }
    Ok(predictions)
}

fn linear_regression(x_values: &[Vec<f64>], y_values: &[f64]) -> Result<Value, String> {
    if x_values.len() != y_values.len() {
        return Err("LinearRegression.fit requires X and y to have equal lengths".to_string());
    }
    let feature_count = x_values
        .first()
        .map(Vec::len)
        .ok_or_else(|| "LinearRegression.fit requires at least one training row".to_string())?;
    if feature_count == 0 || x_values.iter().any(|row| row.len() != feature_count) {
        return Err("LinearRegression.fit requires a rectangular, non-empty X matrix".to_string());
    }
    let row_count = x_values.len();
    let column_count = feature_count + 1;
    if row_count < column_count {
        return Err(format!(
            "LinearRegression.fit needs at least {column_count} rows for {feature_count} feature(s)"
        ));
    }

    let mut design = x_values
        .iter()
        .map(|row| {
            let mut augmented = Vec::with_capacity(column_count);
            augmented.push(1.0);
            augmented.extend_from_slice(row);
            augmented
        })
        .collect::<Vec<_>>();
    let mut target = y_values.to_vec();
    if target.iter().any(|value| !value.is_finite())
        || design.iter().flatten().any(|value| !value.is_finite())
    {
        return Err("LinearRegression.fit encountered non-finite data".to_string());
    }

    let scale = design
        .iter()
        .flatten()
        .map(|value| value.abs())
        .fold(1.0_f64, f64::max);
    let tolerance = f64::EPSILON * row_count.max(column_count) as f64 * scale;
    for column in 0..column_count {
        let norm = design[column..]
            .iter()
            .map(|row| row[column] * row[column])
            .sum::<f64>()
            .sqrt();
        if !norm.is_finite() {
            return Err("LinearRegression.fit encountered floating-point overflow".to_string());
        }
        if norm <= tolerance {
            return Err(if feature_count == 1 {
                "ml.fit requires varying x values".to_string()
            } else {
                "LinearRegression.fit found linearly dependent features".to_string()
            });
        }

        let alpha = if design[column][column] >= 0.0 {
            -norm
        } else {
            norm
        };
        let mut reflector = design[column..]
            .iter()
            .map(|row| row[column])
            .collect::<Vec<_>>();
        reflector[0] -= alpha;
        let reflector_norm = reflector.iter().map(|value| value * value).sum::<f64>();
        if reflector_norm <= tolerance * tolerance || !reflector_norm.is_finite() {
            return Err("LinearRegression.fit found linearly dependent features".to_string());
        }

        for target_column in column..column_count {
            let projection = reflector
                .iter()
                .enumerate()
                .map(|(offset, value)| value * design[column + offset][target_column])
                .sum::<f64>()
                * (2.0 / reflector_norm);
            for (offset, value) in reflector.iter().enumerate() {
                design[column + offset][target_column] -= projection * value;
            }
        }
        let projection = reflector
            .iter()
            .enumerate()
            .map(|(offset, value)| value * target[column + offset])
            .sum::<f64>()
            * (2.0 / reflector_norm);
        for (offset, value) in reflector.iter().enumerate() {
            target[column + offset] -= projection * value;
        }
        design[column][column] = alpha;
        for row in design.iter_mut().skip(column + 1) {
            row[column] = 0.0;
        }
    }

    let mut parameters = vec![0.0; column_count];
    for row in (0..column_count).rev() {
        let remainder = (row + 1..column_count)
            .map(|column| design[row][column] * parameters[column])
            .sum::<f64>();
        parameters[row] = (target[row] - remainder) / design[row][row];
        if !parameters[row].is_finite() {
            return Err("LinearRegression.fit encountered floating-point overflow".to_string());
        }
    }
    let intercept = parameters[0];
    let coefficients = parameters[1..].to_vec();
    Ok(Value::LinearModel(LinearModel {
        coefficients,
        intercept,
    }))
}

fn predict_row(model: &LinearModel, row: &[f64]) -> Result<Value, String> {
    if row.len() != model.coefficients.len() {
        return Err(format!(
            "prediction row has {} feature(s), but model expects {}",
            row.len(),
            model.coefficients.len()
        ));
    }
    let prediction = model
        .coefficients
        .iter()
        .zip(row)
        .map(|(coefficient, value)| coefficient * value)
        .sum::<f64>()
        + model.intercept;
    finite_float(prediction)
}

fn call_ml(name: &str, arguments: &[Value]) -> Result<Value, String> {
    match (name, arguments) {
        ("fit", [x_values, y_values]) => {
            let x_values = numeric_list(x_values, "x values")?;
            let y_values = numeric_list(y_values, "y values")?;
            let rows = x_values.iter().map(|value| vec![*value]).collect::<Vec<_>>();
            linear_regression(&rows, &y_values)
        }
        ("predict", [Value::LinearModel(model), x_value]) => {
            let x_value = numeric_value(x_value)
                .ok_or_else(|| "ml.predict expects a numeric x value".to_string())?;
            predict_row(model, &[x_value])
        }
        ("fit", _) => Err("ml.fit expects two numeric lists".to_string()),
        ("predict", _) => Err("ml.predict expects a model and a numeric x value".to_string()),
        _ => Err(format!("unknown built-in function 'ml.{name}'")),
    }
}

fn call_native_module(module: &str, name: &str, arguments: &[Value]) -> Result<Value, String> {
    match module {
        "math" => call_math(name, arguments),
        "ml" => call_ml(name, arguments),
        "numpy" => call_numpy(name, arguments),
        "sklearn.linear_model" => match (name, arguments) {
            ("LinearRegression", []) => Ok(Value::RegressionEstimator(None)),
            ("LinearRegression", _) => {
                Err("LinearRegression expects no arguments".to_string())
            }
            ("LogisticRegression", []) => Ok(Value::LogisticEstimator(None)),
            ("LogisticRegression", _) => {
                Err("LogisticRegression currently expects no arguments".to_string())
            }
            _ => Err(format!(
                "unknown native function 'sklearn.linear_model.{name}'"
            )),
        },
        "sklearn.neighbors" => match (name, arguments) {
            ("KNeighborsClassifier", []) => Ok(Value::KnnClassifier(KnnClassifierState {
                neighbors: 5,
                training: None,
            })),
            ("KNeighborsClassifier", [Value::Integer(neighbors)]) => {
                let neighbors = usize::try_from(*neighbors)
                    .map_err(|_| "n_neighbors must be a positive integer".to_string())?;
                if neighbors == 0 {
                    return Err("n_neighbors must be a positive integer".to_string());
                }
                Ok(Value::KnnClassifier(KnnClassifierState {
                    neighbors,
                    training: None,
                }))
            }
            ("KNeighborsClassifier", _) => {
                Err("KNeighborsClassifier expects an optional positive integer".to_string())
            }
            _ => Err(format!(
                "unknown native function 'sklearn.neighbors.{name}'"
            )),
        },
        "sklearn.naive_bayes" => match (name, arguments) {
            ("GaussianNB", []) => Ok(Value::GaussianNbEstimator(None)),
            ("GaussianNB", _) => Err("GaussianNB currently expects no arguments".to_string()),
            _ => Err(format!("unknown native function 'sklearn.naive_bayes.{name}'")),
        },
        _ => Err(format!("unknown native module '{module}'")),
    }
}

fn call_numpy(name: &str, arguments: &[Value]) -> Result<Value, String> {
    match (name, arguments) {
        ("array", [Value::List(values)]) => {
            let array = Value::List(values.clone());
            array_shape(&array)?;
            Ok(array)
        }
        ("array", [_]) => Err("numpy.array expects a list or nested list".to_string()),
        ("array", _) => Err("numpy.array expects one list argument".to_string()),
        ("shape", [array]) => array_shape(array)?
            .into_iter()
            .map(|dimension| {
                i64::try_from(dimension)
                    .map(Value::Integer)
                    .map_err(|_| "numpy.shape dimension is too large".to_string())
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Value::List),
        ("shape", _) => Err("numpy.shape expects one array".to_string()),
        ("sum", [array]) => {
            let mut values = Vec::new();
            flatten_numeric(array, &mut values)?;
            finite_float(values.iter().sum())
        }
        ("sum", _) => Err("numpy.sum expects one numeric array".to_string()),
        ("mean" | "std", [array]) => {
            let mut values = Vec::new();
            flatten_numeric(array, &mut values)?;
            if values.is_empty() {
                return Err(format!("numpy.{name} requires a non-empty array"));
            }
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            if !mean.is_finite() {
                return Err(format!("numpy.{name} encountered floating-point overflow"));
            }
            let result = if name == "mean" {
                mean
            } else {
                (values
                    .iter()
                    .map(|value| {
                        let delta = value - mean;
                        delta * delta
                    })
                    .sum::<f64>()
                    / values.len() as f64)
                    .sqrt()
            };
            finite_float(result)
        }
        ("mean" | "std", _) => Err(format!("numpy.{name} expects one numeric array")),
        ("min" | "max", [array]) => {
            let mut values = Vec::new();
            flatten_numeric(array, &mut values)?;
            let result = values
                .into_iter()
                .reduce(|left, right| {
                    if name == "min" {
                        left.min(right)
                    } else {
                        left.max(right)
                    }
                })
                .ok_or_else(|| format!("numpy.{name} requires a non-empty array"))?;
            finite_float(result)
        }
        ("min" | "max", _) => Err(format!("numpy.{name} expects one numeric array")),
        ("dot", [left, right]) => numpy_dot(left, right),
        ("dot", _) => Err("numpy.dot expects two arrays".to_string()),
        ("transpose", [array]) => numpy_transpose(array),
        ("transpose", _) => Err("numpy.transpose expects one two-dimensional array".to_string()),
        _ => Err(format!("unknown native function 'numpy.{name}'")),
    }
}

fn array_shape(value: &Value) -> Result<Vec<usize>, String> {
    let Value::List(values) = value else {
        return Ok(Vec::new());
    };
    let Some(first) = values.first() else {
        return Ok(vec![0]);
    };
    let child_shape = array_shape(first)?;
    for value in values.iter().skip(1) {
        if array_shape(value)? != child_shape {
            return Err("numpy array must be rectangular; ragged arrays are unsupported".to_string());
        }
    }
    let mut shape = Vec::with_capacity(child_shape.len() + 1);
    shape.push(values.len());
    shape.extend(child_shape);
    Ok(shape)
}

fn flatten_numeric(value: &Value, output: &mut Vec<f64>) -> Result<(), String> {
    match value {
        Value::List(values) => {
            for value in values {
                flatten_numeric(value, output)?;
            }
            Ok(())
        }
        _ => {
            let number = numeric_value(value)
                .ok_or_else(|| "array must contain only finite numbers".to_string())?;
            output.push(number);
            Ok(())
        }
    }
}

fn numpy_dot(left: &Value, right: &Value) -> Result<Value, String> {
    let left_shape = array_shape(left)?;
    let right_shape = array_shape(right)?;
    match (left_shape.as_slice(), right_shape.as_slice()) {
        ([left_len], [right_len]) if left_len == right_len => {
            let left = numeric_list(left, "left vector")?;
            let right = numeric_list(right, "right vector")?;
            finite_float(left.iter().zip(right).map(|(a, b)| a * b).sum())
        }
        ([_rows, columns], [vector_len]) if columns == vector_len => {
            let matrix = numeric_matrix(left, "left matrix")?;
            let vector = numeric_list(right, "right vector")?;
            matrix
                .iter()
                .map(|row| finite_float(row.iter().zip(&vector).map(|(a, b)| a * b).sum()))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List)
        }
        ([vector_len], [rows, columns]) if vector_len == rows => {
            let vector = numeric_list(left, "left vector")?;
            let matrix = numeric_matrix(right, "right matrix")?;
            (0..*columns)
                .map(|column| {
                    finite_float(
                        vector
                            .iter()
                            .zip(&matrix)
                            .map(|(value, row)| value * row[column])
                            .sum(),
                    )
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List)
        }
        ([left_rows, left_columns], [right_rows, right_columns])
            if left_columns == right_rows =>
        {
            let left = numeric_matrix(left, "left matrix")?;
            let right = numeric_matrix(right, "right matrix")?;
            (0..*left_rows)
                .map(|row| {
                    (0..*right_columns)
                        .map(|column| {
                            finite_float(
                                (0..*left_columns)
                                    .map(|inner| left[row][inner] * right[inner][column])
                                    .sum(),
                            )
                        })
                        .collect::<Result<Vec<_>, _>>()
                        .map(Value::List)
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List)
        }
        _ => Err("numpy.dot supports compatible one- and two-dimensional arrays".to_string()),
    }
}

fn numpy_transpose(array: &Value) -> Result<Value, String> {
    let shape = array_shape(array)?;
    let [rows, columns] = shape.as_slice() else {
        return Err("numpy.transpose currently expects a two-dimensional array".to_string());
    };
    let matrix = numeric_matrix(array, "array")?;
    (0..*columns)
        .map(|column| {
            (0..*rows)
                .map(|row| finite_float(matrix[row][column]))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List)
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Value::List)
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
    let mut aliases = HashMap::new();
    let mut imported_symbols = HashMap::new();
    for import in imports {
        load_module(
            &import.module,
            project_root,
            &mut functions,
            &mut modules,
            &mut loaded_modules,
            &mut loading_modules,
        )?;
        if let Some(symbol) = import.symbol {
            let imported = match (import.module.as_str(), symbol.as_str()) {
                ("sklearn.linear_model", "LinearRegression") => {
                    "sklearn.linear_model.LinearRegression"
                }
                ("sklearn.neighbors", "KNeighborsClassifier") => {
                    "sklearn.neighbors.KNeighborsClassifier"
                }
                ("sklearn.linear_model", "LogisticRegression") => {
                    "sklearn.linear_model.LogisticRegression"
                }
                ("sklearn.naive_bayes", "GaussianNB") => "sklearn.naive_bayes.GaussianNB",
                _ => {
                    return Err(format!(
                        "native import does not provide '{symbol}' from '{}'",
                        import.module
                    ))
                }
            };
            imported_symbols.insert(symbol, imported.to_string());
        } else {
            let alias = import.alias.unwrap_or_else(|| {
                import
                    .module
                    .rsplit('.')
                    .next()
                    .unwrap_or(&import.module)
                    .to_string()
            });
            aliases.insert(alias, import.module);
        }
    }

    let mut runtime = Runtime::new(functions, modules, aliases, imported_symbols);
    let mut variables = Variables::new();
    match runtime.execute_statements(&statements, &mut variables)? {
        Some(ControlFlow::Return(_)) => {
            return Err("return cannot be used outside a function".to_string())
        }
        Some(ControlFlow::Break) => return Err("'break' cannot be used outside a loop".to_string()),
        Some(ControlFlow::Continue) => {
            return Err("'continue' cannot be used outside a loop".to_string())
        }
        None => {}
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
    if matches!(
        module,
        "math"
            | "ml"
            | "numpy"
            | "sklearn.linear_model"
            | "sklearn.neighbors"
            | "sklearn.naive_bayes"
    ) {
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
                &dependency.module,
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
                "break" => TokenKind::Break,
                "continue" => TokenKind::Continue,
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
        let prediction = run(source)
            .unwrap()
            .trim()
            .parse::<f64>()
            .unwrap();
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
            .map(|line| {
                line.split_once(": ")
                    .unwrap()
                    .1
                    .parse::<f64>()
                    .unwrap()
            })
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
        let result = run(source)
            .unwrap()
            .trim()
            .parse::<f64>()
            .unwrap();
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
