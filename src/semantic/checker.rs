// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Analizador Semántico
// ═══════════════════════════════════════════════════════════════════════════

use crate::lexer::token::Span;
use crate::parser::ast::*;
use crate::semantic::symbol_table::{Symbol, SymbolTable};
use crate::semantic::types::ArkenType;

#[derive(Debug, Clone)]
pub struct SemanticError {
    pub msg:  String,
    pub span: Span,
}

impl SemanticError {
    fn new(msg: impl Into<String>, span: Span) -> Self {
        Self { msg: msg.into(), span }
    }
}

impl std::fmt::Display for SemanticError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[SemanticError @ {}] {}", self.span, self.msg)
    }
}

impl std::error::Error for SemanticError {}


pub struct SemanticChecker {
    pub symbols: SymbolTable,
    /// Tipo de retorno esperado dentro de la action actual (None = top-level)
    current_return_type: Option<ArkenType>,
    /// Errores acumulados (no paramos al primero)
    pub errors: Vec<SemanticError>,
}

impl SemanticChecker {
    pub fn new() -> Self {
        let mut checker = Self {
            symbols:             SymbolTable::new(),
            current_return_type: None,
            errors:              Vec::new(),
        };
        checker.register_builtins();  // ← añadir esta línea
        checker
    }

    fn register_builtins(&mut self) {
        use crate::lexer::token::Span;
        let s = Span::new(0, 0, 0);

        self.symbols.define("println", Symbol::Action {
            params:      vec![("value".into(), ArkenType::Unknown)],
            return_type: ArkenType::Void,
            defined_at:  s.clone(),
        });
        self.symbols.define("print", Symbol::Action {
            params:      vec![("value".into(), ArkenType::Unknown)],
            return_type: ArkenType::Void,
            defined_at:  s.clone(),
        });
        self.symbols.define("str", Symbol::Action {
            params:      vec![("value".into(), ArkenType::Unknown)],
            return_type: ArkenType::Str,
            defined_at:  s.clone(),
        });
        self.symbols.define("len", Symbol::Action {
            params:      vec![("value".into(), ArkenType::Unknown)],
            return_type: ArkenType::Int,
            defined_at:  s.clone(),
        });
    }
    pub fn check(&mut self, program: &Program) -> Result<(), Vec<SemanticError>> {
        self.prescan(program);
        for stmt in &program.stmts {
            self.check_stmt(stmt);
        }

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors.clone())
        }
    }


    fn prescan(&mut self, program: &Program) {
        for stmt in &program.stmts {
            match stmt {
                Stmt::ClassDecl(c)  => self.register_class(c),
                Stmt::ActionDecl(a) => self.register_action(a),
                _                   => {}
            }
        }
    }

    fn register_class(&mut self, c: &ClassDecl) {
        let fields = c.fields.iter()
            .map(|f| (f.name.clone(), ArkenType::from_name(&f.ty.name)))
            .collect();
        self.symbols.define(&c.name, Symbol::Class {
            fields,
            defined_at: c.span.clone(),
        });
    }

    fn register_action(&mut self, a: &ActionDecl) {
        let params = a.params.iter()
            .map(|p| (p.name.clone(), ArkenType::from_name(&p.ty.name)))
            .collect();
        let return_type = a.return_type.as_ref()
            .map(|t| ArkenType::from_name(&t.name))
            .unwrap_or(ArkenType::Void);
        self.symbols.define(&a.name, Symbol::Action {
            params,
            return_type,
            defined_at: a.span.clone(),
        });
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::ClassDecl(_)   => { /* ya registrado en prescan */ }
            Stmt::ActionDecl(a)  => self.check_action_decl(a),
            Stmt::RuleDecl(r)    => self.check_rule_decl(r),
            Stmt::ApplyStmt(a)   => self.check_apply_stmt(a),
            Stmt::Let(l)         => self.check_let_stmt(l),
            Stmt::If(s)          => self.check_if_stmt(s),
            Stmt::For(s)         => self.check_for_stmt(s),
            Stmt::While(s)       => self.check_while_stmt(s),
            Stmt::Return(s)      => self.check_return_stmt(s),
            Stmt::Block(b)       => self.check_block(b),
            Stmt::ExprStmt(e)    => { self.infer_expr(&e.expr); }
        }
    }

    fn check_action_decl(&mut self, a: &ActionDecl) {
        let return_type = a.return_type.as_ref()
            .map(|t| ArkenType::from_name(&t.name))
            .unwrap_or(ArkenType::Void);

        self.symbols.push_scope();
        self.current_return_type = Some(return_type);

        for param in &a.params {
            let ty = ArkenType::from_name(&param.ty.name);
            self.symbols.define(&param.name, Symbol::Variable {
                ty,
                is_mutable: true,
                defined_at: param.span.clone(),
            });
        }

        self.check_block(&a.body);

        self.current_return_type = None;
        self.symbols.pop_scope();
    }


    fn check_rule_decl(&mut self, r: &RuleDecl) {
        for target in &r.targets {
            match self.symbols.lookup(&target.class_name) {
                Some(Symbol::Class { fields, .. }) => {
                    let field_exists = fields.iter().any(|(n, _)| n == &target.field_name);
                    if !field_exists {
                        self.error(format!(
                            "la clase `{}` no tiene el campo `{}`",
                            target.class_name, target.field_name
                        ), target.span.clone());
                    }
                }
                Some(_) => self.error(
                    format!("`{}` no es una clase", target.class_name),
                    target.span.clone(),
                ),
                None => self.error(
                    format!("clase `{}` no definida", target.class_name),
                    target.span.clone(),
                ),
            }

            self.symbols.push_scope();
            self.symbols.define("length", Symbol::Variable {
                ty: ArkenType::Int, is_mutable: false,
                defined_at: target.span.clone(),
            });
            self.symbols.define("value", Symbol::Variable {
                ty: ArkenType::Unknown, is_mutable: false,
                defined_at: target.span.clone(),
            });

            for constraint in &target.body {
                self.infer_expr(&constraint.expr);
            }

            self.symbols.pop_scope();
        }
    }


    fn check_apply_stmt(&mut self, a: &ApplyStmt) {
        if self.symbols.lookup(&a.class_name).is_none() {
            self.error(
                format!("clase `{}` no definida en `apply`", a.class_name),
                a.span.clone(),
            );
        }
    }


    fn check_let_stmt(&mut self, l: &LetStmt) {
        let value_type = self.infer_expr(&l.value);

        if let Some(ann) = &l.ty {
            let declared = ArkenType::from_name(&ann.name);
            if !value_type.is_compatible_with(&declared) {
                self.error(format!(
                    "tipo incompatible en `let {}`: se declaró `{}` pero el valor es `{}`",
                    l.name, declared, value_type
                ), l.span.clone());
            }
        }

        if self.symbols.defined_in_current_scope(&l.name) {
            self.error(format!(
                "variable `{}` ya definida en este scope", l.name
            ), l.span.clone());
        }

        let ty = if let Some(ann) = &l.ty {
            ArkenType::from_name(&ann.name)
        } else {
            value_type
        };

        self.symbols.define(&l.name, Symbol::Variable {
            ty,
            is_mutable: true,
            defined_at: l.span.clone(),
        });
    }


    fn check_if_stmt(&mut self, s: &IfStmt) {
        let cond_ty = self.infer_expr(&s.condition);
        if cond_ty != ArkenType::Bool && cond_ty != ArkenType::Unknown {
            self.error(format!(
                "condición del `if` debe ser Bool, encontré `{}`", cond_ty
            ), s.condition.span().clone());
        }
        self.check_block(&s.then_block);
        if let Some(else_b) = &s.else_block {
            match else_b.as_ref() {
                ElseBranch::Block(b) => self.check_block(b),
                ElseBranch::If(i)    => self.check_if_stmt(i),
            }
        }
    }


    fn check_for_stmt(&mut self, s: &ForStmt) {
        let from_ty = self.infer_expr(&s.from);
        let to_ty   = self.infer_expr(&s.to);

        if !matches!(from_ty, ArkenType::Int | ArkenType::Unknown) {
            self.error(format!(
                "rango del `for` debe ser Int, encontré `{}`", from_ty
            ), s.span.clone());
        }
        if !matches!(to_ty, ArkenType::Int | ArkenType::Unknown) {
            self.error(format!(
                "límite del `for` debe ser Int, encontré `{}`", to_ty
            ), s.span.clone());
        }

        self.symbols.push_scope();
        self.symbols.define(&s.var, Symbol::Variable {
            ty: ArkenType::Int, is_mutable: true, defined_at: s.span.clone(),
        });
        self.check_block_inner(&s.body);
        self.symbols.pop_scope();
    }

    fn check_while_stmt(&mut self, s: &WhileStmt) {
        let cond_ty = self.infer_expr(&s.condition);
        if cond_ty != ArkenType::Bool && cond_ty != ArkenType::Unknown {
            self.error(format!(
                "condición del `while` debe ser Bool, encontré `{}`", cond_ty
            ), s.condition.span().clone());
        }
        self.check_block(&s.body);
    }


    fn check_return_stmt(&mut self, s: &ReturnStmt) {
        let ret_ty = s.value.as_ref()
            .map(|e| self.infer_expr(e))
            .unwrap_or(ArkenType::Void);

        if let Some(expected) = &self.current_return_type.clone() {
            if !ret_ty.is_compatible_with(expected) && ret_ty != ArkenType::Unknown {
                self.error(format!(
                    "tipo de retorno incorrecto: se esperaba `{}`, encontré `{}`",
                    expected, ret_ty
                ), s.span.clone());
            }
        }
    }



    fn check_block(&mut self, b: &Block) {
        self.symbols.push_scope();
        self.check_block_inner(b);
        self.symbols.pop_scope();
    }

    fn check_block_inner(&mut self, b: &Block) {
        for stmt in &b.stmts {
            self.check_stmt(stmt);
        }
    }

    pub fn infer_expr(&mut self, expr: &Expr) -> ArkenType {
        match expr {
            Expr::Integer(_, _) => ArkenType::Int,
            Expr::Float(_, _)   => ArkenType::Float,
            Expr::Str(_, _)     => ArkenType::Str,
            Expr::Bool(_, _)    => ArkenType::Bool,
            Expr::Null(_)       => ArkenType::Null,
            Expr::Ident(name, span) => {
                match self.symbols.lookup(name) {
                    Some(sym) => sym.ty(),
                    None => {
                        self.error(
                            format!("variable `{}` no declarada", name),
                            span.clone(),
                        );
                        ArkenType::Unknown
                    }
                }
            }

            Expr::New(class_name, span) => {
                match self.symbols.lookup(class_name) {
                    Some(Symbol::Class { .. }) => ArkenType::Class(class_name.clone()),
                    Some(_) => {
                        self.error(
                            format!("`{}` no es una clase", class_name), span.clone()
                        );
                        ArkenType::Unknown
                    }
                    None => {
                        self.error(
                            format!("clase `{}` no definida", class_name), span.clone()
                        );
                        ArkenType::Unknown
                    }
                }
            }

            Expr::Array(elements, span) => {
                if elements.is_empty() {
                    return ArkenType::Array(Box::new(ArkenType::Unknown));
                }
                let first_ty = self.infer_expr(&elements[0]);
                for el in elements.iter().skip(1) {
                    let ty = self.infer_expr(el);
                    if !ty.is_compatible_with(&first_ty) {
                        self.error(format!(
                            "tipos mixtos en array: se esperaba `{}`, encontré `{}`",
                            first_ty, ty
                        ), span.clone());
                    }
                }
                ArkenType::Array(Box::new(first_ty))
            }

            Expr::FieldAccess(f) => {
                let obj_ty = self.infer_expr(&f.object);
                match &obj_ty {
                    ArkenType::Class(class_name) => {
                        let class_name = class_name.clone();
                        match self.symbols.lookup(&class_name) {
                            Some(Symbol::Class { fields, .. }) => {
                                let fields = fields.clone();
                                match fields.iter().find(|(n, _)| n == &f.field) {
                                    Some((_, ty)) => ty.clone(),
                                    None => {
                                        self.error(format!(
                                            "la clase `{}` no tiene el campo `{}`",
                                            class_name, f.field
                                        ), f.span.clone());
                                        ArkenType::Unknown
                                    }
                                }
                            }
                            _ => ArkenType::Unknown,
                        }
                    }
                    ArkenType::Unknown => ArkenType::Unknown,
                    other => {
                        self.error(format!(
                            "acceso a campo en tipo no-objeto: `{}`", other
                        ), f.span.clone());
                        ArkenType::Unknown
                    }
                }
            }

            Expr::Call(c) => {
                let (param_types, return_type) = match &c.callee {
                    Expr::Ident(name, span) => {
                        match self.symbols.lookup(name) {
                            Some(Symbol::Action { params, return_type, .. }) => {
                                let pts: Vec<_> = params.iter().map(|(_, t)| t.clone()).collect();
                                let rt = return_type.clone();
                                (pts, rt)
                            }
                            Some(_) => {
                                self.error(format!("`{}` no es una acción", name), span.clone());
                                return ArkenType::Unknown;
                            }
                            None => {
                                self.error(format!("acción `{}` no definida", name), span.clone());
                                return ArkenType::Unknown;
                            }
                        }
                    }
                    other => {
                        self.infer_expr(other);
                        return ArkenType::Unknown;
                    }
                };

                if c.args.len() != param_types.len() {
                    self.error(format!(
                        "Aridad incorrecta: se esperaban {} argumentos, se pasaron {}",
                        param_types.len(), c.args.len()
                    ), c.span.clone());
                }

                for (i, (arg, expected)) in c.args.iter().zip(param_types.iter()).enumerate() {
                    let arg_ty = self.infer_expr(arg);
                    if expected != &ArkenType::Unknown
                        && !arg_ty.is_compatible_with(expected)
                        && arg_ty != ArkenType::Unknown {                        self.error(format!(
                            "argumento {} incorrecto: se esperaba `{}`, se pasó `{}`",
                            i + 1, expected, arg_ty
                        ), arg.span().clone());
                    }
                }

                return_type
            }

            Expr::Binary(b) => self.check_binary(b),

            Expr::Unary(u) => {
                let ty = self.infer_expr(&u.operand);
                match u.op {
                    UnaryOp::Not => {
                        if ty != ArkenType::Bool && ty != ArkenType::Unknown {
                            self.error(format!(
                                "`!` requiere Bool, encontré `{}`", ty
                            ), u.span.clone());
                        }
                        ArkenType::Bool
                    }
                    UnaryOp::Neg => {
                        if !ty.supports_arithmetic() && ty != ArkenType::Unknown {
                            self.error(format!(
                                "`-` requiere Int o Float, encontré `{}`", ty
                            ), u.span.clone());
                        }
                        ty
                    }
                }
            }

            Expr::Assign(a) => {
                let value_ty = self.infer_expr(&a.value);
                let target_ty = self.check_assign_target(&a.target, a.span.clone());

                if !value_ty.is_compatible_with(&target_ty)
                    && value_ty   != ArkenType::Unknown
                    && target_ty  != ArkenType::Unknown
                {
                    self.error(format!(
                        "asignación incompatible: variable es `{}`, valor es `{}`",
                        target_ty, value_ty
                    ), a.span.clone());
                }
                value_ty
            }

            Expr::Index(i) => {
                let obj_ty = self.infer_expr(&i.object);
                let idx_ty = self.infer_expr(&i.index);

                if idx_ty != ArkenType::Int && idx_ty != ArkenType::Unknown {
                    self.error(
                        format!("índice debe ser Int, encontré `{}`", idx_ty),
                        i.span.clone(),
                    );
                }
                match obj_ty {
                    ArkenType::Array(inner) => *inner,
                    ArkenType::Unknown      => ArkenType::Unknown,
                    other => {
                        self.error(
                            format!("indexación en tipo no-array: `{}`", other),
                            i.span.clone(),
                        );
                        ArkenType::Unknown
                    }
                }
            }
        }
    }


    fn check_binary(&mut self, b: &BinaryExpr) -> ArkenType {
        let l = self.infer_expr(&b.left);
        let r = self.infer_expr(&b.right);

        match &b.op {
            BinaryOp::Add => {
                if !l.supports_add() && l != ArkenType::Unknown {
                    self.error(format!("`+` no soportado para `{}`", l), b.span.clone());
                    return ArkenType::Unknown;
                }
                if !r.supports_arithmetic() && r != ArkenType::Unknown {
                    self.error(format!(
                        "`{}` requiere Int o Float, encontré `{}`", b.op, r
                    ), b.span.clone());
                    return ArkenType::Unknown;
                }
                l
            }

            // Aritméticos: - * / %
            BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => {
                if !l.supports_arithmetic() && l != ArkenType::Unknown {
                    self.error(format!(
                        "`{}` requiere Int o Float, encontré `{}`", b.op, l
                    ), b.span.clone());
                    return ArkenType::Unknown;
                }
                if !l.is_compatible_with(&r) && r != ArkenType::Unknown {
                    self.error(format!(
                        "tipos incompatibles en `{}`: `{}` y `{}`", b.op, l, r
                    ), b.span.clone());
                    return ArkenType::Unknown;
                }
                if l == ArkenType::Float || r == ArkenType::Float { ArkenType::Float }
                else { l }
            }

            BinaryOp::Lt | BinaryOp::Gt | BinaryOp::LtEq | BinaryOp::GtEq => {
                if !l.supports_comparison() && l != ArkenType::Unknown {
                    self.error(format!(
                        "`{}` requiere tipos comparables, encontré `{}`", b.op, l
                    ), b.span.clone());
                }
                ArkenType::Bool
            }

            BinaryOp::Eq | BinaryOp::NotEq => ArkenType::Bool,

            BinaryOp::And | BinaryOp::Or => {
                if l != ArkenType::Bool && l != ArkenType::Unknown {
                    self.error(format!(
                        "`{}` requiere Bool, encontré `{}`", b.op, l
                    ), b.span.clone());
                }
                if r != ArkenType::Bool && r != ArkenType::Unknown {
                    self.error(format!(
                        "`{}` requiere Bool, encontré `{}`", b.op, r
                    ), b.span.clone());
                }
                ArkenType::Bool
            }
        }
    }


    fn check_assign_target(&mut self, target: &AssignTarget, span: Span) -> ArkenType {
        match target {
            AssignTarget::Ident(name) => {
                match self.symbols.lookup(name) {
                    Some(sym) => sym.ty(),
                    None => {
                        self.error(format!("variable `{}` no declarada", name), span);
                        ArkenType::Unknown
                    }
                }
            }
            AssignTarget::Field(f) => {
                self.infer_expr(&Expr::FieldAccess(f.clone()))
            }
            AssignTarget::Index(i) => {
                self.infer_expr(&Expr::Index(i.clone()))
            }
        }
    }


    fn error(&mut self, msg: impl Into<String>, span: Span) {
        self.errors.push(SemanticError::new(msg, span));
    }
}