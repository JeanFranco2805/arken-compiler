// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Interpreter: evaluador tree-walk
//
// Recorre el AST nodo por nodo y ejecuta cada sentencia/expresión.
// No genera bytecode — evalúa directamente sobre la estructura de datos.
//
// Control de flujo especial (no errores):
//   Signal::Return(v)  → sube la pila hasta salir de la action actual
//   Signal::Break      → (reservado para cuando se añada break)
// ═══════════════════════════════════════════════════════════════════════════

use std::collections::HashMap;
use std::cell::RefCell;
use std::rc::Rc;

use crate::interpreter::env::Environment;
use crate::interpreter::value::ArkenValue;
use crate::lexer::token::Span;
use crate::parser::ast::*;

// ── Error en runtime ──────────────────────────────────────────────────────

#[derive(Debug)]
pub struct RuntimeError {
    pub msg:  String,
    pub span: Span,
}

impl RuntimeError {
    fn new(msg: impl Into<String>, span: Span) -> Self {
        Self { msg: msg.into(), span }
    }
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[RuntimeError @ {}] {}", self.span, self.msg)
    }
}

// ── Signal — control de flujo interno ────────────────────────────────────

/// Los `return` no son errores: son señales que suben la pila de llamadas.
enum Signal {
    Return(ArkenValue),
}

type EvalResult  = Result<ArkenValue, RuntimeError>;
type StmtResult  = Result<Option<Signal>, RuntimeError>;

// ── Evaluador ─────────────────────────────────────────────────────────────

pub struct Interpreter {
    pub env: Environment,
}

impl Interpreter {
    pub fn new() -> Self {
        Self { env: Environment::new() }
    }

    // ── Punto de entrada ──────────────────────────────────────────────────

    pub fn run(&mut self, program: &Program) -> Result<(), RuntimeError> {
        // Primero registrar todas las acciones como valores en el entorno
        // (permite llamar funciones antes de su posición en el código)
        for stmt in &program.stmts {
            if let Stmt::ActionDecl(a) = stmt {
                self.env.define(&a.name, ArkenValue::Function {
                    name:   a.name.clone(),
                    params: a.params.iter().map(|p| p.name.clone()).collect(),
                    body:   a.body.stmts.clone(),
                });
            }
        }

        for stmt in &program.stmts {
            if let Some(Signal::Return(v)) = self.exec_stmt(stmt)? {
                // return en top-level: ignorar el valor
                let _ = v;
            }
        }
        Ok(())
    }

    // ═══════════════════════════════════════════════════════════════════════
    // SENTENCIAS
    // ═══════════════════════════════════════════════════════════════════════

    fn exec_stmt(&mut self, stmt: &Stmt) -> StmtResult {
        match stmt {
            Stmt::ActionDecl(_)  => Ok(None),   // ya registrado en run()
            Stmt::ClassDecl(_)   => Ok(None),   // solo definición, nada que ejecutar
            Stmt::RuleDecl(_)    => Ok(None),   // compile-time only
            Stmt::ApplyStmt(_)   => Ok(None),   // compile-time only

            Stmt::Let(s)         => { self.exec_let(s)?;         Ok(None) }
            Stmt::If(s)          => self.exec_if(s),
            Stmt::For(s)         => self.exec_for(s),
            Stmt::While(s)       => self.exec_while(s),
            Stmt::Return(s)      => self.exec_return(s),
            Stmt::Block(b)       => self.exec_block(b),
            Stmt::ExprStmt(e)    => { self.eval_expr(&e.expr)?;  Ok(None) }
        }
    }

    // ── let ───────────────────────────────────────────────────────────────

    fn exec_let(&mut self, s: &LetStmt) -> Result<(), RuntimeError> {
        let value = self.eval_expr(&s.value)?;
        self.env.define(&s.name, value);
        Ok(())
    }

    // ── if / else ─────────────────────────────────────────────────────────

    fn exec_if(&mut self, s: &IfStmt) -> StmtResult {
        let cond = self.eval_expr(&s.condition)?;
        if cond.is_truthy() {
            return self.exec_block(&s.then_block);
        }
        if let Some(else_b) = &s.else_block {
            match else_b.as_ref() {
                ElseBranch::Block(b) => return self.exec_block(b),
                ElseBranch::If(i)    => return self.exec_if(i),
            }
        }
        Ok(None)
    }

    // ── for ───────────────────────────────────────────────────────────────

    fn exec_for(&mut self, s: &ForStmt) -> StmtResult {
        let from = self.eval_expr(&s.from)?;
        let to   = self.eval_expr(&s.to)?;

        let (start, end) = match (from, to) {
            (ArkenValue::Int(a), ArkenValue::Int(b)) => (a, b),
            (f, t) => return Err(RuntimeError::new(
                format!("el rango del `for` debe ser Int..Int, encontré {}..{}", f.type_name(), t.type_name()),
                s.span.clone(),
            )),
        };

        self.env.push_scope();
        self.env.define(&s.var, ArkenValue::Int(start));

        for i in start..end {
            // Actualizar la variable de iteración
            self.env.set(&s.var, ArkenValue::Int(i));

            // Ejecutar el cuerpo SIN abrir scope extra (el for ya lo abrió)
            for stmt in &s.body.stmts {
                if let Some(sig) = self.exec_stmt(stmt)? {
                    self.env.pop_scope();
                    return Ok(Some(sig)); // propagar return
                }
            }
        }

        self.env.pop_scope();
        Ok(None)
    }

    // ── while ─────────────────────────────────────────────────────────────

    fn exec_while(&mut self, s: &WhileStmt) -> StmtResult {
        loop {
            let cond = self.eval_expr(&s.condition)?;
            if !cond.is_truthy() { break; }

            if let Some(sig) = self.exec_block(&s.body)? {
                return Ok(Some(sig));
            }
        }
        Ok(None)
    }

    // ── return ────────────────────────────────────────────────────────────

    fn exec_return(&mut self, s: &ReturnStmt) -> StmtResult {
        let value = match &s.value {
            Some(e) => self.eval_expr(e)?,
            None    => ArkenValue::Null,
        };
        Ok(Some(Signal::Return(value)))
    }

    // ── block ─────────────────────────────────────────────────────────────

    fn exec_block(&mut self, b: &Block) -> StmtResult {
        self.env.push_scope();
        for stmt in &b.stmts {
            if let Some(sig) = self.exec_stmt(stmt)? {
                self.env.pop_scope();
                return Ok(Some(sig));
            }
        }
        self.env.pop_scope();
        Ok(None)
    }

    // ═══════════════════════════════════════════════════════════════════════
    // EXPRESIONES
    // ═══════════════════════════════════════════════════════════════════════

    pub fn eval_expr(&mut self, expr: &Expr) -> EvalResult {
        match expr {
            // ── Literales ────────────────────────────────────────────────
            Expr::Integer(n, _) => Ok(ArkenValue::Int(*n)),
            Expr::Float(f, _)   => Ok(ArkenValue::Float(*f)),
            Expr::Str(s, _)     => Ok(ArkenValue::Str(s.clone())),
            Expr::Bool(b, _)    => Ok(ArkenValue::Bool(*b)),
            Expr::Null(_)       => Ok(ArkenValue::Null),

            // ── Identificador ────────────────────────────────────────────
            Expr::Ident(name, span) => {
                self.env.get(name).ok_or_else(|| RuntimeError::new(
                    format!("variable `{}` no definida", name),
                    span.clone(),
                ))
            }

            // ── new Clase ────────────────────────────────────────────────
            Expr::New(class_name, _) => {
                Ok(ArkenValue::Object {
                    class_name: class_name.clone(),
                    fields: Rc::new(RefCell::new(HashMap::new())),
                })
            }

            // ── Array ────────────────────────────────────────────────────
            Expr::Array(elements, _) => {
                let mut vals = Vec::new();
                for el in elements {
                    vals.push(self.eval_expr(el)?);
                }
                Ok(ArkenValue::Array(Rc::new(RefCell::new(vals))))
            }

            // ── Acceso a campo ───────────────────────────────────────────
            Expr::FieldAccess(f) => {
                let obj = self.eval_expr(&f.object)?;
                match obj {
                    ArkenValue::Object { fields, .. } => {
                        fields.borrow().get(&f.field).cloned().ok_or_else(|| {
                            RuntimeError::new(
                                format!("campo `{}` no existe en el objeto", f.field),
                                f.span.clone(),
                            )
                        })
                    }
                    other => Err(RuntimeError::new(
                        format!("acceso a campo en valor no-objeto: {}", other.type_name()),
                        f.span.clone(),
                    )),
                }
            }

            // ── Llamada a función ────────────────────────────────────────
            Expr::Call(c) => self.eval_call(c),

            // ── Binaria ──────────────────────────────────────────────────
            Expr::Binary(b) => self.eval_binary(b),

            // ── Unaria ───────────────────────────────────────────────────
            Expr::Unary(u) => {
                let val = self.eval_expr(&u.operand)?;
                match u.op {
                    UnaryOp::Not => match val {
                        ArkenValue::Bool(b) => Ok(ArkenValue::Bool(!b)),
                        other => Ok(ArkenValue::Bool(!other.is_truthy())),
                    },
                    UnaryOp::Neg => match val {
                        ArkenValue::Int(n)   => Ok(ArkenValue::Int(-n)),
                        ArkenValue::Float(f) => Ok(ArkenValue::Float(-f)),
                        other => Err(RuntimeError::new(
                            format!("no se puede negar {}", other.type_name()),
                            u.span.clone(),
                        )),
                    },
                }
            }

            // ── Asignación ───────────────────────────────────────────────
            Expr::Assign(a) => self.eval_assign(a),

            // ── Índice ───────────────────────────────────────────────────
            Expr::Index(i) => {
                let obj = self.eval_expr(&i.object)?;
                let idx = self.eval_expr(&i.index)?;
                match (obj, idx) {
                    (ArkenValue::Array(arr), ArkenValue::Int(n)) => {
                        let arr = arr.borrow();
                        let idx = if n < 0 { arr.len() as i64 + n } else { n } as usize;
                        arr.get(idx).cloned().ok_or_else(|| RuntimeError::new(
                            format!("índice {} fuera de rango (len={})", n, arr.len()),
                            i.span.clone(),
                        ))
                    }
                    (ArkenValue::Str(s), ArkenValue::Int(n)) => {
                        let chars: Vec<char> = s.chars().collect();
                        let idx = if n < 0 { chars.len() as i64 + n } else { n } as usize;
                        chars.get(idx).map(|c| ArkenValue::Str(c.to_string()))
                            .ok_or_else(|| RuntimeError::new(
                                format!("índice {} fuera de rango", n),
                                i.span.clone(),
                            ))
                    }
                    (obj, idx) => Err(RuntimeError::new(
                        format!("no se puede indexar {} con {}", obj.type_name(), idx.type_name()),
                        i.span.clone(),
                    )),
                }
            }
        }
    }

    // ── Llamada ───────────────────────────────────────────────────────────

    fn eval_call(&mut self, c: &CallExpr) -> EvalResult {
        // Casos especiales: funciones nativas
        if let Expr::Ident(name, span) = &c.callee {
            match name.as_str() {
                "print" => {
                    for arg in &c.args {
                        let v = self.eval_expr(arg)?;
                        print!("{}", v.display());
                    }
                    return Ok(ArkenValue::Null);
                }
                "println" => {
                    for arg in &c.args {
                        let v = self.eval_expr(arg)?;
                        print!("{}", v.display());
                    }
                    println!();
                    return Ok(ArkenValue::Null);
                }
                "len" => {
                    if c.args.len() != 1 {
                        return Err(RuntimeError::new("len() requiere 1 argumento", span.clone()));
                    }
                    let v = self.eval_expr(&c.args[0])?;
                    return match v {
                        ArkenValue::Str(s)    => Ok(ArkenValue::Int(s.len() as i64)),
                        ArkenValue::Array(a)  => Ok(ArkenValue::Int(a.borrow().len() as i64)),
                        other => Err(RuntimeError::new(
                            format!("len() no soporta {}", other.type_name()), span.clone()
                        )),
                    };
                }
                "str" => {
                    if c.args.len() != 1 {
                        return Err(RuntimeError::new("str() requiere 1 argumento", span.clone()));
                    }
                    let v = self.eval_expr(&c.args[0])?;
                    return Ok(ArkenValue::Str(v.display()));
                }
                _ => {}
            }
        }

        // Función definida en ARKEN
        let callee_val = self.eval_expr(&c.callee)?;

        match callee_val {
            ArkenValue::Function { params, body, .. } => {
                // Evaluar argumentos en el scope actual
                let mut arg_vals = Vec::new();
                for arg in &c.args {
                    arg_vals.push(self.eval_expr(arg)?);
                }

                // Ejecutar en scope nuevo con los parámetros definidos
                self.env.push_scope();
                for (param, val) in params.iter().zip(arg_vals) {
                    self.env.define(param, val);
                }

                let mut result = ArkenValue::Null;
                for stmt in &body {
                    match self.exec_stmt(stmt)? {
                        Some(Signal::Return(v)) => { result = v; break; }
                        None => {}
                    }
                }

                self.env.pop_scope();
                Ok(result)
            }
            other => Err(RuntimeError::new(
                format!("`{}` no es una función invocable", other.type_name()),
                c.span.clone(),
            )),
        }
    }

    // ── Binaria ───────────────────────────────────────────────────────────

    fn eval_binary(&mut self, b: &BinaryExpr) -> EvalResult {
        // Cortocircuito para && y ||
        if b.op == BinaryOp::And {
            let l = self.eval_expr(&b.left)?;
            if !l.is_truthy() { return Ok(ArkenValue::Bool(false)); }
            let r = self.eval_expr(&b.right)?;
            return Ok(ArkenValue::Bool(r.is_truthy()));
        }
        if b.op == BinaryOp::Or {
            let l = self.eval_expr(&b.left)?;
            if l.is_truthy() { return Ok(ArkenValue::Bool(true)); }
            let r = self.eval_expr(&b.right)?;
            return Ok(ArkenValue::Bool(r.is_truthy()));
        }

        let left  = self.eval_expr(&b.left)?;
        let right = self.eval_expr(&b.right)?;

        match b.op {
            BinaryOp::Add => self.eval_add(left, right, &b.span),
            BinaryOp::Sub => self.eval_arith(left, right, '-', &b.span),
            BinaryOp::Mul => self.eval_arith(left, right, '*', &b.span),
            BinaryOp::Div => self.eval_arith(left, right, '/', &b.span),
            BinaryOp::Mod => self.eval_arith(left, right, '%', &b.span),

            BinaryOp::Eq    => Ok(ArkenValue::Bool(left.equals(&right))),
            BinaryOp::NotEq => Ok(ArkenValue::Bool(!left.equals(&right))),

            BinaryOp::Lt   => self.eval_cmp(left, right, '<', &b.span),
            BinaryOp::Gt   => self.eval_cmp(left, right, '>', &b.span),
            BinaryOp::LtEq => self.eval_cmp(left, right, 'L', &b.span),
            BinaryOp::GtEq => self.eval_cmp(left, right, 'G', &b.span),

            BinaryOp::And | BinaryOp::Or => unreachable!(), // manejado arriba
        }
    }

    fn eval_add(&self, l: ArkenValue, r: ArkenValue, span: &Span) -> EvalResult {
        match (l, r) {
            (ArkenValue::Int(a),   ArkenValue::Int(b))   => Ok(ArkenValue::Int(a + b)),
            (ArkenValue::Float(a), ArkenValue::Float(b)) => Ok(ArkenValue::Float(a + b)),
            (ArkenValue::Int(a),   ArkenValue::Float(b)) => Ok(ArkenValue::Float(a as f64 + b)),
            (ArkenValue::Float(a), ArkenValue::Int(b))   => Ok(ArkenValue::Float(a + b as f64)),
            (ArkenValue::Str(a),   ArkenValue::Str(b))   => Ok(ArkenValue::Str(a + &b)),
            (ArkenValue::Str(a),   other)                => Ok(ArkenValue::Str(a + &other.display())),
            (l, r) => Err(RuntimeError::new(
                format!("no se puede sumar {} y {}", l.type_name(), r.type_name()), span.clone()
            )),
        }
    }

    fn eval_arith(&self, l: ArkenValue, r: ArkenValue, op: char, span: &Span) -> EvalResult {
        let (a, b, is_float) = match (&l, &r) {
            (ArkenValue::Int(a),   ArkenValue::Int(b))   => (*a as f64, *b as f64, false),
            (ArkenValue::Float(a), ArkenValue::Float(b)) => (*a, *b, true),
            (ArkenValue::Int(a),   ArkenValue::Float(b)) => (*a as f64, *b, true),
            (ArkenValue::Float(a), ArkenValue::Int(b))   => (*a, *b as f64, true),
            _ => return Err(RuntimeError::new(
                format!("operación aritmética inválida: {} {} {}", l.type_name(), op, r.type_name()),
                span.clone(),
            )),
        };

        if (op == '/' || op == '%') && b == 0.0 {
            return Err(RuntimeError::new("división por cero", span.clone()));
        }

        let result = match op {
            '-' => a - b,
            '*' => a * b,
            '/' => a / b,
            '%' => a % b,
            _   => unreachable!(),
        };

        if is_float { Ok(ArkenValue::Float(result)) }
        else        { Ok(ArkenValue::Int(result as i64)) }
    }

    fn eval_cmp(&self, l: ArkenValue, r: ArkenValue, op: char, span: &Span) -> EvalResult {
        let result = match (&l, &r) {
            (ArkenValue::Int(a),   ArkenValue::Int(b))   => cmp_op(*a as f64, *b as f64, op),
            (ArkenValue::Float(a), ArkenValue::Float(b)) => cmp_op(*a, *b, op),
            (ArkenValue::Int(a),   ArkenValue::Float(b)) => cmp_op(*a as f64, *b, op),
            (ArkenValue::Float(a), ArkenValue::Int(b))   => cmp_op(*a, *b as f64, op),
            (ArkenValue::Str(a),   ArkenValue::Str(b)) => match op {
                '<' => a < b,  '>' => a > b,
                'L' => a <= b, 'G' => a >= b,
                _   => unreachable!(),
            },
            _ => return Err(RuntimeError::new(
                format!("no se pueden comparar {} y {}", l.type_name(), r.type_name()),
                span.clone(),
            )),
        };
        Ok(ArkenValue::Bool(result))
    }

    // ── Asignación ────────────────────────────────────────────────────────

    fn eval_assign(&mut self, a: &AssignExpr) -> EvalResult {
        // Para +=, -=, *=, /=: leer el valor actual y combinarlo
        let new_value = if a.op != AssignOp::Assign {
            let current = self.read_assign_target(&a.target, &a.span)?;
            let rhs     = self.eval_expr(&a.value)?;
            let op = match a.op {
                AssignOp::AddAssign => BinaryOp::Add,
                AssignOp::SubAssign => BinaryOp::Sub,
                AssignOp::MulAssign => BinaryOp::Mul,
                AssignOp::DivAssign => BinaryOp::Div,
                AssignOp::Assign    => unreachable!(),
            };
            let fake = BinaryExpr { left: Expr::Null(a.span.clone()), op, right: Expr::Null(a.span.clone()), span: a.span.clone() };
            // Evaluamos la operación directamente
            match op {
                BinaryOp::Add => self.eval_add(current, rhs, &a.span)?,
                BinaryOp::Sub => self.eval_arith(current, rhs, '-', &a.span)?,
                BinaryOp::Mul => self.eval_arith(current, rhs, '*', &a.span)?,
                BinaryOp::Div => self.eval_arith(current, rhs, '/', &a.span)?,
                _ => { let _ = fake; unreachable!() }
            }
        } else {
            self.eval_expr(&a.value)?
        };

        self.write_assign_target(&a.target, new_value.clone(), &a.span)?;
        Ok(new_value)
    }

    fn read_assign_target(&mut self, target: &AssignTarget, span: &Span) -> EvalResult {
        match target {
            AssignTarget::Ident(name) => {
                self.env.get(name).ok_or_else(|| RuntimeError::new(
                    format!("variable `{}` no definida", name), span.clone()
                ))
            }
            AssignTarget::Field(f) => self.eval_expr(&Expr::FieldAccess(f.clone())),
            AssignTarget::Index(i) => self.eval_expr(&Expr::Index(i.clone())),
        }
    }

    fn write_assign_target(
        &mut self,
        target: &AssignTarget,
        value: ArkenValue,
        span: &Span,
    ) -> Result<(), RuntimeError> {
        match target {
            AssignTarget::Ident(name) => {
                if !self.env.set(name, value.clone()) {
                    self.env.define(name, value);
                }
                Ok(())
            }
            AssignTarget::Field(f) => {
                let obj = self.eval_expr(&f.object)?;
                match obj {
                    ArkenValue::Object { fields, .. } => {
                        fields.borrow_mut().insert(f.field.clone(), value);
                        Ok(())
                    }
                    other => Err(RuntimeError::new(
                        format!("acceso a campo en {}", other.type_name()), span.clone()
                    )),
                }
            }
            AssignTarget::Index(i) => {
                let arr = self.eval_expr(&i.object)?;
                let idx = self.eval_expr(&i.index)?;
                match (arr, idx) {
                    (ArkenValue::Array(a), ArkenValue::Int(n)) => {
                        let mut arr = a.borrow_mut();
                        let len = arr.len() as i64;
                        let idx = if n < 0 { len + n } else { n } as usize;
                        if idx >= arr.len() {
                            return Err(RuntimeError::new(
                                format!("índice {} fuera de rango", n), span.clone()
                            ));
                        }
                        arr[idx] = value;
                        Ok(())
                    }
                    (obj, idx) => Err(RuntimeError::new(
                        format!("no se puede indexar {} con {}", obj.type_name(), idx.type_name()),
                        span.clone()
                    )),
                }
            }
        }
    }
}

// ── Helper de comparación ─────────────────────────────────────────────────

fn cmp_op(a: f64, b: f64, op: char) -> bool {
    match op {
        '<' => a < b,
        '>' => a > b,
        'L' => a <= b,   // 'L' = LtEq (<=)
        'G' => a >= b,   // 'G' = GtEq (>=)
        _   => false,
    }
}