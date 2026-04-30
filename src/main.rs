// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — entry point (Etapa 2: Parser + AST)
// ═══════════════════════════════════════════════════════════════════════════

mod lexer;
mod parser;

use lexer::Lexer;
use parser::Parser;
use parser::ast::*;

fn main() {
    let source = r#"
class Cliente {
    let nombre: String;
    let edad:   Int;
}

action saludar(nombre: String, veces: Int) -> String {
    let msg = "Hola, " + nombre;
    let i   = 0;

    for i in 0..veces {
        if i == 0 {
            msg += "!";
        } else {
            msg += ".";
        }
    }

    while i < 10 {
        i += 1;
    }

    return msg;
}

rule MaxLength {
    target Cliente.nombre {
        length <= 128
    }
}

apply MaxLength to Cliente;

let pi   = 3.14159;
let nums = [1, 2, 3, 42];
let c    = new Cliente;
c.nombre = "Ana";
let s    = saludar(c.nombre, 3);
"#;

    println!("═══════════════════════════════════════════════════");
    println!("  ARKEN Compiler — Etapa 2: Parser + AST");
    println!("═══════════════════════════════════════════════════\n");

    // ── Etapa 1: Lexer ──────────────────────────────────────────────────
    let tokens = match Lexer::new(source).tokenize() {
        Ok(t)  => t,
        Err(e) => { eprintln!("✗ LexError: {}", e); return; }
    };
    println!("✓ Lexer: {} tokens\n", tokens.len() - 1);

    // ── Etapa 2: Parser ─────────────────────────────────────────────────
    let program = match Parser::new(tokens).parse() {
        Ok(p)  => p,
        Err(e) => { eprintln!("✗ ParseError: {}", e); return; }
    };

    println!("✓ Parser: {} nodos top-level\n", program.stmts.len());
    println!("── AST ─────────────────────────────────────────────\n");
    print_program(&program);
}


fn print_program(program: &Program) {
    for stmt in &program.stmts {
        print_stmt(stmt, 0);
    }
}

fn indent(level: usize) -> String {
    "  ".repeat(level)
}

fn print_stmt(stmt: &Stmt, level: usize) {
    let i = indent(level);
    match stmt {
        Stmt::ClassDecl(c) => {
            println!("{}ClassDecl `{}`", i, c.name);
            for f in &c.fields {
                println!("{}  field `{}`: {}", i, f.name, f.ty.name);
            }
        }
        Stmt::ActionDecl(a) => {
            let ret = a.return_type.as_ref().map(|t| t.name.clone()).unwrap_or("void".into());
            let params: Vec<_> = a.params.iter()
                .map(|p| format!("{}: {}", p.name, p.ty.name))
                .collect();
            println!("{}ActionDecl `{}({}) -> {}`", i, a.name, params.join(", "), ret);
            for s in &a.body.stmts { print_stmt(s, level + 1); }
        }
        Stmt::RuleDecl(r) => {
            println!("{}RuleDecl `{}`", i, r.name);
            for t in &r.targets {
                println!("{}  target `{}.{}`", i, t.class_name, t.field_name);
                for c in &t.body {
                    println!("{}    constraint: {}", i, print_expr(&c.expr));
                }
            }
        }
        Stmt::ApplyStmt(a) => {
            println!("{}ApplyStmt `{}` to `{}`", i, a.rule_name, a.class_name);
        }
        Stmt::Let(l) => {
            let ty = l.ty.as_ref().map(|t| format!(": {}", t.name)).unwrap_or_default();
            println!("{}Let `{}`{} = {}", i, l.name, ty, print_expr(&l.value));
        }
        Stmt::If(stmt) => {
            println!("{}If ({})", i, print_expr(&stmt.condition));
            println!("{}  then:", i);
            for s in &stmt.then_block.stmts { print_stmt(s, level + 2); }
            if let Some(else_b) = &stmt.else_block {
                println!("{}  else:", i);
                match else_b.as_ref() {
                    ElseBranch::Block(b) => for s in &b.stmts { print_stmt(s, level + 2); }
                    ElseBranch::If(s)    => print_stmt(&Stmt::If(s.clone()), level + 2),
                }
            }
        }
        Stmt::For(f) => {
            println!("{}For `{}` in {}..{}", i, f.var, print_expr(&f.from), print_expr(&f.to));
            for s in &f.body.stmts { print_stmt(s, level + 1); }
        }
        Stmt::While(w) => {
            println!("{}While ({})", i, print_expr(&w.condition));
            for s in &w.body.stmts { print_stmt(s, level + 1); }
        }
        Stmt::Return(r) => {
            let val = r.value.as_ref().map(print_expr).unwrap_or("void".into());
            println!("{}Return {}", i, val);
        }
        Stmt::Block(b) => {
            println!("{}Block", i);
            for s in &b.stmts { print_stmt(s, level + 1); }
        }
        Stmt::ExprStmt(e) => {
            println!("{}ExprStmt: {}", i, print_expr(&e.expr));
        }
    }
}

fn print_expr(expr: &Expr) -> String {
    match expr {
        Expr::Integer(n, _)  => n.to_string(),
        Expr::Float(f, _)    => f.to_string(),
        Expr::Str(s, _)      => format!("{:?}", s),
        Expr::Bool(b, _)     => b.to_string(),
        Expr::Null(_)        => "null".into(),
        Expr::Ident(n, _)    => n.clone(),
        Expr::New(c, _)      => format!("new {}", c),
        Expr::Array(els, _)  => {
            let s: Vec<_> = els.iter().map(print_expr).collect();
            format!("[{}]", s.join(", "))
        }
        Expr::Binary(b) => format!("({} {} {})", print_expr(&b.left), b.op, print_expr(&b.right)),
        Expr::Unary(u)  => {
            let op = match u.op { UnaryOp::Neg => "-", UnaryOp::Not => "!" };
            format!("({} {})", op, print_expr(&u.operand))
        }
        Expr::Assign(a) => {
            let t = match &a.target {
                AssignTarget::Ident(n) => n.clone(),
                AssignTarget::Field(f) => format!("{}.{}", print_expr(&f.object), f.field),
                AssignTarget::Index(i) => format!("{}[{}]", print_expr(&i.object), print_expr(&i.index)),
            };
            let op = match a.op {
                AssignOp::Assign    => "=",
                AssignOp::AddAssign => "+=",
                AssignOp::SubAssign => "-=",
                AssignOp::MulAssign => "*=",
                AssignOp::DivAssign => "/=",
            };
            format!("{} {} {}", t, op, print_expr(&a.value))
        }
        Expr::FieldAccess(f) => format!("{}.{}", print_expr(&f.object), f.field),
        Expr::Call(c) => {
            let args: Vec<_> = c.args.iter().map(print_expr).collect();
            format!("{}({})", print_expr(&c.callee), args.join(", "))
        }
        Expr::Index(i) => format!("{}[{}]", print_expr(&i.object), print_expr(&i.index)),
    }
}