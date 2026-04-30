// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Interpreter: valores en runtime
// ═══════════════════════════════════════════════════════════════════════════

use std::collections::HashMap;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub enum ArkenValue {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Null,

    Object {
        class_name: String,
        fields: Rc<RefCell<HashMap<String, ArkenValue>>>,
    },

    Array(Rc<RefCell<Vec<ArkenValue>>>),

    Function {
        name:   String,
        params: Vec<String>,
        body:   Vec<crate::parser::ast::Stmt>,
    },
}

impl ArkenValue {
    pub fn type_name(&self) -> &'static str {
        match self {
            ArkenValue::Int(_)        => "Int",
            ArkenValue::Float(_)      => "Float",
            ArkenValue::Bool(_)       => "Bool",
            ArkenValue::Str(_)        => "String",
            ArkenValue::Null          => "Null",
            ArkenValue::Object { .. } => "Object",
            ArkenValue::Array(_)      => "Array",
            ArkenValue::Function { .. } => "Function",
        }
    }

    pub fn display(&self) -> String {
        match self {
            ArkenValue::Int(n)     => n.to_string(),
            ArkenValue::Float(f)   => {
                // Mostrar como float aunque sea entero: 3.0 no como "3"
                if f.fract() == 0.0 { format!("{:.1}", f) }
                else                { f.to_string() }
            }
            ArkenValue::Bool(b)    => b.to_string(),
            ArkenValue::Str(s)     => s.clone(),
            ArkenValue::Null       => "null".to_string(),
            ArkenValue::Object { class_name, fields } => {
                let fs = fields.borrow();
                let pairs: Vec<_> = fs.iter()
                    .map(|(k, v)| format!("{}: {}", k, v.display()))
                    .collect();
                format!("{}{{ {} }}", class_name, pairs.join(", "))
            }
            ArkenValue::Array(arr) => {
                let items: Vec<_> = arr.borrow().iter()
                    .map(|v| v.display())
                    .collect();
                format!("[{}]", items.join(", "))
            }
            ArkenValue::Function { name, .. } => format!("<action {}>", name),
        }
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            ArkenValue::Bool(b)  => *b,
            ArkenValue::Null     => false,
            ArkenValue::Int(0)   => false,
            ArkenValue::Str(s)   => !s.is_empty(),
            _                    => true,
        }
    }

    pub fn equals(&self, other: &ArkenValue) -> bool {
        match (self, other) {
            (ArkenValue::Int(a),   ArkenValue::Int(b))   => a == b,
            (ArkenValue::Float(a), ArkenValue::Float(b)) => a == b,
            (ArkenValue::Int(a),   ArkenValue::Float(b)) => (*a as f64) == *b,
            (ArkenValue::Float(a), ArkenValue::Int(b))   => *a == (*b as f64),
            (ArkenValue::Bool(a),  ArkenValue::Bool(b))  => a == b,
            (ArkenValue::Str(a),   ArkenValue::Str(b))   => a == b,
            (ArkenValue::Null,     ArkenValue::Null)      => true,
            _                                             => false,
        }
    }
}