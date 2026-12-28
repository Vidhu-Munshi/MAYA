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

fn is_unicode_identifier_part(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic() || ch.is_alphanumeric()
        || ('\u{0300}'..='\u{036f}').contains(&ch)
        || ('\u{0900}'..='\u{109f}').contains(&ch)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TokenKind {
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
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    pub(crate) line: usize,
    pub(crate) column: usize,
}

pub(crate) fn lex(source: &str) -> Result<Vec<Token>, String> {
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

            if is_unicode_identifier_part(ch) {
                let start = i;
                i += 1;
                while i < chars.len() && is_unicode_identifier_part(chars[i]) {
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
                    "आयातय" => TokenKind::Import,
                    "from" => TokenKind::From,
                    "से" => TokenKind::From,
                    "as" => TokenKind::As,
                    "जैसे" | "नाम" => TokenKind::As,
                    "def" => TokenKind::Def,
                    "फलनम्" | "फलन" => TokenKind::Def,
                    "return" => TokenKind::Return,
                    "प्रत्यर्पय" | "वापस" => TokenKind::Return,
                    "if" => TokenKind::If,
                    "यदि" => TokenKind::If,
                    "else" => TokenKind::Else,
                    "अन्यथा" => TokenKind::Else,
                    "for" => TokenKind::For,
                    "प्रत्येक" | "प्रत्येकम्" => TokenKind::For,
                    "break" => TokenKind::Break,
                    "विरम" => TokenKind::Break,
                    "continue" => TokenKind::Continue,
                    "प्रवर्तय" => TokenKind::Continue,
                    "let" => TokenKind::Let,
                    "परिवर्त्य" => TokenKind::Let,
                    "while" => TokenKind::While,
                    "यावत्" => TokenKind::While,
                    "print" => TokenKind::Print,
                    "दर्शय" | "छापय" => TokenKind::Print,
                    "true" => TokenKind::True,
                    "सत्य" => TokenKind::True,
                    "false" => TokenKind::False,
                    "असत्य" => TokenKind::False,
                    "null" => TokenKind::Null,
                    "शून्य" => TokenKind::ReservedKeyword("void".to_string()),
                    "शून्यम्" => TokenKind::Null,
                    "पूर्णांक" | "पूर्णांकः" => TokenKind::ReservedKeyword("int".to_string()),
                    "दशमलव" => TokenKind::ReservedKeyword("float".to_string()),
                    "सत्यअसत्य" => TokenKind::ReservedKeyword("bool".to_string()),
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
