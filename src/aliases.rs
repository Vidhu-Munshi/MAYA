use crate::lexer::TokenKind;

pub(crate) fn resolve_keyword(word: &str) -> Option<TokenKind> {
    match word {
        "import" | "आयातय" => Some(TokenKind::Import),
        "from" | "से" => Some(TokenKind::From),
        "as" | "जैसे" | "नाम" => Some(TokenKind::As),
        "def" | "फलनम्" | "फलन" => Some(TokenKind::Def),
        "return" | "प्रत्यर्पय" | "वापस" => Some(TokenKind::Return),
        "if" | "यदि" => Some(TokenKind::If),
        "else" | "अन्यथा" => Some(TokenKind::Else),
        "for" | "प्रत्येक" | "प्रत्येकम्" => Some(TokenKind::For),
        "break" | "विरम" => Some(TokenKind::Break),
        "continue" | "प्रवर्तय" => Some(TokenKind::Continue),
        "let" | "परिवर्त्य" => Some(TokenKind::Let),
        "while" | "यावत्" => Some(TokenKind::While),
        "print" | "दर्शय" | "छापय" => Some(TokenKind::Print),
        "true" | "सत्य" => Some(TokenKind::True),
        "false" | "असत्य" => Some(TokenKind::False),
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
