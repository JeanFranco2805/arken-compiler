// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Abstract Syntax Tree
//
// Cada enum/struct aquí representa un nodo del árbol sintáctico.
// El parser produce un `Program`; el intérprete lo consume.
//
// Convención de nombres:
//   Stmt  = sentencia  (no produce valor: let, if, for, while, return…)
//   Expr  = expresión  (produce valor: 1+2, foo(), obj.campo…)
// ═══════════════════════════════════════════════════════════════════════════

use crate::lexer::token::Span;

#[derive(Debug, Clone)]
pub struct Program {
    pub stmts: Vec<Stmt>,
}


#[derive(Debug, Clone, PartialEq)]
pub struct TypeAnnotation {
    pub name: String,       // "Int", "String", "Bool", "Cliente"…
    pub span: Span,
}


#[derive(Debug, Clone)]
pub struct Param {
    pub name:    String,
    pub ty:      TypeAnnotation,
    pub span:    Span,
}


#[derive(Debug, Clone)]
pub enum Stmt {

    /// `class Cliente { let nombre: String; ... }`
    ClassDecl(ClassDecl),

    /// `action saludar(nombre: String) -> String { ... }`
    ActionDecl(ActionDecl),

    /// `rule MaxLength { target Cliente.nombre { length <= 128 } }`
    RuleDecl(RuleDecl),

    /// `apply MaxLength to Cliente;`
    ApplyStmt(ApplyStmt),

    // ── Sentencias de control ─────────────────────────────────────────────

    /// `let x = expr;`  o  `let x: Int = expr;`
    Let(LetStmt),

    /// `if cond { ... } else { ... }`
    If(IfStmt),

    /// `for i in 0..10 { ... }`
    For(ForStmt),

    /// `while cond { ... }`
    While(WhileStmt),

    /// `return expr;`
    Return(ReturnStmt),

    /// Un bloque `{ stmt* }` como sentencia (cuerpos de funciones, etc.)
    Block(Block),

    /// Cualquier expresión usada como sentencia: `foo();`, `x = 5;`
    ExprStmt(ExprStmt),
}

// ── ClassDecl ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ClassDecl {
    pub name:   String,
    pub fields: Vec<FieldDecl>,
    pub span:   Span,
}

/// Un campo dentro de una clase: `let nombre: String;`
#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub name: String,
    pub ty:   TypeAnnotation,
    pub span: Span,
}

// ── ActionDecl ────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ActionDecl {
    pub name:        String,
    pub params:      Vec<Param>,
    pub return_type: Option<TypeAnnotation>,  // None si no hay `->`
    pub body:        Block,
    pub span:        Span,
}

// ── RuleDecl ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct RuleDecl {
    pub name:    String,
    pub targets: Vec<RuleTarget>,
    pub span:    Span,
}

/// `target Cliente.nombre { length <= 128 }`
#[derive(Debug, Clone)]
pub struct RuleTarget {
    pub class_name: String,
    pub field_name: String,
    pub body:       Vec<RuleConstraint>,
    pub span:       Span,
}

/// Una restricción dentro de un target: `length <= 128`, `value >= 0`
#[derive(Debug, Clone)]
pub struct RuleConstraint {
    pub expr: Expr,
    pub span: Span,
}

// ── ApplyStmt ─────────────────────────────────────────────────────────────

/// `apply MaxLength to Cliente;`
#[derive(Debug, Clone)]
pub struct ApplyStmt {
    pub rule_name:  String,
    pub class_name: String,
    pub span:       Span,
}

// ── LetStmt ───────────────────────────────────────────────────────────────

/// `let x = expr;`  /  `let x: Int = expr;`
#[derive(Debug, Clone)]
pub struct LetStmt {
    pub name:  String,
    pub ty:    Option<TypeAnnotation>,   // anotación opcional
    pub value: Expr,
    pub span:  Span,
}

// ── IfStmt ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct IfStmt {
    pub condition:   Expr,
    pub then_block:  Block,
    pub else_block:  Option<Box<ElseBranch>>,
    pub span:        Span,
}

/// La rama else puede ser otro bloque o un `else if`
#[derive(Debug, Clone)]
pub enum ElseBranch {
    Block(Block),           // else { ... }
    If(IfStmt),             // else if cond { ... }
}

// ── ForStmt ───────────────────────────────────────────────────────────────

/// `for i in 0..10 { ... }`
#[derive(Debug, Clone)]
pub struct ForStmt {
    pub var:   String,
    pub from:  Expr,
    pub to:    Expr,
    pub body:  Block,
    pub span:  Span,
}

// ── WhileStmt ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct WhileStmt {
    pub condition: Expr,
    pub body:      Block,
    pub span:      Span,
}

// ── ReturnStmt ────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ReturnStmt {
    pub value: Option<Expr>,   // `return;` vs `return expr;`
    pub span:  Span,
}

// ── Block ─────────────────────────────────────────────────────────────────

/// `{ stmt* }`
#[derive(Debug, Clone)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span:  Span,
}

// ── ExprStmt ──────────────────────────────────────────────────────────────

/// Expresión usada como sentencia (para efectos de lado).
#[derive(Debug, Clone)]
pub struct ExprStmt {
    pub expr: Expr,
    pub span: Span,
}

// ═══════════════════════════════════════════════════════════════════════════
// EXPRESIONES
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub enum Expr {
    // ── Literales ─────────────────────────────────────────────────────────
    Integer(i64,  Span),
    Float(f64,    Span),
    Str(String,   Span),
    Bool(bool,    Span),
    Null(Span),

    // ── Identificador ─────────────────────────────────────────────────────
    /// `x`, `nombre`, `pi`
    Ident(String, Span),

    // ── Operaciones binarias ──────────────────────────────────────────────
    /// `a + b`, `x == y`, `i < 10`, `a && b` …
    Binary(Box<BinaryExpr>),

    // ── Operación unaria ──────────────────────────────────────────────────
    /// `!flag`, `-x`
    Unary(Box<UnaryExpr>),

    // ── Asignación ────────────────────────────────────────────────────────
    /// `x = expr`  /  `x += expr`  / `obj.campo = expr`
    Assign(Box<AssignExpr>),

    // ── Acceso a campo ────────────────────────────────────────────────────
    /// `objeto.campo`
    FieldAccess(Box<FieldAccessExpr>),

    // ── Llamada a función ─────────────────────────────────────────────────
    /// `saludar(nombre, 3)`
    Call(Box<CallExpr>),

    // ── Construcción de objeto ────────────────────────────────────────────
    /// `new Cliente`
    New(String, Span),

    // ── Array literal ─────────────────────────────────────────────────────
    /// `[1, 2, 3]`
    Array(Vec<Expr>, Span),

    // ── Indexación de array ───────────────────────────────────────────────
    /// `nums[0]`
    Index(Box<IndexExpr>),
}

impl Expr {
    /// Devuelve el Span de cualquier expresión (útil para errores).
    pub fn span(&self) -> &Span {
        match self {
            Expr::Integer(_, s)      => s,
            Expr::Float(_, s)        => s,
            Expr::Str(_, s)          => s,
            Expr::Bool(_, s)         => s,
            Expr::Null(s)            => s,
            Expr::Ident(_, s)        => s,
            Expr::Binary(b)          => &b.span,
            Expr::Unary(u)           => &u.span,
            Expr::Assign(a)          => &a.span,
            Expr::FieldAccess(f)     => &f.span,
            Expr::Call(c)            => &c.span,
            Expr::New(_, s)          => s,
            Expr::Array(_, s)        => s,
            Expr::Index(i)           => &i.span,
        }
    }
}

// ── BinaryExpr ────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct BinaryExpr {
    pub left:  Expr,
    pub op:    BinaryOp,
    pub right: Expr,
    pub span:  Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BinaryOp {
    // Aritméticos
    Add, Sub, Mul, Div, Mod,
    // Comparación
    Eq, NotEq, Lt, Gt, LtEq, GtEq,
    // Lógicos
    And, Or,
}

impl std::fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            BinaryOp::Add   => "+",  BinaryOp::Sub   => "-",
            BinaryOp::Mul   => "*",  BinaryOp::Div   => "/",
            BinaryOp::Mod   => "%",  BinaryOp::Eq    => "==",
            BinaryOp::NotEq => "!=", BinaryOp::Lt    => "<",
            BinaryOp::Gt    => ">",  BinaryOp::LtEq  => "<=",
            BinaryOp::GtEq  => ">=", BinaryOp::And   => "&&",
            BinaryOp::Or    => "||",
        };
        write!(f, "{}", s)
    }
}

// ── UnaryExpr ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct UnaryExpr {
    pub op:      UnaryOp,
    pub operand: Expr,
    pub span:    Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOp {
    Neg,  // -x
    Not,  // !x
}

// ── AssignExpr ────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct AssignExpr {
    pub target: AssignTarget,
    pub op:     AssignOp,
    pub value:  Expr,
    pub span:   Span,
}

/// Lo que puede estar a la izquierda de un `=`
#[derive(Debug, Clone)]
pub enum AssignTarget {
    Ident(String),                      // `x = ...`
    Field(Box<FieldAccessExpr>),        // `obj.campo = ...`
    Index(Box<IndexExpr>),              // `arr[i] = ...`
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssignOp {
    Assign,     // =
    AddAssign,  // +=
    SubAssign,  // -=
    MulAssign,  // *=
    DivAssign,  // /=
}

// ── FieldAccessExpr ───────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct FieldAccessExpr {
    pub object: Expr,
    pub field:  String,
    pub span:   Span,
}

// ── CallExpr ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct CallExpr {
    pub callee: Expr,         // puede ser Ident o FieldAccess (métodos)
    pub args:   Vec<Expr>,
    pub span:   Span,
}

// ── IndexExpr ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct IndexExpr {
    pub object: Expr,
    pub index:  Expr,
    pub span:   Span,
}