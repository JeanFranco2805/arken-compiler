// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Lexer implementation
//
// Estrategia: Lexer de descenso manual sobre un Vec<char>.
// - Sin librerías externas: todo es aritmética de índices + match.
// - Lookahead de 2 chars (suficiente para todos los operadores de ARKEN).
// - Rastreo de línea/columna para mensajes de error precisos.
// ═══════════════════════════════════════════════════════════════════════════

use crate::lexer::token::{Span, Token, TokenKind};

// ── Error de Lexer ────────────────────────────────────────────────────────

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

// ── Lexer ─────────────────────────────────────────────────────────────────

pub struct Lexer {
    /// Fuente convertida a Vec<char> para acceso O(1) por índice.
    chars:  Vec<char>,
    /// Posición actual en `chars`.
    pos:    usize,
    /// Línea actual (1-indexed).
    line:   usize,
    /// Columna actual (1-indexed).
    col:    usize,
    /// Byte offset desde el inicio del archivo.
    offset: usize,
}

impl Lexer {
    /// Crea un Lexer a partir del código fuente como &str.
    pub fn new(source: &str) -> Self {
        Self {
            chars:  source.chars().collect(),
            pos:    0,
            line:   1,
            col:    1,
            offset: 0,
        }
    }

    // ── Punto de entrada público ──────────────────────────────────────────

    /// Convierte todo el código fuente en un vector de tokens.
    /// Retorna `Ok(Vec<Token>)` o `Err(LexError)` ante el primer error.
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

    // ── Loop de escaneo ───────────────────────────────────────────────────

    /// Produce el siguiente token, saltando espacios y comentarios.
    fn next_token(&mut self) -> Result<Token, LexError> {
        self.skip_whitespace_and_comments();

        // Fin del archivo → token especial Eof
        if self.is_eof() {
            return Ok(Token::new(TokenKind::Eof, self.here(), "EOF"));
        }

        let start = self.here();
        let ch    = self.peek();

        match ch {
            // ── Números: enteros y flotantes ───────────────────────────
            '0'..='9' => self.lex_number(start),

            // ── Identificadores y keywords ─────────────────────────────
            'a'..='z' | 'A'..='Z' | '_' => Ok(self.lex_ident_or_keyword(start)),

            // ── String literals ────────────────────────────────────────
            '"' => self.lex_string(start),

            // ── Todo lo demás: operadores y puntuación ─────────────────
            _ => self.lex_symbol(start),
        }
    }

    // ── Whitespace & Comentarios ──────────────────────────────────────────

    /// Salta espacios en blanco, comentarios `//` y bloques `/* */`.
    fn skip_whitespace_and_comments(&mut self) {
        loop {
            // Saltar whitespace
            while !self.is_eof() && self.peek().is_whitespace() {
                self.advance();
            }

            // Comentario de línea: // hasta el final
            if self.lookahead_two('/', '/') {
                self.advance(); // primer /
                self.advance(); // segundo /
                while !self.is_eof() && self.peek() != '\n' {
                    self.advance();
                }
                continue; // volver al inicio del loop (puede haber más whitespace)
            }

            // Comentario de bloque: /* ... */
            if self.lookahead_two('/', '*') {
                self.advance(); // /
                self.advance(); // *
                loop {
                    if self.is_eof() { break; } // sin cerrar: el parser dará error
                    if self.lookahead_two('*', '/') {
                        self.advance(); // *
                        self.advance(); // /
                        break;
                    }
                    self.advance();
                }
                continue;
            }

            break; // nada más que saltar
        }
    }

    // ── Números ───────────────────────────────────────────────────────────

    /// Escanea un entero (`42`) o flotante (`3.14`).
    /// Cuidado con `..`: `5..10` debe producir `Int(5)` + `DotDot` + `Int(10)`.
    fn lex_number(&mut self, start: Span) -> Result<Token, LexError> {
        let mut lexeme = String::new();
        let mut is_float = false;

        // Parte entera
        while !self.is_eof() && self.peek().is_ascii_digit() {
            lexeme.push(self.advance());
        }

        // Parte decimal: solo si `peek() == '.'` Y el siguiente char es dígito
        // (evitar confundir con el operador `..`)
        if !self.is_eof()
            && self.peek() == '.'
            && self.peek_at(1).map_or(false, |c| c.is_ascii_digit())
        {
            is_float = true;
            lexeme.push(self.advance()); // consume el '.'
            while !self.is_eof() && self.peek().is_ascii_digit() {
                lexeme.push(self.advance());
            }
        }

        if is_float {
            lexeme.parse::<f64>()
                .map(|f| Token::new(TokenKind::Float(f), start, &lexeme))
                .map_err(|_| LexError::new(
                    format!("flotante malformado: `{}`", lexeme), self.here()
                ))
        } else {
            lexeme.parse::<i64>()
                .map(|i| Token::new(TokenKind::Integer(i), start, &lexeme))
                .map_err(|_| LexError::new(
                    format!("entero fuera de rango: `{}`", lexeme), self.here()
                ))
        }
    }

    // ── Identificadores & Keywords ────────────────────────────────────────

    /// Escanea un identificador y lo clasifica: keyword o `Ident`.
    fn lex_ident_or_keyword(&mut self, start: Span) -> Token {
        let mut lexeme = String::new();
        while !self.is_eof() && (self.peek().is_alphanumeric() || self.peek() == '_') {
            lexeme.push(self.advance());
        }
        let kind = Self::classify_keyword(&lexeme);
        Token::new(kind, start, lexeme)
    }

    /// Tabla de keywords de ARKEN. Todo lo que no está aquí → `Ident`.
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

    // ── Strings ───────────────────────────────────────────────────────────

    /// Escanea un string literal con soporte para secuencias de escape.
    fn lex_string(&mut self, start: Span) -> Result<Token, LexError> {
        self.advance(); // consume la `"` de apertura

        let mut value  = String::new(); // valor semántico (con escapes procesados)
        let mut lexeme = String::from('"'); // texto crudo del fuente

        loop {
            if self.is_eof() {
                return Err(LexError::new("string literal sin cerrar", start));
            }

            let ch = self.advance();
            lexeme.push(ch);

            match ch {
                '"'  => break, // cierre del string

                '\\' => {
                    // Secuencia de escape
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
                        _ => {
                            return Err(LexError::new(
                                format!("escape desconocido: `\\{}`", esc),
                                self.here(),
                            ));
                        }
                    }
                }

                '\n' => {
                    return Err(LexError::new(
                        "salto de línea dentro de string literal (usa \\n)",
                        start,
                    ));
                }

                _ => value.push(ch),
            }
        }

        Ok(Token::new(TokenKind::Str(value), start, lexeme))
    }

    // ── Operadores & Puntuación ───────────────────────────────────────────

    /// Escanea operadores de 1 o 2 caracteres y puntuación.
    fn lex_symbol(&mut self, start: Span) -> Result<Token, LexError> {
        // Consumimos el primer char y miramos el siguiente sin consumirlo.
        let ch   = self.advance();
        let next = if !self.is_eof() { Some(self.peek()) } else { None };

        // Macro local para consumir el segundo char de un operador de 2 chars.
        // El match devuelve (TokenKind, lexeme_str).
        let (kind, lexeme) = match (ch, next) {

            // ── Operadores de 2 chars ──────────────────────────────────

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

            // ── Operadores de 1 char ───────────────────────────────────

            ('+', _) => (TokenKind::Plus,      "+"),
            ('-', _) => (TokenKind::Minus,     "-"),
            ('*', _) => (TokenKind::Star,      "*"),
            ('/', _) => (TokenKind::Slash,     "/"),
            ('%', _) => (TokenKind::Percent,   "%"),
            ('=', _) => (TokenKind::Assign,    "="),
            ('<', _) => (TokenKind::Lt,        "<"),
            ('>', _) => (TokenKind::Gt,        ">"),
            ('!', _) => (TokenKind::Bang,      "!"),

            // ── Delimitadores ──────────────────────────────────────────

            ('(', _) => (TokenKind::LParen,    "("),
            (')', _) => (TokenKind::RParen,    ")"),
            ('{', _) => (TokenKind::LBrace,    "{"),
            ('}', _) => (TokenKind::RBrace,    "}"),
            ('[', _) => (TokenKind::LBracket,  "["),
            (']', _) => (TokenKind::RBracket,  "]"),

            // ── Puntuación ─────────────────────────────────────────────

            (',', _) => (TokenKind::Comma,     ","),
            (';', _) => (TokenKind::Semicolon, ";"),
            (':', _) => (TokenKind::Colon,     ":"),
            ('.', _) => (TokenKind::Dot,       "."),

            // ── Carácter no reconocido ─────────────────────────────────

            (c, _) => {
                return Err(LexError::new(
                    format!("carácter inesperado: `{}` (U+{:04X})", c, c as u32),
                    start,
                ));
            }
        };

        Ok(Token::new(kind, start, lexeme))
    }

    // ── Primitivas del cursor ─────────────────────────────────────────────

    /// Lee el char actual SIN avanzar.
    #[inline]
    fn peek(&self) -> char {
        // Solo llamar cuando !is_eof()
        self.chars[self.pos]
    }

    /// Lee el char en `pos + offset` SIN avanzar. Retorna None si OOB.
    #[inline]
    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    /// Lee el char actual, avanza el cursor y actualiza línea/columna.
    #[inline]
    fn advance(&mut self) -> char {
        let ch = self.chars[self.pos];
        self.pos    += 1;
        self.offset += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col   = 1;
        } else {
            self.col += 1;
        }
        ch
    }

    /// ¿Llegamos al final del archivo?
    #[inline]
    fn is_eof(&self) -> bool {
        self.pos >= self.chars.len()
    }

    /// Posición actual como Span (para marcar el inicio de un token).
    #[inline]
    fn here(&self) -> Span {
        Span::new(self.line, self.col, self.offset)
    }

    /// Lookahead de 2 chars sin consumir: `chars[pos] == a && chars[pos+1] == b`.
    /// Seguro en los bordes: retorna false si no hay suficientes chars.
    #[inline]
    fn lookahead_two(&self, a: char, b: char) -> bool {
        // pos+1 < len garantiza que pos y pos+1 son válidos
        self.pos + 1 < self.chars.len()
            && self.chars[self.pos]     == a
            && self.chars[self.pos + 1] == b
    }
}