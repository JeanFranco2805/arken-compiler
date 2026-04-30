// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Interpreter: entorno de ejecución
// ═══════════════════════════════════════════════════════════════════════════

use std::collections::HashMap;
use crate::interpreter::value::ArkenValue;

pub struct Environment {
    scopes: Vec<HashMap<String, ArkenValue>>,
}

impl Environment {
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

    pub fn define(&mut self, name: impl Into<String>, value: ArkenValue) {
        self.scopes.last_mut().unwrap().insert(name.into(), value);
    }

    pub fn get(&self, name: &str) -> Option<ArkenValue> {
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v.clone());
            }
        }
        None
    }
    
    pub fn set(&mut self, name: &str, value: ArkenValue) -> bool {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), value);
                return true;
            }
        }
        false
    }
}