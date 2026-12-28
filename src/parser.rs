use std::collections::{HashMap, HashSet};

use crate::lexer::{Token, TokenKind};

#[derive(Clone, Debug)]
pub(crate) enum Expr {
    Null,
    Integer(i64),
    Float(f64),
    Boolean(bool),
    String(String),
    Variable(String),
    Call(String, Vec<Expr>),
    CallMember(Box<Expr>, String, Vec<Expr>),
    Member(Box<Expr>, String),
    New(String, Vec<Expr>),
    SuperCall(String, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    UnaryMinus(Box<Expr>),
    UnaryNot(Box<Expr>),
    Binary(Box<Expr>, BinaryOp, Box<Expr>),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    And,
    Or,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

#[derive(Clone, Debug)]
pub(crate) struct SpannedStmt {
    pub(crate) line: usize,
    pub(crate) stmt: Stmt,
}

#[derive(Clone, Debug)]
pub(crate) enum Stmt {
    Let(String, Expr),
    Assign(String, Expr),
    AssignIndex(String, Vec<Expr>, Expr),
    AssignMember(String, Vec<String>, Expr),
    Print(Vec<Expr>),
    Expression(Expr),
    If {
        condition: Expr,
        then_body: Vec<SpannedStmt>,
        else_body: Option<Vec<SpannedStmt>>,
    },
    For {
        initializer: (String, Expr),
        condition: Expr,
        update: (String, Expr),
        body: Vec<SpannedStmt>,
    },
    ForIn {
        var_name: String,
        iterable: Expr,
        body: Vec<SpannedStmt>,
    },
    While(Expr, Vec<SpannedStmt>),
    DoWhile(Vec<SpannedStmt>, Expr),
    TryCatch {
        try_body: Vec<SpannedStmt>,
        error_var: String,
        catch_body: Vec<SpannedStmt>,
    },
    Throw(Expr),
    Break,
    Continue,
    Return(Expr),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ValueType {
    Integer,
    Float,
    Boolean,
    String,
    List,
    Any,
}

#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub(crate) parameters: Vec<(String, ValueType)>,
    pub(crate) return_type: Option<ValueType>,
    pub(crate) is_private: bool,
    pub(crate) body: Vec<SpannedStmt>,
    pub(crate) module: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct ClassDecl {
    pub(crate) parent: Option<String>,
    pub(crate) interfaces: Vec<String>,
    pub(crate) private_fields: HashSet<String>,
    pub(crate) methods: HashMap<String, Function>,
}

#[derive(Clone, Debug)]
pub(crate) struct InterfaceDecl {
    pub(crate) required_methods: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct Program {
    pub(crate) imports: Vec<ImportDecl>,
    pub(crate) functions: HashMap<String, Function>,
    pub(crate) classes: HashMap<String, ClassDecl>,
    pub(crate) interfaces: HashMap<String, InterfaceDecl>,
    pub(crate) statements: Vec<SpannedStmt>,
    pub(crate) entry_point: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct ImportDecl {
    pub(crate) module: String,
    pub(crate) alias: Option<String>,
    pub(crate) symbol: Option<String>,
}

const MAX_PARSE_DEPTH: usize = 64;

pub(crate) struct Parser {
    tokens: Vec<Token>,
    current: usize,
    in_function: bool,
    loop_depth: usize,
    depth: usize,
}

impl Parser {
    pub(crate) fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            current: 0,
            in_function: false,
            loop_depth: 0,
            depth: 0,
        }
    }

    fn enter_depth(&mut self) -> Result<(), String> {
        if self.depth >= MAX_PARSE_DEPTH {
            return Err(self.error(&format!(
                "maximum nesting depth ({MAX_PARSE_DEPTH}) exceeded"
            )));
        }
        self.depth += 1;
        Ok(())
    }

    pub(crate) fn parse(&mut self) -> Result<Program, String> {
        let mut program = Program {
            imports: Vec::new(),
            functions: HashMap::new(),
            classes: HashMap::new(),
            interfaces: HashMap::new(),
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
                TokenKind::Interface => {
                    code_started = true;
                    let (name, iface) = self.interface_declaration()?;
                    if program.interfaces.insert(name.clone(), iface).is_some() {
                        return Err(self.error(&format!("interface '{name}' is already defined")));
                    }
                }
                TokenKind::Class => {
                    code_started = true;
                    let (name, class_decl) = self.class_declaration()?;
                    if program.classes.insert(name.clone(), class_decl).is_some() {
                        return Err(self.error(&format!("class '{name}' is already defined")));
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
                    let line = self.peek().line;
                    let stmt = self.statement()?;
                    program.statements.push(SpannedStmt { line, stmt });
                }
            }
        }
        Ok(program)
    }

    fn import_declaration(&mut self) -> Result<ImportDecl, String> {
        if self.matches(&TokenKind::From) {
            let raw_module = self.module_path("expected a module name after 'from'")?;
            let module = crate::aliases::resolve_module(&raw_module)
                .map(str::to_string)
                .unwrap_or(raw_module);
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
            let alias = explicit_alias
                .or_else(|| crate::aliases::default_module_alias(&raw_module).map(str::to_string));
            let module = crate::aliases::resolve_module(&raw_module)
                .map(str::to_string)
                .unwrap_or(raw_module);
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
        self.consume(
            TokenKind::LeftParen,
            "expected '(' after entry function name",
        )?;
        self.consume(
            TokenKind::RightParen,
            "entry functions do not accept parameters",
        )?;
        self.consume(
            TokenKind::LeftBrace,
            "expected '{' before entry function body",
        )?;
        self.in_function = true;
        let body = self.parse_statements(true);
        self.in_function = false;
        Ok((
            name,
            Function {
                parameters: Vec::new(),
                return_type: None,
                is_private: false,
                body: body?,
                module: None,
            },
        ))
    }

    fn interface_declaration(&mut self) -> Result<(String, InterfaceDecl), String> {
        self.advance();
        let name = self.identifier("expected an interface name after 'interface'")?;
        self.consume(TokenKind::LeftBrace, "expected '{' before interface body")?;
        let mut required_methods = Vec::new();
        while !matches!(&self.peek().kind, TokenKind::RightBrace | TokenKind::Eof) {
            self.consume(TokenKind::Def, "expected 'def' in interface body")?;
            let method_name = self.identifier("expected method name in interface")?;
            self.consume(
                TokenKind::LeftParen,
                "expected '(' after interface method name",
            )?;
            while !matches!(&self.peek().kind, TokenKind::RightParen | TokenKind::Eof) {
                self.advance();
            }
            self.consume(
                TokenKind::RightParen,
                "expected ')' after interface parameters",
            )?;
            if self.matches(&TokenKind::Colon) {
                let _ = self.parse_value_type()?;
            }
            self.consume(
                TokenKind::Semicolon,
                "expected ';' after interface method signature",
            )?;
            required_methods.push(method_name);
        }
        self.consume(TokenKind::RightBrace, "expected '}' after interface body")?;
        Ok((name, InterfaceDecl { required_methods }))
    }

    fn class_declaration(&mut self) -> Result<(String, ClassDecl), String> {
        self.advance();
        let name = self.identifier("expected a class name after 'class'")?;
        let parent = if self.matches(&TokenKind::Extends) {
            Some(self.identifier("expected a parent class name after 'extends'")?)
        } else {
            None
        };
        let mut interfaces = Vec::new();
        if self.matches(&TokenKind::Implements) {
            loop {
                interfaces.push(self.identifier("expected an interface name after 'implements'")?);
                if !self.matches(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.consume(TokenKind::LeftBrace, "expected '{' before class body")?;
        let mut methods = HashMap::new();
        let mut private_fields = HashSet::new();
        while !matches!(&self.peek().kind, TokenKind::RightBrace | TokenKind::Eof) {
            let is_private = if self.matches(&TokenKind::Private) {
                true
            } else {
                let _ = self.matches(&TokenKind::Public);
                false
            };
            if matches!(&self.peek().kind, TokenKind::Def) {
                let (method_name, mut method) = self.function_declaration()?;
                method.is_private = is_private;
                if methods.insert(method_name.clone(), method).is_some() {
                    return Err(self.error(&format!("method '{method_name}' is already defined")));
                }
            } else if is_private && matches!(&self.peek().kind, TokenKind::Identifier(_)) {
                let field_name = self.identifier("expected field name after 'private'")?;
                self.consume(
                    TokenKind::Semicolon,
                    "expected ';' after private field declaration",
                )?;
                private_fields.insert(field_name);
            } else {
                return Err(
                    self.error("expected method ('def') or field declaration inside class body")
                );
            }
        }
        self.consume(TokenKind::RightBrace, "expected '}' after class body")?;
        Ok((
            name,
            ClassDecl {
                parent,
                interfaces,
                private_fields,
                methods,
            },
        ))
    }

    fn parse_value_type(&mut self) -> Result<ValueType, String> {
        match self.peek().kind.clone() {
            TokenKind::ReservedKeyword(ref name) if name == "int" => {
                self.advance();
                Ok(ValueType::Integer)
            }
            TokenKind::ReservedKeyword(ref name) if name == "bool" => {
                self.advance();
                Ok(ValueType::Boolean)
            }
            TokenKind::ReservedKeyword(ref name) if name == "float" || name == "double" => {
                self.advance();
                Ok(ValueType::Float)
            }
            TokenKind::Identifier(ref name) if name == "string" || name == "पाठ" => {
                self.advance();
                Ok(ValueType::String)
            }
            TokenKind::Identifier(ref name) if name == "list" || name == "सूची" => {
                self.advance();
                Ok(ValueType::List)
            }
            TokenKind::Identifier(ref name) if name == "any" || name == "कुछभी" => {
                self.advance();
                Ok(ValueType::Any)
            }
            TokenKind::ReservedKeyword(name) => Err(self.error(&format!(
                "parameter type '{name}' is recognized but not supported"
            ))),
            _ => Err(self.error(
                "expected a type such as 'int', 'float', 'bool', 'string', 'list', or 'any'",
            )),
        }
    }

    fn function_declaration(&mut self) -> Result<(String, Function), String> {
        self.advance();
        let name = self.identifier("expected a function name after 'def'")?;
        self.consume(TokenKind::LeftParen, "expected '(' after function name")?;
        let mut parameters: Vec<(String, ValueType)> = Vec::new();
        if !self.matches(&TokenKind::RightParen) {
            loop {
                // Support both TypeScript-style `name: type` and existing `type name`.
                let (parameter, value_type) =
                    if matches!(&self.peek().kind, TokenKind::Identifier(_))
                        && self
                            .tokens
                            .get(self.current + 1)
                            .is_some_and(|t| t.kind == TokenKind::Colon)
                    {
                        let param = self.identifier("expected a parameter name")?;
                        self.consume(TokenKind::Colon, "expected ':' before parameter type")?;
                        let vt = self.parse_value_type()?;
                        (param, vt)
                    } else {
                        let vt = self.parse_value_type()?;
                        let param = self.identifier("expected a parameter name after its type")?;
                        (param, vt)
                    };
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
        let return_type = if self.matches(&TokenKind::Colon) {
            Some(self.parse_value_type()?)
        } else {
            None
        };
        self.consume(TokenKind::LeftBrace, "expected '{' before function body")?;
        self.in_function = true;
        let body = self.parse_statements(true);
        self.in_function = false;
        Ok((
            name,
            Function {
                parameters,
                return_type,
                is_private: false,
                body: body?,
                module: None,
            },
        ))
    }

    fn parse_statements(&mut self, in_block: bool) -> Result<Vec<SpannedStmt>, String> {
        self.enter_depth()?;
        let result = (|| {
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
                    _ => {
                        let line = self.peek().line;
                        let stmt = self.statement()?;
                        statements.push(SpannedStmt { line, stmt });
                    }
                }
            }
        })();
        self.depth -= 1;
        result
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
            TokenKind::Do => {
                self.advance();
                self.consume(TokenKind::LeftBrace, "expected '{' after 'do'")?;
                self.loop_depth += 1;
                let body = self.parse_statements(true);
                self.loop_depth -= 1;
                let body = body?;
                self.consume(TokenKind::While, "expected 'while' after do block")?;
                self.consume(TokenKind::LeftParen, "expected '(' after 'while'")?;
                let condition = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')' after while condition")?;
                self.consume(
                    TokenKind::Semicolon,
                    "expected ';' after do-while statement",
                )?;
                Ok(Stmt::DoWhile(body, condition))
            }
            TokenKind::Try => {
                self.advance();
                self.consume(TokenKind::LeftBrace, "expected '{' after 'try'")?;
                let try_body = self.parse_statements(true)?;
                self.consume(TokenKind::Catch, "expected 'catch' after try block")?;
                self.consume(TokenKind::LeftParen, "expected '(' after 'catch'")?;
                let error_var = self.identifier("expected error variable name in catch")?;
                self.consume(TokenKind::RightParen, "expected ')' after catch variable")?;
                self.consume(TokenKind::LeftBrace, "expected '{' before catch block")?;
                let catch_body = self.parse_statements(true)?;
                Ok(Stmt::TryCatch {
                    try_body,
                    error_var,
                    catch_body,
                })
            }
            TokenKind::Throw => {
                self.advance();
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after throw value")?;
                Ok(Stmt::Throw(value))
            }
            TokenKind::For => {
                self.advance();
                self.consume(TokenKind::LeftParen, "expected '(' after 'for'")?;
                if matches!(&self.peek().kind, TokenKind::Identifier(_))
                    && self
                        .tokens
                        .get(self.current + 1)
                        .is_some_and(|t| t.kind == TokenKind::In)
                {
                    let var_name = self.identifier("expected loop variable name")?;
                    self.consume(TokenKind::In, "expected 'in'")?;
                    let iterable = self.expression()?;
                    self.consume(TokenKind::RightParen, "expected ')' after for-in clause")?;
                    self.consume(TokenKind::LeftBrace, "expected '{' before for-in body")?;
                    self.loop_depth += 1;
                    let body = self.parse_statements(true);
                    self.loop_depth -= 1;
                    return Ok(Stmt::ForIn {
                        var_name,
                        iterable,
                        body: body?,
                    });
                }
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
            TokenKind::Identifier(_) if self.peek_is_index_assign() => {
                let target = self.identifier("expected a variable name")?;
                let mut indices = Vec::new();
                while self.matches(&TokenKind::LeftBracket) {
                    indices.push(self.expression()?);
                    self.consume(TokenKind::RightBracket, "expected ']' after index")?;
                }
                self.consume(TokenKind::Equal, "expected '='")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after index assignment")?;
                Ok(Stmt::AssignIndex(target, indices, value))
            }
            TokenKind::Identifier(_) | TokenKind::This if self.peek_is_member_assign() => {
                let target = match self.advance().kind.clone() {
                    TokenKind::This => "this".to_string(),
                    TokenKind::Identifier(name) => name,
                    _ => unreachable!(),
                };
                let mut fields = Vec::new();
                while self.matches(&TokenKind::Dot) {
                    fields.push(self.identifier("expected a field name after '.'")?);
                }
                self.consume(TokenKind::Equal, "expected '='")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after field assignment")?;
                Ok(Stmt::AssignMember(target, fields, value))
            }
            TokenKind::Identifier(name) if self.peek_next_is_compound_assign() => {
                self.advance();
                let op = match self.advance().kind {
                    TokenKind::PlusEqual => BinaryOp::Add,
                    TokenKind::MinusEqual => BinaryOp::Subtract,
                    _ => unreachable!(),
                };
                let rhs = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after assignment")?;
                let expr = Expr::Binary(Box::new(Expr::Variable(name.clone())), op, Box::new(rhs));
                Ok(Stmt::Assign(name, expr))
            }
            TokenKind::Identifier(name) if self.peek_next_is_equal() => {
                self.advance();
                self.consume(TokenKind::Equal, "expected '='")?;
                let value = self.expression()?;
                self.consume(TokenKind::Semicolon, "expected ';' after assignment")?;
                Ok(Stmt::Assign(name, value))
            }
            TokenKind::Identifier(_) | TokenKind::This | TokenKind::New | TokenKind::Super => {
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
                if self.matches(&TokenKind::Semicolon) {
                    return Ok(Stmt::Return(Expr::Null));
                }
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
                self.enter_depth()?;
                let line = self.peek().line;
                let nested = self.statement();
                self.depth -= 1;
                Some(vec![SpannedStmt {
                    line,
                    stmt: nested?,
                }])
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
        self.enter_depth()?;
        let result = self.logical_or();
        self.depth -= 1;
        result
    }

    fn logical_or(&mut self) -> Result<Expr, String> {
        let mut expr = self.logical_and()?;
        let mut depth_added = 0;
        let result = (|| -> Result<Expr, String> {
            while self.matches(&TokenKind::OrOr) {
                self.enter_depth()?;
                depth_added += 1;
                expr = Expr::Binary(Box::new(expr), BinaryOp::Or, Box::new(self.logical_and()?));
            }
            Ok(expr)
        })();
        self.depth -= depth_added;
        result
    }

    fn logical_and(&mut self) -> Result<Expr, String> {
        let mut expr = self.comparison()?;
        let mut depth_added = 0;
        let result = (|| -> Result<Expr, String> {
            while self.matches(&TokenKind::AndAnd) {
                self.enter_depth()?;
                depth_added += 1;
                expr = Expr::Binary(Box::new(expr), BinaryOp::And, Box::new(self.comparison()?));
            }
            Ok(expr)
        })();
        self.depth -= depth_added;
        result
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
        let mut depth_added = 0;
        let result = (|| -> Result<Expr, String> {
            loop {
                let op = match self.peek().kind.clone() {
                    TokenKind::Plus => BinaryOp::Add,
                    TokenKind::Minus => BinaryOp::Subtract,
                    _ => break,
                };
                self.enter_depth()?;
                depth_added += 1;
                self.advance();
                expr = Expr::Binary(Box::new(expr), op, Box::new(self.multiplication()?));
            }
            Ok(expr)
        })();
        self.depth -= depth_added;
        result
    }

    fn multiplication(&mut self) -> Result<Expr, String> {
        let mut expr = self.unary()?;
        let mut depth_added = 0;
        let result = (|| -> Result<Expr, String> {
            loop {
                let op = match self.peek().kind.clone() {
                    TokenKind::Star => BinaryOp::Multiply,
                    TokenKind::Slash => BinaryOp::Divide,
                    TokenKind::Percent => BinaryOp::Modulo,
                    _ => break,
                };
                self.enter_depth()?;
                depth_added += 1;
                self.advance();
                expr = Expr::Binary(Box::new(expr), op, Box::new(self.unary()?));
            }
            Ok(expr)
        })();
        self.depth -= depth_added;
        result
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if self.matches(&TokenKind::Minus) {
            self.enter_depth()?;
            let result = self.unary().map(|e| Expr::UnaryMinus(Box::new(e)));
            self.depth -= 1;
            return result;
        }
        if self.matches(&TokenKind::Bang) {
            self.enter_depth()?;
            let result = self.unary().map(|e| Expr::UnaryNot(Box::new(e)));
            self.depth -= 1;
            return result;
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.primary()?;
        let mut depth_added = 0;
        let result = (|| -> Result<Expr, String> {
            loop {
                if self.matches(&TokenKind::Dot) {
                    self.enter_depth()?;
                    depth_added += 1;
                    let member = self.identifier("expected a member name after '.'")?;
                    if self.matches(&TokenKind::LeftParen) {
                        expr = Expr::CallMember(Box::new(expr), member, self.arguments()?);
                    } else {
                        expr = Expr::Member(Box::new(expr), member);
                    }
                } else if self.matches(&TokenKind::LeftBracket) {
                    self.enter_depth()?;
                    depth_added += 1;
                    let index = self.expression()?;
                    self.consume(TokenKind::RightBracket, "expected ']' after index")?;
                    expr = Expr::Index(Box::new(expr), Box::new(index));
                } else {
                    break;
                }
            }
            Ok(expr)
        })();
        self.depth -= depth_added;
        result
    }

    fn primary(&mut self) -> Result<Expr, String> {
        let token = self.advance().clone();
        match token.kind {
            TokenKind::Number(value) => Ok(Expr::Integer(value)),
            TokenKind::Float(value) => Ok(Expr::Float(value)),
            TokenKind::True => Ok(Expr::Boolean(true)),
            TokenKind::False => Ok(Expr::Boolean(false)),
            TokenKind::String(value) => Ok(Expr::String(value)),
            TokenKind::Null => Ok(Expr::Null),
            TokenKind::This => Ok(Expr::Variable("this".to_string())),
            TokenKind::Super => {
                self.consume(TokenKind::Dot, "expected '.' after 'super'")?;
                let method = self.identifier("expected method name after 'super.'")?;
                self.consume(TokenKind::LeftParen, "expected '(' after super method name")?;
                let args = self.arguments()?;
                Ok(Expr::SuperCall(method, args))
            }
            TokenKind::New => {
                let class_name = self.identifier("expected a class name after 'new'")?;
                self.consume(TokenKind::LeftParen, "expected '(' after class name")?;
                let args = self.arguments()?;
                Ok(Expr::New(class_name, args))
            }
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
                self.enter_depth()?;
                let expr = self.expression()?;
                self.consume(TokenKind::RightParen, "expected ')' after expression")?;
                self.depth -= 1;
                Ok(expr)
            }
            TokenKind::LeftBracket => {
                self.enter_depth()?;
                let mut values = Vec::new();
                if self.matches(&TokenKind::RightBracket) {
                    self.depth -= 1;
                    return Ok(Expr::List(values));
                }
                loop {
                    values.push(self.expression()?);
                    if self.matches(&TokenKind::RightBracket) {
                        self.depth -= 1;
                        return Ok(Expr::List(values));
                    }
                    self.consume(TokenKind::Comma, "expected ',' between list values")?;
                }
            }
            TokenKind::LeftBrace => {
                self.enter_depth()?;
                let mut entries = Vec::new();
                if self.matches(&TokenKind::RightBrace) {
                    self.depth -= 1;
                    return Ok(Expr::Dict(entries));
                }
                loop {
                    let key = self.expression()?;
                    self.consume(TokenKind::Colon, "expected ':' after dictionary key")?;
                    let val = self.expression()?;
                    entries.push((key, val));
                    if self.matches(&TokenKind::RightBrace) {
                        self.depth -= 1;
                        return Ok(Expr::Dict(entries));
                    }
                    self.consume(TokenKind::Comma, "expected ',' between dictionary entries")?;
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

    fn peek_next_is_compound_assign(&self) -> bool {
        self.tokens
            .get(self.current + 1)
            .is_some_and(|token| matches!(token.kind, TokenKind::PlusEqual | TokenKind::MinusEqual))
    }

    fn peek_is_index_assign(&self) -> bool {
        if !self
            .tokens
            .get(self.current + 1)
            .is_some_and(|t| t.kind == TokenKind::LeftBracket)
        {
            return false;
        }
        let mut depth = 0usize;
        let mut i = self.current + 1;
        while let Some(tok) = self.tokens.get(i) {
            match tok.kind {
                TokenKind::LeftBracket => depth += 1,
                TokenKind::RightBracket => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        if self
                            .tokens
                            .get(i + 1)
                            .is_some_and(|next| next.kind == TokenKind::LeftBracket)
                        {
                            i += 1;
                            continue;
                        }
                        return self
                            .tokens
                            .get(i + 1)
                            .is_some_and(|next| next.kind == TokenKind::Equal);
                    }
                }
                TokenKind::Eof | TokenKind::Semicolon => return false,
                _ => {}
            }
            i += 1;
        }
        false
    }

    fn peek_is_member_assign(&self) -> bool {
        let mut i = self.current + 1;
        let mut saw_dot = false;
        while self.tokens.get(i).is_some_and(|t| t.kind == TokenKind::Dot) {
            if !self
                .tokens
                .get(i + 1)
                .is_some_and(|t| matches!(t.kind, TokenKind::Identifier(_)))
            {
                return false;
            }
            saw_dot = true;
            i += 2;
        }
        saw_dot
            && self
                .tokens
                .get(i)
                .is_some_and(|t| t.kind == TokenKind::Equal)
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
