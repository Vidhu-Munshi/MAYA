use crate::lexer::TokenKind;

pub(crate) fn resolve_keyword(word: &str) -> Option<TokenKind> {
    match word {
        "import" | "आयातय" => Some(TokenKind::Import),
        "from" | "से" => Some(TokenKind::From),
        "as" | "जैसे" => Some(TokenKind::As),
        "def" | "फलनम्" | "फलन" => Some(TokenKind::Def),
        "return" | "प्रत्यर्पय" | "वापस" => Some(TokenKind::Return),
        "if" | "यदि" => Some(TokenKind::If),
        "else" | "अन्यथा" => Some(TokenKind::Else),
        "for" | "प्रत्येक" | "प्रत्येकम्" => Some(TokenKind::For),
        "in" | "में" => Some(TokenKind::In),
        "do" | "करो" => Some(TokenKind::Do),
        "try" | "प्रयास" => Some(TokenKind::Try),
        "catch" | "पकड़" | "पक\u{095C}" => Some(TokenKind::Catch),
        "throw" | "फेंक" => Some(TokenKind::Throw),
        "break" | "विरम" => Some(TokenKind::Break),
        "continue" | "प्रवर्तय" => Some(TokenKind::Continue),
        "let" | "परिवर्त्य" => Some(TokenKind::Let),
        "while" | "यावत्" => Some(TokenKind::While),
        "print" | "दर्शय" | "छापय" => Some(TokenKind::Print),
        "true" | "सत्य" => Some(TokenKind::True),
        "false" | "असत्य" => Some(TokenKind::False),
        "और" => Some(TokenKind::AndAnd),
        "या" => Some(TokenKind::OrOr),
        "नहीं" => Some(TokenKind::Bang),
        "null" | "शून्यम्" => Some(TokenKind::Null),
        "class" | "वर्ग" => Some(TokenKind::Class),
        "extends" | "विस्तार" => Some(TokenKind::Extends),
        "implements" | "कार्यान्वयन" => Some(TokenKind::Implements),
        "interface" | "अंतरापृष्ठ" => Some(TokenKind::Interface),
        "private" | "निजी" => Some(TokenKind::Private),
        "public" | "सार्वजनिक" => Some(TokenKind::Public),
        "new" | "नव" => Some(TokenKind::New),
        "this" | "स्व" => Some(TokenKind::This),
        "super" | "पितृ" => Some(TokenKind::Super),
        "शून्य" => Some(TokenKind::ReservedKeyword("void".to_string())),
        "पूर्णांक" | "पूर्णांकः" => Some(TokenKind::ReservedKeyword("int".to_string())),
        "दशमलव" => Some(TokenKind::ReservedKeyword("float".to_string())),
        "सत्यअसत्य" => Some(TokenKind::ReservedKeyword("bool".to_string())),
        _ => None,
    }
}

pub(crate) fn resolve_module(name: &str) -> Option<&'static str> {
    match name {
        "गणित" => Some("math"),
        "संख्याजाल" => Some("numpy"),
        "यंत्रशिक्षण.रेखीय" => Some("sklearn.linear_model"),
        "यंत्रशिक्षण.निकटतम" => Some("sklearn.neighbors"),
        "यंत्रशिक्षण.गॉसियन" => Some("sklearn.naive_bayes"),
        "तंत्रिका" => Some("nn"),
        "पर्यावरण" => Some("env"),
        "धागा" => Some("thread"),
        "पायथन" => Some("python"),
        "जावा" => Some("java"),
        "दृश्य" => Some("gui"),
        "समय" => Some("time"),
        "फ़ाइल" | "फाइल" => Some("io"),
        _ => None,
    }
}

pub(crate) fn default_module_alias(raw_module: &str) -> Option<&'static str> {
    match raw_module {
        "गणित" => Some("गणित"),
        "संख्याजाल" => Some("एनपी"),
        _ => None,
    }
}

pub(crate) fn resolve_symbol(name: &str) -> &str {
    match name {
        "रैखिकप्रतिगमन" => "LinearRegression",
        "निकटतमवर्गीकरण" => "KNeighborsClassifier",
        "लॉजिस्टिकप्रतिगमन" => "LogisticRegression",
        "गॉसियनNB" | "गॉसियनएनबी" => "GaussianNB",
        _ => name,
    }
}

pub(crate) fn resolve_native_member(name: &str) -> &str {
    match name {
        "सरणि" => "array",
        "आकृति" => "shape",
        "योग" => "sum",
        "माध्य" => "mean",
        "मानकविचलन" => "std",
        "न्यूनतम" => "min",
        "अधिकतम" => "max",
        "अदिशगुणन" => "dot",
        "स्थानांतरण" => "transpose",
        "निरपेक्ष" => "abs",
        "सघन" => "dense",
        "सक्रियण" => "relu",
        "प्राप्त" => "get",
        "स्थापित" => "set",
        "समांतर" => "parallel",
        "स्थापना" => "install",
        "सूची" => "list_packages",
        "चेतावनी" => "alert",
        "खिड़की" => "window",
        "वर्गमूल" => "sqrt",
        "घात" => "pow",
        "तल" => "floor",
        "यादृच्छिक" => "random",
        "समय_मिसे" => "now_ms",
        "समय_सेकंड" => "now_secs",
        "पढ़ो" | "प\u{095D}ो" => "read",
        "लिखो" => "write",
        "मौजूद" => "exists",
        _ => name,
    }
}

pub(crate) fn resolve_attribute(name: &str) -> &str {
    match name {
        "गुणांक_" => "coef_",
        "अंतःखंड_" => "intercept_",
        "वर्ग_" => "classes_",
        _ => name,
    }
}

pub(crate) fn resolve_method(name: &str) -> &str {
    match name {
        "प्रशिक्षण" => "fit",
        "अनुमान" => "predict",
        "संभाव्यताएं" => "predict_proba",
        "अंक" => "score",
        _ => name,
    }
}

pub fn translate_error_hi(message: &str) -> String {
    let mut rest = message;
    let prefix = if let Some(after) = message.strip_prefix("line ") {
        let digits = after.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 && after[digits..].starts_with(": ") {
            let line_num = &after[..digits];
            rest = &after[digits + 2..];
            format!("पंक्ति {line_num}: ")
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    let body = match rest {
        "division by zero" => "शून्य से भाग नहीं दिया जा सकता".to_string(),
        "condition must be a boolean" => {
            "शर्त सत्य/असत्य (boolean) होनी चाहिए".to_string()
        }
        "integer overflow" => "पूर्णांक सीमा से बाहर हो गया".to_string(),
        "list index must be an integer" => "सूची सूचकांक पूर्णांक होना चाहिए".to_string(),
        "list index must not be negative" => "सूची सूचकांक ऋणात्मक नहीं हो सकता".to_string(),
        "unary '-' requires a number" => "ऋणात्मक '-' के लिए संख्या चाहिए".to_string(),
        "operator cannot be used with these value types" => {
            "यह ऑपरेटर इन प्रकारों के साथ उपयोग नहीं किया जा सकता".to_string()
        }
        "floating-point result is out of range" => "दशमलव परिणाम सीमा से बाहर है".to_string(),
        s if s.starts_with("undefined variable '") && s.ends_with('\'') => {
            let name = &s["undefined variable '".len()..s.len() - 1];
            format!("अपरिभाषित चर '{name}'")
        }
        s if s.starts_with("undefined function '") && s.ends_with('\'') => {
            let name = &s["undefined function '".len()..s.len() - 1];
            format!("अपरिभाषित फलन '{name}'")
        }
        s if s.starts_with("list index ") && s.ends_with(" is out of bounds") => {
            let idx = &s["list index ".len()..s.len() - " is out of bounds".len()];
            format!("सूची सूचकांक {idx} सीमा से बाहर है")
        }
        s if s.ends_with(" is not a list") => {
            let name = &s[..s.len() - " is not a list".len()];
            format!("{name} सूची नहीं है")
        }
        s if s.ends_with(" is private") => {
            let name = &s[..s.len() - " is private".len()];
            format!("{name} निजी (private) है")
        }
        s if s.starts_with("argument for '") && s.ends_with("' has the wrong type") => {
            let name = &s["argument for '".len()..s.len() - "' has the wrong type".len()];
            format!("'{name}' के लिए दिया गया मान गलत प्रकार का है")
        }
        s if s.ends_with(" returned the wrong type") => {
            let name = &s[..s.len() - " returned the wrong type".len()];
            format!("{name} ने गलत प्रकार का मान लौटाया")
        }
        s if s.contains("maximum nesting depth") => {
            "अधिकतम नेस्टिंग गहराई पार हो गई".to_string()
        }
        s if s.contains("maximum function call depth") => {
            "अधिकतम फलन कॉल गहराई पार हो गई".to_string()
        }
        s if s.contains("statement limit") || s.contains("step limit") => {
            "अधिकतम कथन सीमा पूरी हो गई".to_string()
        }
        s if s.contains("unterminated block comment") => {
            "ब्लॉक टिप्पणी (/* ... */) बंद नहीं हुई".to_string()
        }
        s if s.contains("unterminated string") => "पाठ (string) बंद नहीं हुआ".to_string(),
        s if s.contains("expected ';'") => "अर्धविराम (';' या '।') अपेक्षित था".to_string(),
        s if s.contains("expected '('") => "'(' अपेक्षित था".to_string(),
        s if s.contains("expected ')'") => "')' अपेक्षित था".to_string(),
        s if s.contains("expected '{'") => "'{' अपेक्षित था".to_string(),
        s if s.contains("expected '}'") => "'}' अपेक्षित था".to_string(),
        s if s.contains("expected ']'") => "']' अपेक्षित था".to_string(),
        other => other.to_string(),
    };
    format!("{prefix}{body}")
}
