// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Tabla de símbolos
// Implementa scopes anidados: cada bloque `{ }` crea un nuevo scope.
// ═══════════════════════════════════════════════════════════════════════════

use std::collections::HashMap;
use crate::semantic::types::ArkenType;
use crate::lexer::token::Span;


#[derive(Debug, Clone)]
pub enum Symbol {
    Variable {
        ty:          ArkenType,
        is_mutable:  bool,
        defined_at:  Span,
    },
    Action {
        params:      Vec<(String, ArkenType)>,  // (nombre, tipo)
        return_type: ArkenType,
        defined_at:  Span,
    },
    Class {
        fields:      Vec<(String, ArkenType)>,
        defined_at:  Span,
    },
}

impl Symbol {
    pub fn ty(&self) -> ArkenType {
        match self {
            Symbol::Variable { ty, .. } => ty.clone(),
            Symbol::Class { .. }        => ArkenType::Void, // clases no son valores
            Symbol::Action { params, return_type, .. } => ArkenType::Action {
                params:  params.iter().map(|(_, t)| t.clone()).collect(),
                returns: Box::new(return_type.clone()),
            },
        }
    }
}


pub struct SymbolTable {
    /// Pila de scopes. scopes[0] = global, scopes[last] = más interno.
    scopes: Vec<HashMap<String, Symbol>>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self { scopes: vec![HashMap::new()] }
    }

    pub fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    pub fn define(&mut self, name: impl Into<String>, symbol: Symbol) -> bool {
        let scope = self.scopes.last_mut().unwrap();
        let name  = name.into();
        let exists = scope.contains_key(&name);
        scope.insert(name, symbol);
        exists
    }

    pub fn lookup(&self, name: &str) -> Option<&Symbol> {
        for scope in self.scopes.iter().rev() {
            if let Some(sym) = scope.get(name) {
                return Some(sym);
            }
        }
        None
    }

    pub fn defined_in_current_scope(&self, name: &str) -> bool {
        self.scopes.last().map_or(false, |s| s.contains_key(name))
    }

    pub fn depth(&self) -> usize {
        self.scopes.len() - 1
    }
}