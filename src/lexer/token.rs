// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Lexer: Token definitions
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Integer(i64),
    Float(f64),
    Str(String),
    True,
    False,
    Null,

    Ident(String),

    KwIf,
    KwElse,
    KwFor,
    KwWhile,
    KwAction,
    KwClass,
    KwReturn,
    KwLet,
    KwIn,
    KwSelf,
    KwNew,

    KwRule,
    KwApply,
    KwTo,
    KwTarget,

    Plus,
    Minus,
    Star,
    Slash,
    Percent,

    Assign,
    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,

    EqEq,
    BangEq,
    Lt,
    Gt,
    LtEq,
    GtEq,

    AndAnd,
    OrOr,
    Bang,

    DotDot,

    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,

    Comma,
    Semicolon,
    Colon,
    Dot,
    Arrow,
    Eof,
}

impl std::fmt::Display for TokenKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenKind::Integer(n)  => write!(f, "Int({})", n),
            TokenKind::Float(n)    => write!(f, "Float({})", n),
            TokenKind::Str(s)      => write!(f, "Str({:?})", s),
            TokenKind::True        => write!(f, "true"),
            TokenKind::False       => write!(f, "false"),
            TokenKind::Null        => write!(f, "null"),
            TokenKind::Ident(s)    => write!(f, "Ident({})", s),
            TokenKind::KwIf        => write!(f, "if"),
            TokenKind::KwElse      => write!(f, "else"),
            TokenKind::KwFor       => write!(f, "for"),
            TokenKind::KwWhile     => write!(f, "while"),
            TokenKind::KwAction    => write!(f, "action"),
            TokenKind::KwClass     => write!(f, "class"),
            TokenKind::KwReturn    => write!(f, "return"),
            TokenKind::KwLet       => write!(f, "let"),
            TokenKind::KwIn        => write!(f, "in"),
            TokenKind::KwSelf      => write!(f, "self"),
            TokenKind::KwNew       => write!(f, "new"),
            TokenKind::KwRule      => write!(f, "rule"),
            TokenKind::KwApply     => write!(f, "apply"),
            TokenKind::KwTo        => write!(f, "to"),
            TokenKind::KwTarget    => write!(f, "target"),
            TokenKind::Plus        => write!(f, "+"),
            TokenKind::Minus       => write!(f, "-"),
            TokenKind::Star        => write!(f, "*"),
            TokenKind::Slash       => write!(f, "/"),
            TokenKind::Percent     => write!(f, "%"),
            TokenKind::Assign      => write!(f, "="),
            TokenKind::PlusAssign  => write!(f, "+="),
            TokenKind::MinusAssign => write!(f, "-="),
            TokenKind::StarAssign  => write!(f, "*="),
            TokenKind::SlashAssign => write!(f, "/="),
            TokenKind::EqEq        => write!(f, "=="),
            TokenKind::BangEq      => write!(f, "!="),
            TokenKind::Lt          => write!(f, "<"),
            TokenKind::Gt          => write!(f, ">"),
            TokenKind::LtEq        => write!(f, "<="),
            TokenKind::GtEq        => write!(f, ">="),
            TokenKind::AndAnd      => write!(f, "&&"),
            TokenKind::OrOr        => write!(f, "||"),
            TokenKind::Bang        => write!(f, "!"),
            TokenKind::DotDot      => write!(f, ".."),
            TokenKind::LParen      => write!(f, "("),
            TokenKind::RParen      => write!(f, ")"),
            TokenKind::LBrace      => write!(f, "{{"),
            TokenKind::RBrace      => write!(f, "}}"),
            TokenKind::LBracket    => write!(f, "["),
            TokenKind::RBracket    => write!(f, "]"),
            TokenKind::Comma       => write!(f, ","),
            TokenKind::Semicolon   => write!(f, ";"),
            TokenKind::Colon       => write!(f, ":"),
            TokenKind::Dot         => write!(f, "."),
            TokenKind::Arrow       => write!(f, "->"),
            TokenKind::Eof         => write!(f, "EOF"),
        }
    }
}


#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub line:   usize,
    pub col:    usize,
    pub offset: usize,
}

impl Span {
    pub fn new(line: usize, col: usize, offset: usize) -> Self {
        Self { line, col, offset }
    }
}

impl std::fmt::Display for Span {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "línea {}:{}", self.line, self.col)
    }
}


#[derive(Debug, Clone)]
pub struct Token {
    pub kind:   TokenKind,
    pub span:   Span,
    pub lexeme: String,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span, lexeme: impl Into<String>) -> Self {
        Self { kind, span, lexeme: lexeme.into() }
    }
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:<22} `{:<12}` @ {}",
               format!("{}", self.kind),
               self.lexeme,
               self.span
        )
    }
}