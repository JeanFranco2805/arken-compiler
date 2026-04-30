// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Recursive Descent Parser
//
// Estrategia: descenso recursivo manual.
// Entrada:  Vec<Token>  (output del Lexer)
// Salida:   Program     (raíz del AST)
//
// ═══════════════════════════════════════════════════════════════════════════

use crate::lexer::token::{Span, Token, TokenKind};
use crate::parser::ast::*;

// ── Error de Parser ───────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ParseError {
    pub msg:  String,
    pub span: Span,
}

impl ParseError {
    fn new(msg: impl Into<String>, span: Span) -> Self {
        Self { msg: msg.into(), span }
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[ParseError @ {}] {}", self.span, self.msg)
    }
}

impl std::error::Error for ParseError {}

// ── Parser ────────────────────────────────────────────────────────────────

pub struct Parser {
    tokens: Vec<Token>,
    pos:    usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    // ── Punto de entrada ──────────────────────────────────────────────────

    pub fn parse(&mut self) -> Result<Program, ParseError> {
        let mut stmts = Vec::new();
        while !self.is_eof() {
            stmts.push(self.parse_stmt()?);
        }
        Ok(Program { stmts })
    }

    // ═══════════════════════════════════════════════════════════════════════
    // SENTENCIAS
    // ═══════════════════════════════════════════════════════════════════════

    fn parse_stmt(&mut self) -> Result<Stmt, ParseError> {
        match self.peek_kind() {
            TokenKind::KwClass  => self.parse_class_decl().map(Stmt::ClassDecl),
            TokenKind::KwAction => self.parse_action_decl().map(Stmt::ActionDecl),
            TokenKind::KwRule   => self.parse_rule_decl().map(Stmt::RuleDecl),
            TokenKind::KwApply  => self.parse_apply_stmt().map(Stmt::ApplyStmt),
            TokenKind::KwLet    => self.parse_let_stmt().map(Stmt::Let),
            TokenKind::KwIf     => self.parse_if_stmt().map(Stmt::If),
            TokenKind::KwFor    => self.parse_for_stmt().map(Stmt::For),
            TokenKind::KwWhile  => self.parse_while_stmt().map(Stmt::While),
            TokenKind::KwReturn => self.parse_return_stmt().map(Stmt::Return),
            TokenKind::LBrace   => self.parse_block().map(Stmt::Block),
            _                   => self.parse_expr_stmt().map(Stmt::ExprStmt),
        }
    }

    // ── class ─────────────────────────────────────────────────────────────

    fn parse_class_decl(&mut self) -> Result<ClassDecl, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwClass)?;
        let name = self.expect_ident()?;
        self.expect(TokenKind::LBrace)?;

        let mut fields = Vec::new();
        while !self.check(TokenKind::RBrace) && !self.is_eof() {
            let fspan = self.current_span();
            self.expect(TokenKind::KwLet)?;
            let fname = self.expect_ident()?;
            self.expect(TokenKind::Colon)?;
            let ty = self.parse_type_annotation()?;
            self.expect(TokenKind::Semicolon)?;
            fields.push(FieldDecl { name: fname, ty, span: fspan });
        }

        self.expect(TokenKind::RBrace)?;
        Ok(ClassDecl { name, fields, span })
    }

    // ── action ────────────────────────────────────────────────────────────

    fn parse_action_decl(&mut self) -> Result<ActionDecl, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwAction)?;
        let name = self.expect_ident()?;

        // Parámetros: (nombre: Tipo, ...)
        self.expect(TokenKind::LParen)?;
        let params = self.parse_params()?;
        self.expect(TokenKind::RParen)?;

        // Tipo de retorno opcional: -> Tipo
        let return_type = if self.check(TokenKind::Arrow) {
            self.advance();
            Some(self.parse_type_annotation()?)
        } else {
            None
        };

        let body = self.parse_block()?;
        Ok(ActionDecl { name, params, return_type, body, span })
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, ParseError> {
        let mut params = Vec::new();
        while !self.check(TokenKind::RParen) && !self.is_eof() {
            let pspan = self.current_span();
            let pname = self.expect_ident()?;
            self.expect(TokenKind::Colon)?;
            let ty = self.parse_type_annotation()?;
            params.push(Param { name: pname, ty, span: pspan });
            if !self.check(TokenKind::RParen) {
                self.expect(TokenKind::Comma)?;
            }
        }
        Ok(params)
    }

    // ── rule ──────────────────────────────────────────────────────────────

    fn parse_rule_decl(&mut self) -> Result<RuleDecl, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwRule)?;
        let name = self.expect_ident()?;
        self.expect(TokenKind::LBrace)?;

        let mut targets = Vec::new();
        while !self.check(TokenKind::RBrace) && !self.is_eof() {
            targets.push(self.parse_rule_target()?);
        }

        self.expect(TokenKind::RBrace)?;
        Ok(RuleDecl { name, targets, span })
    }

    fn parse_rule_target(&mut self) -> Result<RuleTarget, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwTarget)?;
        let class_name = self.expect_ident()?;
        self.expect(TokenKind::Dot)?;
        let field_name = self.expect_ident()?;
        self.expect(TokenKind::LBrace)?;

        let mut body = Vec::new();
        while !self.check(TokenKind::RBrace) && !self.is_eof() {
            let cspan = self.current_span();
            let expr  = self.parse_expr()?;
            // los constraints no necesitan ; obligatorio
            let _ = self.consume_if(TokenKind::Semicolon);
            body.push(RuleConstraint { expr, span: cspan });
        }

        self.expect(TokenKind::RBrace)?;
        Ok(RuleTarget { class_name, field_name, body, span })
    }

    // ── apply ─────────────────────────────────────────────────────────────

    fn parse_apply_stmt(&mut self) -> Result<ApplyStmt, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwApply)?;
        let rule_name  = self.expect_ident()?;
        self.expect(TokenKind::KwTo)?;
        let class_name = self.expect_ident()?;
        self.expect(TokenKind::Semicolon)?;
        Ok(ApplyStmt { rule_name, class_name, span })
    }

    // ── let ───────────────────────────────────────────────────────────────

    fn parse_let_stmt(&mut self) -> Result<LetStmt, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwLet)?;
        let name = self.expect_ident()?;

        // Tipo opcional: `: Int`
        let ty = if self.check(TokenKind::Colon) {
            self.advance();
            Some(self.parse_type_annotation()?)
        } else {
            None
        };

        self.expect(TokenKind::Assign)?;
        let value = self.parse_expr()?;
        self.expect(TokenKind::Semicolon)?;
        Ok(LetStmt { name, ty, value, span })
    }

    // ── if / else ─────────────────────────────────────────────────────────

    fn parse_if_stmt(&mut self) -> Result<IfStmt, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwIf)?;
        let condition  = self.parse_expr()?;
        let then_block = self.parse_block()?;

        let else_block = if self.check(TokenKind::KwElse) {
            self.advance();
            if self.check(TokenKind::KwIf) {
                // else if → recursión
                let inner = self.parse_if_stmt()?;
                Some(Box::new(ElseBranch::If(inner)))
            } else {
                let block = self.parse_block()?;
                Some(Box::new(ElseBranch::Block(block)))
            }
        } else {
            None
        };

        Ok(IfStmt { condition, then_block, else_block, span })
    }

    // ── for ───────────────────────────────────────────────────────────────

    fn parse_for_stmt(&mut self) -> Result<ForStmt, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwFor)?;
        let var = self.expect_ident()?;
        self.expect(TokenKind::KwIn)?;
        let from = self.parse_expr()?;
        self.expect(TokenKind::DotDot)?;
        let to   = self.parse_expr()?;
        let body = self.parse_block()?;
        Ok(ForStmt { var, from, to, body, span })
    }

    // ── while ─────────────────────────────────────────────────────────────

    fn parse_while_stmt(&mut self) -> Result<WhileStmt, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwWhile)?;
        let condition = self.parse_expr()?;
        let body      = self.parse_block()?;
        Ok(WhileStmt { condition, body, span })
    }

    // ── return ────────────────────────────────────────────────────────────

    fn parse_return_stmt(&mut self) -> Result<ReturnStmt, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::KwReturn)?;

        let value = if self.check(TokenKind::Semicolon) {
            None
        } else {
            Some(self.parse_expr()?)
        };

        self.expect(TokenKind::Semicolon)?;
        Ok(ReturnStmt { value, span })
    }

    // ── block ─────────────────────────────────────────────────────────────

    fn parse_block(&mut self) -> Result<Block, ParseError> {
        let span = self.current_span();
        self.expect(TokenKind::LBrace)?;

        let mut stmts = Vec::new();
        while !self.check(TokenKind::RBrace) && !self.is_eof() {
            stmts.push(self.parse_stmt()?);
        }

        self.expect(TokenKind::RBrace)?;
        Ok(Block { stmts, span })
    }

    // ── expr stmt ─────────────────────────────────────────────────────────

    fn parse_expr_stmt(&mut self) -> Result<ExprStmt, ParseError> {
        let span = self.current_span();
        let expr = self.parse_expr()?;
        self.expect(TokenKind::Semicolon)?;
        Ok(ExprStmt { expr, span })
    }


    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_assignment()
    }

    // Nivel 1 — asignación (asociativa derecha)
    fn parse_assignment(&mut self) -> Result<Expr, ParseError> {
        let expr = self.parse_or()?;

        let assign_op = match self.peek_kind() {
            TokenKind::Assign      => Some(AssignOp::Assign),
            TokenKind::PlusAssign  => Some(AssignOp::AddAssign),
            TokenKind::MinusAssign => Some(AssignOp::SubAssign),
            TokenKind::StarAssign  => Some(AssignOp::MulAssign),
            TokenKind::SlashAssign => Some(AssignOp::DivAssign),
            _                      => None,
        };

        if let Some(op) = assign_op {
            let span = self.current_span();
            self.advance();
            let value  = self.parse_assignment()?;

            let target = expr_to_assign_target(expr, &span)?;
            return Ok(Expr::Assign(Box::new(AssignExpr { target, op, value, span })));
        }

        Ok(expr)
    }

    // Nivel 2 — ||
    fn parse_or(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_and()?;
        while self.check(TokenKind::OrOr) {
            let span = self.current_span(); self.advance();
            let right = self.parse_and()?;
            left = Expr::Binary(Box::new(BinaryExpr { left, op: BinaryOp::Or, right, span }));
        }
        Ok(left)
    }

    // Nivel 3 — &&
    fn parse_and(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_equality()?;
        while self.check(TokenKind::AndAnd) {
            let span = self.current_span(); self.advance();
            let right = self.parse_equality()?;
            left = Expr::Binary(Box::new(BinaryExpr { left, op: BinaryOp::And, right, span }));
        }
        Ok(left)
    }

    // Nivel 4 — == !=
    fn parse_equality(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_comparison()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::EqEq   => BinaryOp::Eq,
                TokenKind::BangEq => BinaryOp::NotEq,
                _                 => break,
            };
            let span = self.current_span(); self.advance();
            let right = self.parse_comparison()?;
            left = Expr::Binary(Box::new(BinaryExpr { left, op, right, span }));
        }
        Ok(left)
    }

    // Nivel 5 — < > <= >=
    fn parse_comparison(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_addition()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Lt   => BinaryOp::Lt,
                TokenKind::Gt   => BinaryOp::Gt,
                TokenKind::LtEq => BinaryOp::LtEq,
                TokenKind::GtEq => BinaryOp::GtEq,
                _               => break,
            };
            let span = self.current_span(); self.advance();
            let right = self.parse_addition()?;
            left = Expr::Binary(Box::new(BinaryExpr { left, op, right, span }));
        }
        Ok(left)
    }

    // Nivel 6 — + -
    fn parse_addition(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_multiplication()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Plus  => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _                => break,
            };
            let span = self.current_span(); self.advance();
            let right = self.parse_multiplication()?;
            left = Expr::Binary(Box::new(BinaryExpr { left, op, right, span }));
        }
        Ok(left)
    }

    // Nivel 7 — * / %
    fn parse_multiplication(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Star    => BinaryOp::Mul,
                TokenKind::Slash   => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Mod,
                _                  => break,
            };
            let span = self.current_span(); self.advance();
            let right = self.parse_unary()?;
            left = Expr::Binary(Box::new(BinaryExpr { left, op, right, span }));
        }
        Ok(left)
    }

    // Nivel 8 — ! -
    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        let span = self.current_span();
        match self.peek_kind() {
            TokenKind::Bang => {
                self.advance();
                let operand = self.parse_unary()?;
                Ok(Expr::Unary(Box::new(UnaryExpr { op: UnaryOp::Not, operand, span })))
            }
            TokenKind::Minus => {
                self.advance();
                let operand = self.parse_unary()?;
                Ok(Expr::Unary(Box::new(UnaryExpr { op: UnaryOp::Neg, operand, span })))
            }
            _ => self.parse_postfix()
        }
    }

    // Nivel 9 — acceso a campo `.campo`, llamada `()`, índice `[]`
    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;

        loop {
            let span = self.current_span();
            match self.peek_kind() {
                // obj.campo  o  obj.metodo()
                TokenKind::Dot => {
                    self.advance();
                    let field = self.expect_ident()?;
                    expr = Expr::FieldAccess(Box::new(FieldAccessExpr {
                        object: expr,
                        field,
                        span,
                    }));
                }

                // llamada: expr(args)
                TokenKind::LParen => {
                    self.advance();
                    let args = self.parse_args()?;
                    self.expect(TokenKind::RParen)?;
                    expr = Expr::Call(Box::new(CallExpr { callee: expr, args, span }));
                }

                // índice: expr[idx]
                TokenKind::LBracket => {
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(TokenKind::RBracket)?;
                    expr = Expr::Index(Box::new(IndexExpr { object: expr, index, span }));
                }

                _ => break,
            }
        }

        Ok(expr)
    }

    fn parse_args(&mut self) -> Result<Vec<Expr>, ParseError> {
        let mut args = Vec::new();
        while !self.check(TokenKind::RParen) && !self.is_eof() {
            args.push(self.parse_expr()?);
            if !self.check(TokenKind::RParen) {
                self.expect(TokenKind::Comma)?;
            }
        }
        Ok(args)
    }

    // Nivel 10 — primarios
    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let span = self.current_span();

        match self.peek_kind().clone() {
            TokenKind::Integer(n) => { self.advance(); Ok(Expr::Integer(n, span)) }
            TokenKind::Float(f)   => { self.advance(); Ok(Expr::Float(f, span)) }
            TokenKind::Str(s)     => { self.advance(); Ok(Expr::Str(s, span)) }
            TokenKind::True       => { self.advance(); Ok(Expr::Bool(true, span)) }
            TokenKind::False      => { self.advance(); Ok(Expr::Bool(false, span)) }
            TokenKind::Null       => { self.advance(); Ok(Expr::Null(span)) }

            // Identificador simple
            TokenKind::Ident(name) => {
                self.advance();
                Ok(Expr::Ident(name, span))
            }

            // new Clase
            TokenKind::KwNew => {
                self.advance();
                let class_name = self.expect_ident()?;
                Ok(Expr::New(class_name, span))
            }

            // Array literal: [1, 2, 3]
            TokenKind::LBracket => {
                self.advance();
                let mut elements = Vec::new();
                while !self.check(TokenKind::RBracket) && !self.is_eof() {
                    elements.push(self.parse_expr()?);
                    if !self.check(TokenKind::RBracket) {
                        self.expect(TokenKind::Comma)?;
                    }
                }
                self.expect(TokenKind::RBracket)?;
                Ok(Expr::Array(elements, span))
            }

            // Expresión entre paréntesis: (expr)
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(TokenKind::RParen)?;
                Ok(expr)
            }

            // self
            TokenKind::KwSelf => {
                self.advance();
                Ok(Expr::Ident("self".to_string(), span))
            }

            _ => Err(ParseError::new(
                format!("expresión inesperada: `{}`", self.peek_lexeme()),
                span,
            ))
        }
    }

    // ── Tipo anotado ──────────────────────────────────────────────────────

    fn parse_type_annotation(&mut self) -> Result<TypeAnnotation, ParseError> {
        let span = self.current_span();
        let name = self.expect_ident()?;
        Ok(TypeAnnotation { name, span })
    }

    // ═══════════════════════════════════════════════════════════════════════
    // PRIMITIVAS DEL CURSOR
    // ═══════════════════════════════════════════════════════════════════════

    /// Token actual sin consumir.
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    /// Kind del token actual (clon para poder hacer match sin borrow).
    fn peek_kind(&self) -> TokenKind {
        self.peek().kind.clone()
    }

    fn peek_lexeme(&self) -> &str {
        &self.peek().lexeme
    }

    /// Span del token actual.
    fn current_span(&self) -> Span {
        self.peek().span.clone()
    }

    /// Avanza y devuelve el token consumido.
    fn advance(&mut self) -> &Token {
        if !self.is_eof() { self.pos += 1; }
        &self.tokens[self.pos - 1]
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    /// ¿El token actual es de tipo `kind`?
    fn check(&self, kind: TokenKind) -> bool {
        // Para variantes con datos (Integer, Float, Ident, Str)
        // comparamos discriminante en lugar de PartialEq completo.
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(&kind)
    }

    /// Consume el token si coincide, sin error.
    fn consume_if(&mut self, kind: TokenKind) -> bool {
        if self.check(kind) { self.advance(); true } else { false }
    }

    /// Consume el token o emite un error descriptivo.
    fn expect(&mut self, kind: TokenKind) -> Result<&Token, ParseError> {
        if self.check(kind.clone()) {
            Ok(self.advance())
        } else {
            Err(ParseError::new(
                format!("se esperaba `{}`, encontré `{}`", kind, self.peek_lexeme()),
                self.current_span(),
            ))
        }
    }

    /// Consume y retorna el nombre si el token actual es un `Ident`.
    fn expect_ident(&mut self) -> Result<String, ParseError> {
        if let TokenKind::Ident(name) = self.peek_kind() {
            self.advance();
            Ok(name)
        } else {
            Err(ParseError::new(
                format!("se esperaba un identificador, encontré `{}`", self.peek_lexeme()),
                self.current_span(),
            ))
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────

/// Convierte una expresión ya parseada en un AssignTarget.
/// Sólo son válidas como lvalue: Ident, FieldAccess, Index.
fn expr_to_assign_target(expr: Expr, span: &Span) -> Result<AssignTarget, ParseError> {
    match expr {
        Expr::Ident(name, _) => Ok(AssignTarget::Ident(name)),
        Expr::FieldAccess(f) => Ok(AssignTarget::Field(f)),
        Expr::Index(i)       => Ok(AssignTarget::Index(i)),
        _ => Err(ParseError::new(
            "lado izquierdo de asignación no válido",
            span.clone(),
        )),
    }
}