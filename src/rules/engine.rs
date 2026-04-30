// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Rules Module: motor de compilación de restricciones
//
// El Engine convierte expresiones del AST (Expr) en ConstraintKind concretos.
// Este proceso ocurre en tiempo de compilación, antes del intérprete.
//
// Ejemplo de conversión:
//   Expr::Binary { left: Ident("length"), op: LtEq, right: Integer(128) }
//   → ConstraintKind::LengthLe(128)
// ═══════════════════════════════════════════════════════════════════════════

use crate::lexer::token::Span;
use crate::parser::ast::*;
use crate::rules::rule_types::{
    CompiledConstraint, CompiledRule, CompiledTarget, ConstraintKind, RuleViolation,
};
use crate::semantic::symbol_table::SymbolTable;
use crate::semantic::types::ArkenType;
use crate::rules::builtins;

// ── Error del engine ──────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct RuleError {
    pub msg:  String,
    pub span: Span,
}

impl RuleError {
    fn new(msg: impl Into<String>, span: Span) -> Self {
        Self { msg: msg.into(), span }
    }
}

impl std::fmt::Display for RuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[RuleError @ {}] {}", self.span, self.msg)
    }
}

// ── Engine ────────────────────────────────────────────────────────────────

pub struct RuleEngine<'a> {
    symbols: &'a SymbolTable,
    errors:  Vec<RuleError>,
}

impl<'a> RuleEngine<'a> {
    pub fn new(symbols: &'a SymbolTable) -> Self {
        Self { symbols, errors: Vec::new() }
    }

    // ── Compilar reglas desde el AST ──────────────────────────────────────

    /// Recorre el programa y compila todas las `RuleDecl` encontradas.
    pub fn compile_rules(&mut self, program: &Program) -> Vec<CompiledRule> {
        let mut rules = Vec::new();
        for stmt in &program.stmts {
            if let Stmt::RuleDecl(r) = stmt {
                if let Some(compiled) = self.compile_rule(r) {
                    rules.push(compiled);
                }
            }
        }
        rules
    }

    fn compile_rule(&mut self, rule: &RuleDecl) -> Option<CompiledRule> {
        let mut targets = Vec::new();
        for target in &rule.targets {
            if let Some(t) = self.compile_target(&rule.name, target) {
                targets.push(t);
            }
        }
        Some(CompiledRule { name: rule.name.clone(), targets })
    }

    fn compile_target(&mut self, rule_name: &str, target: &RuleTarget) -> Option<CompiledTarget> {
        // Verificar que la clase y el campo existen (ya fue hecho en semantic,
        // pero aquí lo repetimos para el contexto del rules module)
        let field_ty = builtins::field_type(self.symbols, &target.class_name, &target.field_name);

        let mut constraints = Vec::new();
        for c in &target.body {
            match self.compile_constraint(&c.expr, field_ty, c.span.clone()) {
                Ok(kind) => constraints.push(CompiledConstraint { kind, span: c.span.clone() }),
                Err(e)   => self.errors.push(e),
            }
        }

        Some(CompiledTarget {
            class_name:  target.class_name.clone(),
            field_name:  target.field_name.clone(),
            constraints,
        })
    }

    /// Convierte una Expr del AST en un ConstraintKind concreto.
    fn compile_constraint(
        &mut self,
        expr: &Expr,
        field_ty: Option<&ArkenType>,
        span: Span,
    ) -> Result<ConstraintKind, RuleError> {
        match expr {
            // ── Expresión binaria: length <op> N  /  value <op> N ─────────
            Expr::Binary(b) => self.compile_binary_constraint(b, field_ty, span),

            // ── Llamada a builtin: hasField("x"), isType("Int") ───────────
            Expr::Call(c) => self.compile_builtin_call(c, span),

            _ => Err(RuleError::new(
                format!("expresión no válida en restricción de regla"),
                span,
            )),
        }
    }

    fn compile_binary_constraint(
        &mut self,
        b: &BinaryExpr,
        field_ty: Option<&ArkenType>,
        span: Span,
    ) -> Result<ConstraintKind, RuleError> {
        // Caso: left es && o ||  → restricción compuesta
        if matches!(b.op, BinaryOp::And | BinaryOp::Or) {
            let left  = self.compile_constraint(&b.left,  field_ty, b.span.clone())?;
            let right = self.compile_constraint(&b.right, field_ty, b.span.clone())?;
            return Ok(match b.op {
                BinaryOp::And => ConstraintKind::And(Box::new(left), Box::new(right)),
                BinaryOp::Or  => ConstraintKind::Or(Box::new(left),  Box::new(right)),
                _             => unreachable!(),
            });
        }

        // Caso: `subject op literal`
        // subject puede ser: `length`, `value`
        // literal puede ser: Integer o Float
        let subject = match &b.left {
            Expr::Ident(name, _) => name.as_str(),
            _ => return Err(RuleError::new(
                "el lado izquierdo de una restricción debe ser `length` o `value`",
                span,
            )),
        };

        let num = match &b.right {
            Expr::Integer(n, _) => *n as f64,
            Expr::Float(f, _)   => *f,
            _ => return Err(RuleError::new(
                "el lado derecho de una restricción debe ser un número literal",
                span,
            )),
        };

        match subject {
            "length" => {
                let n = num as i64;
                Ok(match b.op {
                    BinaryOp::LtEq => ConstraintKind::LengthLe(n),
                    BinaryOp::Lt   => ConstraintKind::LengthLt(n),
                    BinaryOp::GtEq => ConstraintKind::LengthGe(n),
                    BinaryOp::Gt   => ConstraintKind::LengthGt(n),
                    BinaryOp::Eq   => ConstraintKind::LengthEq(n),
                    op => return Err(RuleError::new(
                        format!("operador `{}` no válido para `length`", op),
                        span,
                    )),
                })
            }
            "value" => {
                Ok(match b.op {
                    BinaryOp::LtEq => ConstraintKind::ValueLe(num),
                    BinaryOp::Lt   => ConstraintKind::ValueLt(num),
                    BinaryOp::GtEq => ConstraintKind::ValueGe(num),
                    BinaryOp::Gt   => ConstraintKind::ValueGt(num),
                    BinaryOp::Eq   => ConstraintKind::ValueEq(num),
                    op => return Err(RuleError::new(
                        format!("operador `{}` no válido para `value`", op),
                        span,
                    )),
                })
            }
            other => Err(RuleError::new(
                format!("variable `{}` no reconocida en restricción (usa `length` o `value`)", other),
                span,
            )),
        }
    }

    fn compile_builtin_call(
        &mut self,
        c: &CallExpr,
        span: Span,
    ) -> Result<ConstraintKind, RuleError> {
        let name = match &c.callee {
            Expr::Ident(n, _) => n.as_str(),
            _ => return Err(RuleError::new("llamada inválida en regla", span)),
        };

        match name {
            "hasField" => {
                let field = self.expect_str_arg(&c.args, 0, "hasField", span)?;
                Ok(ConstraintKind::HasField(field))
            }
            "isType" => {
                let ty = self.expect_str_arg(&c.args, 0, "isType", span)?;
                Ok(ConstraintKind::IsType(ty))
            }
            other => Err(RuleError::new(
                format!("builtin `{}` no reconocido (builtins: hasField, isType)", other),
                span,
            )),
        }
    }

    fn expect_str_arg(
        &self,
        args: &[Expr],
        idx: usize,
        fn_name: &str,
        span: Span,
    ) -> Result<String, RuleError> {
        match args.get(idx) {
            Some(Expr::Str(s, _)) => Ok(s.clone()),
            Some(_) => Err(RuleError::new(
                format!("`{}` espera un string literal como argumento {}", fn_name, idx + 1),
                span,
            )),
            None => Err(RuleError::new(
                format!("`{}` requiere al menos {} argumento(s)", fn_name, idx + 1),
                span,
            )),
        }
    }

    pub fn errors(&self) -> &[RuleError] {
        &self.errors
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Validación compile-time: aplica reglas a las clases
// ═══════════════════════════════════════════════════════════════════════════

/// Valida en tiempo de compilación que las restricciones son consistentes
/// con los tipos de los campos declarados en las clases.
///
/// Esto NO valida valores en runtime — valida que la regla TEN SENTIDO
/// para el tipo del campo. Ej: `length <= 128` sobre un `Int` es un error
/// de diseño, porque los enteros no tienen longitud.
pub fn validate_rules_against_types(
    rules: &[CompiledRule],
    symbols: &SymbolTable,
) -> Vec<RuleViolation> {
    let mut violations = Vec::new();

    for rule in rules {
        for target in &rule.targets {
            let field_ty = builtins::field_type(symbols, &target.class_name, &target.field_name);

            for constraint in &target.constraints {
                if let Some(v) = check_constraint_type_mismatch(
                    rule, target, &constraint.kind, field_ty, constraint.span.clone()
                ) {
                    violations.push(v);
                }
            }
        }
    }

    violations
}

fn check_constraint_type_mismatch(
    rule: &CompiledRule,
    target: &CompiledTarget,
    kind: &ConstraintKind,
    field_ty: Option<&ArkenType>,
    span: Span,
) -> Option<RuleViolation> {
    let ty = field_ty?;

    match kind {
        // `length` solo aplica a String o Array
        ConstraintKind::LengthLe(_)
        | ConstraintKind::LengthLt(_)
        | ConstraintKind::LengthGe(_)
        | ConstraintKind::LengthGt(_)
        | ConstraintKind::LengthEq(_) => {
            if !matches!(ty, ArkenType::Str | ArkenType::Array(_)) {
                return Some(RuleViolation {
                    rule_name:  rule.name.clone(),
                    class_name: target.class_name.clone(),
                    field_name: target.field_name.clone(),
                    constraint: kind.to_string(),
                    reason: format!(
                        "`length` no aplica a tipo `{}` (solo String o Array)", ty
                    ),
                    span,
                });
            }
        }

        // `value` solo aplica a tipos numéricos
        ConstraintKind::ValueLe(_)
        | ConstraintKind::ValueLt(_)
        | ConstraintKind::ValueGe(_)
        | ConstraintKind::ValueGt(_)
        | ConstraintKind::ValueEq(_) => {
            if !matches!(ty, ArkenType::Int | ArkenType::Float) {
                return Some(RuleViolation {
                    rule_name:  rule.name.clone(),
                    class_name: target.class_name.clone(),
                    field_name: target.field_name.clone(),
                    constraint: kind.to_string(),
                    reason: format!(
                        "`value` no aplica a tipo `{}` (solo Int o Float)", ty
                    ),
                    span,
                });
            }
        }

        // Compuestas: validar recursivamente
        ConstraintKind::And(a, b) | ConstraintKind::Or(a, b) => {
            let va = check_constraint_type_mismatch(rule, target, a, field_ty, span.clone());
            let vb = check_constraint_type_mismatch(rule, target, b, field_ty, span.clone());
            return va.or(vb);
        }

        _ => {}
    }

    None
}