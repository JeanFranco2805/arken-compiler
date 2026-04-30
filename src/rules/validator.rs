// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Rules Module: Validator
//
// El Validator es el punto de entrada del Rules Module completo.
// Orquesta tres pasos:
//   1. Compilar las RuleDecl del AST → CompiledRule
//   2. Verificar los ApplyStmt (¿la regla existe?, ¿la clase existe?)
//   3. Validar que las restricciones sean coherentes con los tipos
// ═══════════════════════════════════════════════════════════════════════════

use crate::parser::ast::{Program, Stmt};
use crate::rules::engine::{validate_rules_against_types, RuleEngine, RuleError};
use crate::rules::rule_types::{CompiledRule, RuleViolation};
use crate::semantic::symbol_table::SymbolTable;

// ── Resultado de la validación ────────────────────────────────────────────

#[derive(Debug)]
pub struct ValidationReport {
    /// Errores en la sintaxis/semántica de las reglas mismas
    pub rule_errors:   Vec<RuleError>,
    /// Violaciones: restricciones incompatibles con los tipos de los campos
    pub violations:    Vec<RuleViolation>,
    /// Las reglas compiladas exitosamente (para uso futuro en runtime checks)
    pub compiled:      Vec<CompiledRule>,
}

impl ValidationReport {
    pub fn has_problems(&self) -> bool {
        !self.rule_errors.is_empty() || !self.violations.is_empty()
    }
}

// ── Validator ─────────────────────────────────────────────────────────────

pub struct RulesValidator<'a> {
    symbols: &'a SymbolTable,
}

impl<'a> RulesValidator<'a> {
    pub fn new(symbols: &'a SymbolTable) -> Self {
        Self { symbols }
    }

    pub fn validate(&self, program: &Program) -> ValidationReport {
        // ── Paso 1: compilar reglas ───────────────────────────────────────
        let mut engine = RuleEngine::new(self.symbols);
        let compiled   = engine.compile_rules(program);
        let rule_errors = engine.errors().to_vec();

        // ── Paso 2: verificar ApplyStmt ───────────────────────────────────
        let mut apply_errors = self.check_apply_stmts(program, &compiled);

        // ── Paso 3: validar tipos vs restricciones ────────────────────────
        let violations = validate_rules_against_types(&compiled, self.symbols);

        let mut all_errors = rule_errors;
        all_errors.append(&mut apply_errors);

        ValidationReport {
            rule_errors: all_errors,
            violations,
            compiled,
        }
    }

    /// Verifica que cada `apply RuleName to ClassName` sea válido:
    /// - La regla debe existir (estar declarada en el programa)
    /// - La clase debe existir (ya verificada en semantic, pero repetimos)
    fn check_apply_stmts(&self, program: &Program, compiled: &[CompiledRule]) -> Vec<RuleError> {
        let mut errors = Vec::new();

        // Índice de reglas compiladas por nombre
        let rule_names: Vec<&str> = compiled.iter().map(|r| r.name.as_str()).collect();

        for stmt in &program.stmts {
            if let Stmt::ApplyStmt(a) = stmt {
                // ¿La regla existe?
                if !rule_names.contains(&a.rule_name.as_str()) {
                    errors.push(RuleError {
                        msg:  format!("regla `{}` no definida", a.rule_name),
                        span: a.span.clone(),
                    });
                }

                // ¿La regla cubre a esta clase en alguno de sus targets?
                if let Some(rule) = compiled.iter().find(|r| r.name == a.rule_name) {
                    let covers_class = rule.targets.iter()
                        .any(|t| t.class_name == a.class_name);
                    if !covers_class {
                        errors.push(RuleError {
                            msg: format!(
                                "la regla `{}` no tiene ningún `target` para la clase `{}`",
                                a.rule_name, a.class_name
                            ),
                            span: a.span.clone(),
                        });
                    }
                }
            }
        }

        errors
    }
}