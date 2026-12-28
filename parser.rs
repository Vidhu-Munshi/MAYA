use std::collections::HashMap;

use crate::lexer::{Token, TokenKind};

#[derive(Clone, Debug)]
pub(crate) enum Expr {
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
pub(crate) enum BinaryOp {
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
pub(crate) enum Stmt {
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
pub(crate) enum ValueType {
    Integer,
    Float,
    Boolean,
}

#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub(crate) parameters: Vec<(String, ValueType)>,
    pub(crate) body: Vec<Stmt>,
    pub(crate) module: Option<String>,
}

#[derive(Debug)]
pub(crate) struct Program {
    pub(crate) imports: Vec<ImportDecl>,
    pub(crate) functions: HashMap<String, Function>,
    pub(crate) statements: Vec<Stmt>,
    pub(crate) entry_point: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct ImportDecl {
    pub(crate) module: String,
    pub(crate) alias: Option<String>,
    pub(crate) symbol: Option<String>,
}

pub(crate) struct Parser {
    tokens: Vec<Token>,
    current: usize,
    in_function: bool,
    loop_depth: usize,
}

impl Parser {
    pub(crate) fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            current: 0,
            in_function: false,
            loop_depth: 0,
        }
    }

    pub(crate) fn parse(&mut self) -> Result<Program, String> {
        let mut program = Program {
            imports: Vec::new(),
            functions: HashMap::new(),
            statements: Vec::new(),
            entry_point: None,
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
                _ if self.entry_function_start() => {
                    code_started = true;
                    let (name, function) = self.entry_function_declaration()?;
                    if program.entry_point.is_some() {
                        return Err(self.error("only one entry function can be defined"));
                    }
                    if program.functions.insert(name.clone(), function).is_some() {
                        return Err(self.error(&format!("function '{name}' is already defined")));
                    }
                    program.entry_point = Some(name);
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
            let raw_module = self.module_path("expected a module name after 'from'")?;
            let module = match raw_module.as_str() {
                "यंत्रशिक्षण.रेखीय" => "sklearn.linear_model".to_string(),
                "यंत्रशिक्षण.निकटतम" => "sklearn.neighbors".to_string(),
                "यंत्रशिक्षण.गॉसियन" => "sklearn.naive_bayes".to_string(),
                _ => raw_module,
            };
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
            let raw_module = self.module_path("expected a module name after 'import'")?;
            let explicit_alias = if self.matches(&TokenKind::As) {
                Some(self.identifier("expected an alias after 'as'")?)
            } else {
                None
            };
            let alias = explicit_alias.or_else(|| match raw_module.as_str() {
                "गणित" => Some("गणित".to_string()),
                "संख्याजाल" => Some("एनपी".to_string()),
                _ => None,
            });
            let module = match raw_module.as_str() {
                "गणित" => "math".to_string(),
                "संख्याजाल" => "numpy".to_string(),
                _ => raw_module,
            };
            self.consume(TokenKind::Semicolon, "expected ';' after import")?;
            Ok(ImportDecl {
                module,
                alias,
                symbol: None,
            })
        }
    }

    fn entry_function_start(&self) -> bool {
        let Some(next) = self.tokens.get(self.current + 1) else {
            return matches!(
                &self.peek().kind,
                TokenKind::Identifier(name) if name == "main" || name == "मुख्य"
            );
        };
        match &self.peek().kind {
            TokenKind::ReservedKeyword(name)
                if matches!(name.as_str(), "int" | "void" | "bool" | "float") =>
            {
                matches!(&next.kind, TokenKind::Identifier(name)
                    if name == "main" || name == "मुख्य")
            }
            TokenKind::Identifier(name) if name == "main" || name == "मुख्य" => {
                matches!(&next.kind, TokenKind::LeftParen)
            }
            _ => false,
        }
    }

    fn entry_function_declaration(&mut self) -> Result<(String, Function), String> {
        if let TokenKind::ReservedKeyword(ref name) = self.peek().kind {
            if matches!(name.as_str(), "int" | "void" | "bool" | "float") {
                self.advance();
            }
        }
        let name = self.identifier("expected 'main' or 'मुख्य' after the entry return type")?;
        if name != "main" && name != "मुख्य" {
            return Err(self.error("only 'main' or 'मुख्य' can be used as an entry function"));
        }
        self.consume(TokenKind::LeftParen, "expected '(' after entry function name")?;
        self.consume(TokenKind::RightParen, "entry functions do not accept parameters")?;
        self.consume(TokenKind::LeftBrace, "expected '{' before entry function body")?;
        self.in_function = true;
        let body = self.parse_statements(true);
        self.in_function = false;
        Ok((
            name,
            Function {
                parameters: Vec::new(),
                body: body?,
                module: None,
            },
        ))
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
                    TokenKind::ReservedKeyword(ref name) if name == "float" || name == "double" => {
                        self.advance();
                        ValueType::Float
                    }
                    TokenKind::ReservedKeyword(name) => {
                        return Err(self.error(&format!(
                            "parameter type '{name}' is recognized but not supported"
                        )))
                    }
                    _ => {
                        return Err(self
                            .error("expected a parameter type such as 'int', 'float', or 'bool'"))
                    }
                };
                let parameter = self.identifier("expected a parameter name after its type")?;
                if parameters
                    .iter()
                    .any(|(existing, _)| existing == &parameter)
                {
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
                self.consume(
                    TokenKind::Semicolon,
                    "expected ';' after variable declaration",
                )?;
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
            TokenKind::Null => {
                Err(self.error("null literal is recognized but not implemented yet"))
            }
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
