use super::token::{Span, Token, TokenKind};

#[derive(Debug, Clone)]
pub struct LexError {
    pub msg:  String,
    pub span: Span,
}

impl LexError {
    fn new(msg: impl Into<String>, span: Span) -> Self {
        Self { msg: msg.into(), span }
    }
}

impl std::fmt::Display for LexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[LexError @ {}] {}", self.span, self.msg)
    }
}

impl std::error::Error for LexError {}


pub struct Lexer {
    chars:  Vec<char>,
    pos:    usize,
    line:   usize,
    col:    usize,
    offset: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self {
            chars:  source.chars().collect(),
            pos:    0,
            line:   1,
            col:    1,
            offset: 0,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        loop {
            let tok = self.next_token()?;
            let done = tok.kind == TokenKind::Eof;
            tokens.push(tok);
            if done { break; }
        }
        Ok(tokens)
    }

    fn next_token(&mut self) -> Result<Token, LexError> {
        self.skip_whitespace_and_comments();

        if self.is_eof() {
            return Ok(Token::new(TokenKind::Eof, self.here(), "EOF"));
        }

        let start = self.here();
        let ch    = self.peek();

        match ch {
            '0'..='9'             => self.lex_number(start),
            'a'..='z' | 'A'..='Z' | '_' => Ok(self.lex_ident_or_keyword(start)),
            '"'                   => self.lex_string(start),
            _                     => self.lex_symbol(start),
        }
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            while !self.is_eof() && self.peek().is_whitespace() {
                self.advance();
            }
            if self.lookahead_two('/', '/') {
                self.advance();
                self.advance();
                while !self.is_eof() && self.peek() != '\n' {
                    self.advance();
                }
                continue;
            }
            if self.lookahead_two('/', '*') {
                self.advance();
                self.advance();
                loop {
                    if self.is_eof() { break; }
                    if self.lookahead_two('*', '/') {
                        self.advance();
                        self.advance();
                        break;
                    }
                    self.advance();
                }
                continue;
            }
            break;
        }
    }

    fn lex_number(&mut self, start: Span) -> Result<Token, LexError> {
        let mut lexeme   = String::new();
        let mut is_float = false;

        while !self.is_eof() && self.peek().is_ascii_digit() {
            lexeme.push(self.advance());
        }

        if !self.is_eof()
            && self.peek() == '.'
            && self.peek_at(1).map_or(false, |c| c.is_ascii_digit())
        {
            is_float = true;
            lexeme.push(self.advance());
            while !self.is_eof() && self.peek().is_ascii_digit() {
                lexeme.push(self.advance());
            }
        }

        if is_float {
            lexeme.parse::<f64>()
                .map(|f| Token::new(TokenKind::Float(f), start, &lexeme))
                .map_err(|_| LexError::new(format!("flotante malformado: `{}`", lexeme), self.here()))
        } else {
            lexeme.parse::<i64>()
                .map(|i| Token::new(TokenKind::Integer(i), start, &lexeme))
                .map_err(|_| LexError::new(format!("entero fuera de rango: `{}`", lexeme), self.here()))
        }
    }

    fn lex_ident_or_keyword(&mut self, start: Span) -> Token {
        let mut lexeme = String::new();
        while !self.is_eof() && (self.peek().is_alphanumeric() || self.peek() == '_') {
            lexeme.push(self.advance());
        }
        let kind = Self::classify_keyword(&lexeme);
        Token::new(kind, start, lexeme)
    }

    fn classify_keyword(word: &str) -> TokenKind {
        match word {
            "if"     => TokenKind::KwIf,
            "else"   => TokenKind::KwElse,
            "for"    => TokenKind::KwFor,
            "while"  => TokenKind::KwWhile,
            "action" => TokenKind::KwAction,
            "class"  => TokenKind::KwClass,
            "return" => TokenKind::KwReturn,
            "let"    => TokenKind::KwLet,
            "in"     => TokenKind::KwIn,
            "self"   => TokenKind::KwSelf,
            "new"    => TokenKind::KwNew,
            "rule"   => TokenKind::KwRule,
            "apply"  => TokenKind::KwApply,
            "to"     => TokenKind::KwTo,
            "target" => TokenKind::KwTarget,
            "true"   => TokenKind::True,
            "false"  => TokenKind::False,
            "null"   => TokenKind::Null,
            _        => TokenKind::Ident(word.to_string()),
        }
    }

    fn lex_string(&mut self, start: Span) -> Result<Token, LexError> {
        self.advance(); // consume "

        let mut value  = String::new();
        let mut lexeme = String::from('"');

        loop {
            if self.is_eof() {
                return Err(LexError::new("string literal sin cerrar", start));
            }
            let ch = self.advance();
            lexeme.push(ch);

            match ch {
                '"'  => break,
                '\\' => {
                    if self.is_eof() {
                        return Err(LexError::new("secuencia de escape incompleta", start));
                    }
                    let esc = self.advance();
                    lexeme.push(esc);
                    match esc {
                        'n'  => value.push('\n'),
                        't'  => value.push('\t'),
                        'r'  => value.push('\r'),
                        '"'  => value.push('"'),
                        '\\' => value.push('\\'),
                        '0'  => value.push('\0'),
                        _    => return Err(LexError::new(
                            format!("escape desconocido: `\\{}`", esc), self.here()
                        )),
                    }
                }
                '\n' => return Err(LexError::new(
                    "salto de línea dentro de string literal (usa \\n)", start
                )),
                _ => value.push(ch),
            }
        }

        Ok(Token::new(TokenKind::Str(value), start, lexeme))
    }

    fn lex_symbol(&mut self, start: Span) -> Result<Token, LexError> {
        let ch   = self.advance();
        let next = if !self.is_eof() { Some(self.peek()) } else { None };

        let (kind, lexeme) = match (ch, next) {
            ('=', Some('=')) => { self.advance(); (TokenKind::EqEq,        "==") }
            ('!', Some('=')) => { self.advance(); (TokenKind::BangEq,      "!=") }
            ('<', Some('=')) => { self.advance(); (TokenKind::LtEq,        "<=") }
            ('>', Some('=')) => { self.advance(); (TokenKind::GtEq,        ">=") }
            ('&', Some('&')) => { self.advance(); (TokenKind::AndAnd,      "&&") }
            ('|', Some('|')) => { self.advance(); (TokenKind::OrOr,        "||") }
            ('.', Some('.')) => { self.advance(); (TokenKind::DotDot,      "..") }
            ('+', Some('=')) => { self.advance(); (TokenKind::PlusAssign,  "+=") }
            ('-', Some('=')) => { self.advance(); (TokenKind::MinusAssign, "-=") }
            ('*', Some('=')) => { self.advance(); (TokenKind::StarAssign,  "*=") }
            ('/', Some('=')) => { self.advance(); (TokenKind::SlashAssign, "/=") }
            ('-', Some('>')) => { self.advance(); (TokenKind::Arrow,       "->") }
            ('+', _) => (TokenKind::Plus,      "+"),
            ('-', _) => (TokenKind::Minus,     "-"),
            ('*', _) => (TokenKind::Star,      "*"),
            ('/', _) => (TokenKind::Slash,     "/"),
            ('%', _) => (TokenKind::Percent,   "%"),
            ('=', _) => (TokenKind::Assign,    "="),
            ('<', _) => (TokenKind::Lt,        "<"),
            ('>', _) => (TokenKind::Gt,        ">"),
            ('!', _) => (TokenKind::Bang,      "!"),
            ('(', _) => (TokenKind::LParen,    "("),
            (')', _) => (TokenKind::RParen,    ")"),
            ('{', _) => (TokenKind::LBrace,    "{"),
            ('}', _) => (TokenKind::RBrace,    "}"),
            ('[', _) => (TokenKind::LBracket,  "["),
            (']', _) => (TokenKind::RBracket,  "]"),
            (',', _) => (TokenKind::Comma,     ","),
            (';', _) => (TokenKind::Semicolon, ";"),
            (':', _) => (TokenKind::Colon,     ":"),
            ('.', _) => (TokenKind::Dot,       "."),
            (c,   _) => return Err(LexError::new(
                format!("carácter inesperado: `{}` (U+{:04X})", c, c as u32), start
            )),
        };

        Ok(Token::new(kind, start, lexeme))
    }

    #[inline]
    fn peek(&self) -> char { self.chars[self.pos] }

    #[inline]
    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    #[inline]
    fn advance(&mut self) -> char {
        let ch = self.chars[self.pos];
        self.pos    += 1;
        self.offset += ch.len_utf8();
        if ch == '\n' { self.line += 1; self.col = 1; }
        else          { self.col  += 1; }
        ch
    }

    #[inline]
    fn is_eof(&self) -> bool { self.pos >= self.chars.len() }

    #[inline]
    fn here(&self) -> Span { Span::new(self.line, self.col, self.offset) }

    #[inline]
    fn lookahead_two(&self, a: char, b: char) -> bool {
        self.pos + 1 < self.chars.len()
            && self.chars[self.pos]     == a
            && self.chars[self.pos + 1] == b
    }
}