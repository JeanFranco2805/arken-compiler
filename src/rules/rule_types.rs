// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Rules Module: tipos internos
//
// El Rules Module tiene su propio universo de tipos para representar
// las restricciones en tiempo de compilación, separado del runtime.
// ═══════════════════════════════════════════════════════════════════════════

use crate::lexer::token::Span;

// ── Resultado de evaluar una restricción ──────────────────────────────────

/// Una regla compilada y lista para ser aplicada.
#[derive(Debug, Clone)]
pub struct CompiledRule {
    pub name:    String,
    pub targets: Vec<CompiledTarget>,
}

/// Un target compilado con sus restricciones ya validadas.
#[derive(Debug, Clone)]
pub struct CompiledTarget {
    pub class_name: String,
    pub field_name: String,
    pub constraints: Vec<CompiledConstraint>,
}

/// Una restricción lista para evaluarse en tiempo de compilación.
#[derive(Debug, Clone)]
pub struct CompiledConstraint {
    pub kind:    ConstraintKind,
    pub span:    Span,
}

/// Los tipos de restricción que ARKEN puede expresar.
#[derive(Debug, Clone)]
pub enum ConstraintKind {
    // Restricciones sobre longitud de strings
    LengthLe(i64),    // length <= N
    LengthLt(i64),    // length <  N
    LengthGe(i64),    // length >= N
    LengthGt(i64),    // length >  N
    LengthEq(i64),    // length == N

    // Restricciones sobre valores numéricos
    ValueLe(f64),     // value <= N
    ValueLt(f64),     // value <  N
    ValueGe(f64),     // value >= N
    ValueGt(f64),     // value >  N
    ValueEq(f64),     // value == N

    // Restricciones sobre presencia de campos (builtin hasField)
    HasField(String), // hasField("campo")

    // Restricciones sobre tipo (builtin isType)
    IsType(String),   // isType("Int")

    // Restricciones compuestas (&&)
    And(Box<ConstraintKind>, Box<ConstraintKind>),

    // Restricciones compuestas (||)
    Or(Box<ConstraintKind>, Box<ConstraintKind>),
}

impl std::fmt::Display for ConstraintKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConstraintKind::LengthLe(n)  => write!(f, "length <= {}", n),
            ConstraintKind::LengthLt(n)  => write!(f, "length < {}", n),
            ConstraintKind::LengthGe(n)  => write!(f, "length >= {}", n),
            ConstraintKind::LengthGt(n)  => write!(f, "length > {}", n),
            ConstraintKind::LengthEq(n)  => write!(f, "length == {}", n),
            ConstraintKind::ValueLe(n)   => write!(f, "value <= {}", n),
            ConstraintKind::ValueLt(n)   => write!(f, "value < {}", n),
            ConstraintKind::ValueGe(n)   => write!(f, "value >= {}", n),
            ConstraintKind::ValueGt(n)   => write!(f, "value > {}", n),
            ConstraintKind::ValueEq(n)   => write!(f, "value == {}", n),
            ConstraintKind::HasField(s)  => write!(f, "hasField(\"{}\")", s),
            ConstraintKind::IsType(s)    => write!(f, "isType(\"{}\")", s),
            ConstraintKind::And(a, b)    => write!(f, "({} && {})", a, b),
            ConstraintKind::Or(a, b)     => write!(f, "({} || {})", a, b),
        }
    }
}

// ── Violación de regla ────────────────────────────────────────────────────

/// Una violación encontrada durante la validación compile-time.
#[derive(Debug, Clone)]
pub struct RuleViolation {
    pub rule_name:   String,
    pub class_name:  String,
    pub field_name:  String,
    pub constraint:  String,   // descripción legible
    pub reason:      String,   // por qué falla
    pub span:        Span,
}

impl std::fmt::Display for RuleViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f,
               "[RuleViolation] regla `{}` en `{}.{}`: {} — {}",
               self.rule_name, self.class_name, self.field_name,
               self.constraint, self.reason
        )
    }
}