// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Rules Module: funciones builtin
//
// Las builtins son funciones disponibles dentro de las reglas en tiempo
// de compilación. Se evalúan sobre el AST / tabla de símbolos, NO en runtime.
//
// Builtins disponibles:
//   hasField(clase, campo)       → ¿tiene la clase ese campo?
//   isType(clase, campo, tipo)   → ¿es el campo de ese tipo?
//   hasCircularDependency(clase) → ¿la clase se referencia a sí misma?
//   dependsOn(claseA, claseB)   → ¿claseA tiene campo de tipo claseB?
// ═══════════════════════════════════════════════════════════════════════════

use crate::semantic::symbol_table::{Symbol, SymbolTable};
use crate::semantic::types::ArkenType;

// ── hasField ─────────────────────────────────────────────────────────────

/// Verifica en compile-time que `class_name` tiene un campo llamado `field`.
/// Usado en reglas: `hasField("nombre")` dentro de un target de clase.
pub fn has_field(symbols: &SymbolTable, class_name: &str, field: &str) -> bool {
    match symbols.lookup(class_name) {
        Some(Symbol::Class { fields, .. }) => {
            fields.iter().any(|(name, _)| name == field)
        }
        _ => false,
    }
}

// ── isType ────────────────────────────────────────────────────────────────

/// Verifica que el campo `field` de `class_name` sea del tipo `expected`.
pub fn is_type(symbols: &SymbolTable, class_name: &str, field: &str, expected: &str) -> bool {
    match symbols.lookup(class_name) {
        Some(Symbol::Class { fields, .. }) => {
            let expected_ty = ArkenType::from_name(expected);
            fields.iter().any(|(name, ty)| name == field && ty == &expected_ty)
        }
        _ => false,
    }
}

// ── hasCircularDependency ─────────────────────────────────────────────────

/// Detecta si `class_name` tiene una dependencia circular:
/// si algún campo de la clase tiene como tipo la misma clase (directamente).
/// Una detección completa requeriría DFS; aquí cubrimos el caso directo.
pub fn has_circular_dependency(symbols: &SymbolTable, class_name: &str) -> bool {
    match symbols.lookup(class_name) {
        Some(Symbol::Class { fields, .. }) => {
            fields.iter().any(|(_, ty)| {
                matches!(ty, ArkenType::Class(name) if name == class_name)
            })
        }
        _ => false,
    }
}

// ── dependsOn ─────────────────────────────────────────────────────────────

/// Verifica si `class_a` tiene algún campo de tipo `class_b`.
/// Útil para detectar acoplamiento entre clases en las reglas.
pub fn depends_on(symbols: &SymbolTable, class_a: &str, class_b: &str) -> bool {
    match symbols.lookup(class_a) {
        Some(Symbol::Class { fields, .. }) => {
            fields.iter().any(|(_, ty)| {
                matches!(ty, ArkenType::Class(name) if name == class_b)
            })
        }
        _ => false,
    }
}

// ── field_type ────────────────────────────────────────────────────────────

/// Retorna el tipo de un campo de clase, si existe.
pub fn field_type<'a>(
    symbols: &'a SymbolTable,
    class_name: &str,
    field: &str,
) -> Option<&'a ArkenType> {
    match symbols.lookup(class_name) {
        Some(Symbol::Class { fields, .. }) => {
            fields.iter().find(|(n, _)| n == field).map(|(_, t)| t)
        }
        _ => None,
    }
}