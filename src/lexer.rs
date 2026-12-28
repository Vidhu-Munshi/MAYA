pub(crate) const RESERVED_KEYWORDS: &[&str] = &[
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

pub(crate) fn is_reserved_keyword(word: &str) -> bool {
    RESERVED_KEYWORDS.contains(&word)
}

fn to_ascii_digit(ch: char) -> Option<char> {
    if ch.is_ascii_digit() {
        Some(ch)
    } else if ('\u{0966}'..='\u{096F}').contains(&ch) {
        char::from_u32(('0' as u32) + (ch as u32 - 0x0966))
    } else {
        None
    }
}

fn is_unicode_identifier_part(ch: char) -> bool {
    if matches!(ch, '\u{0964}' | '\u{0965}') {
        return false;
    }
    ch == '_'
        || ch == '\u{200C}'
        || ch == '\u{200D}'
        || ch.is_alphanumeric()
        || ('\u{0300}'..='\u{036f}').contains(&ch)
        || ('\u{0900}'..='\u{109f}').contains(&ch)
}

fn is_unicode_identifier_start(ch: char) -> bool {
    !matches!(ch, '\u{200C}' | '\u{200D}') && is_unicode_identifier_part(ch)
}

fn normalize_nukta(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(ch) = chars.next() {
        if chars.peek() == Some(&'\u{093C}') {
            let precomposed = match ch {
                '\u{0915}' => Some('\u{0958}'), // क़
                '\u{0916}' => Some('\u{0959}'), // ख़
                '\u{0917}' => Some('\u{095A}'), // ग़
                '\u{091C}' => Some('\u{095B}'), // ज़
                '\u{0921}' => Some('\u{095C}'), // ड़
                '\u{0922}' => Some('\u{095D}'), // ढ़
                '\u{092B}' => Some('\u{095E}'), // फ़
                '\u{092F}' => Some('\u{095F}'), // य़
                _ => None,
            };
            if let Some(p) = precomposed {
                chars.next();
                out.push(p);
                continue;
            }
        }
        out.push(ch);
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TokenKind {
    Identifier(String),
    ReservedKeyword(String),
    Number(i64),
    Float(f64),
    Null,
    Class,
    Extends,
    Implements,
    Interface,
    Private,
    Public,
    New,
    This,
    Super,
    Import,
    From,
    As,
    Def,
    Return,
    If,
    Else,
    For,
    In,
    Do,
    Try,
    Catch,
    Throw,
    Break,
    Continue,
    Let,
    While,
    Print,
    String(String),
    True,
    False,
    Plus,
    PlusEqual,
    Minus,
    MinusEqual,
    Star,
    Slash,
    Percent,
    AndAnd,
    OrOr,
    Bang,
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
    Colon,
    Semicolon,
    Eof,
}

#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    pub(crate) line: usize,
    pub(crate) column: usize,
}

pub(crate) fn lex(source: &str) -> Result<Vec<Token>, String> {
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    let mut tokens = Vec::new();
    let mut in_block_comment = false;

    for (line_index, line) in source.lines().enumerate() {
        let line_number = line_index + 1;
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if in_block_comment {
                if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    in_block_comment = false;
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            let ch = chars[i];
            if ch.is_whitespace() {
                i += 1;
                continue;
            }
            if ch == '#' || (ch == '/' && chars.get(i + 1) == Some(&'/')) {
                break;
            }
            if ch == '/' && chars.get(i + 1) == Some(&'*') {
                in_block_comment = true;
                i += 2;
                continue;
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
                '+' if chars.get(i + 1) == Some(&'=') => {
                    i += 1;
                    Some(TokenKind::PlusEqual)
                }
                '+' => Some(TokenKind::Plus),
                '-' if chars.get(i + 1) == Some(&'=') => {
                    i += 1;
                    Some(TokenKind::MinusEqual)
                }
                '-' => Some(TokenKind::Minus),
                '*' => Some(TokenKind::Star),
                '/' => Some(TokenKind::Slash),
                '%' => Some(TokenKind::Percent),
                '&' if chars.get(i + 1) == Some(&'&') => {
                    i += 1;
                    Some(TokenKind::AndAnd)
                }
                '|' if chars.get(i + 1) == Some(&'|') => {
                    i += 1;
                    Some(TokenKind::OrOr)
                }
                '(' => Some(TokenKind::LeftParen),
                ')' => Some(TokenKind::RightParen),
                '{' => Some(TokenKind::LeftBrace),
                '}' => Some(TokenKind::RightBrace),
                '[' => Some(TokenKind::LeftBracket),
                ']' => Some(TokenKind::RightBracket),
                ',' => Some(TokenKind::Comma),
                '.' => Some(TokenKind::Dot),
                ':' => Some(TokenKind::Colon),
                ';' | '।' | '॥' => Some(TokenKind::Semicolon),
                '=' if chars.get(i + 1) == Some(&'=') => {
                    i += 1;
                    Some(TokenKind::EqualEqual)
                }
                '=' => Some(TokenKind::Equal),
                '!' if chars.get(i + 1) == Some(&'=') => {
                    i += 1;
                    Some(TokenKind::BangEqual)
                }
                '!' => Some(TokenKind::Bang),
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

            if let Some(first_digit) = to_ascii_digit(ch) {
                let mut text = String::new();
                text.push(first_digit);
                i += 1;
                while let Some(d) = chars.get(i).and_then(|&c| to_ascii_digit(c)) {
                    text.push(d);
                    i += 1;
                }
                let mut is_float = false;
                if chars.get(i) == Some(&'.')
                    && chars
                        .get(i + 1)
                        .is_some_and(|&next| to_ascii_digit(next).is_some())
                {
                    is_float = true;
                    text.push('.');
                    i += 1;
                    while let Some(d) = chars.get(i).and_then(|&c| to_ascii_digit(c)) {
                        text.push(d);
                        i += 1;
                    }
                }
                if matches!(chars.get(i), Some('e' | 'E')) {
                    let mut exp = i + 1;
                    let sign = match chars.get(exp) {
                        Some(&s @ ('+' | '-')) => {
                            exp += 1;
                            Some(s)
                        }
                        _ => None,
                    };
                    if chars
                        .get(exp)
                        .is_some_and(|&next| to_ascii_digit(next).is_some())
                    {
                        is_float = true;
                        text.push('e');
                        if let Some(s) = sign {
                            text.push(s);
                        }
                        i = exp;
                        while let Some(d) = chars.get(i).and_then(|&c| to_ascii_digit(c)) {
                            text.push(d);
                            i += 1;
                        }
                    }
                }
                if is_float {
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
                } else {
                    let number = text.parse::<i64>().map_err(|_| {
                        format!("line {line_number}, column {column}: integer is out of range")
                    })?;
                    tokens.push(Token {
                        kind: TokenKind::Number(number),
                        line: line_number,
                        column,
                    });
                }
                continue;
            }

            if is_unicode_identifier_start(ch) {
                let start = i;
                i += 1;
                while i < chars.len() && is_unicode_identifier_part(chars[i]) {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().collect();
                let mut name = normalize_nukta(&raw);
                if name == "non"
                    && chars.get(i..).is_some_and(|suffix| {
                        suffix.starts_with(&['-', 's', 'e', 'a', 'l', 'e', 'd'])
                    })
                    && chars
                        .get(i + 7)
                        .is_none_or(|next| !next.is_alphanumeric() && *next != '_')
                {
                    name.push_str("-sealed");
                    i += 7;
                }
                let kind = crate::aliases::resolve_keyword(&name).unwrap_or_else(|| {
                    if is_reserved_keyword(&name) {
                        TokenKind::ReservedKeyword(name)
                    } else {
                        TokenKind::Identifier(name)
                    }
                });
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
    if in_block_comment {
        return Err(format!(
            "line {last_line}, column 1: unterminated block comment"
        ));
    }
    tokens.push(Token {
        kind: TokenKind::Eof,
        line: last_line,
        column: 1,
    });
    Ok(tokens)
}
