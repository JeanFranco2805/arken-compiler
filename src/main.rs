// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — entry point (Etapa 5: Interpreter — compilador completo)
// ═══════════════════════════════════════════════════════════════════════════

mod lexer;
mod parser;
mod semantic;
mod rules;
mod interpreter;

use lexer::Lexer;
use parser::Parser;
use semantic::SemanticChecker;
use rules::RulesValidator;
use interpreter::Interpreter;

fn main() {
    // ── Programa ARKEN completo ──────────────────────────────────────────
    let source = r#"
class Cliente {
    let nombre: String;
    let edad:   Int;
}

action saludar(nombre: String, veces: Int) -> String {
    let msg = "Hola, " + nombre + "!";
    let i   = 0;
    while i < veces {
        msg += " x";
        i   += 1;
    }
    return msg;
}

action factorial(n: Int) -> Int {
    if n <= 1 {
        return 1;
    }
    return n * factorial(n - 1);
}

rule MaxLength {
    target Cliente.nombre {
        length <= 64
    }
}

apply MaxLength to Cliente;

// Ejecutar
let c    = new Cliente;
c.nombre = "Ana";
c.edad   = 30;

println(saludar(c.nombre, 3));
println("Factorial de 6: " + str(factorial(6)));

let nums = [10, 20, 30, 40, 50];
let suma = 0;
let i    = 0;
for i in 0..5 {
    suma += nums[i];
}
println("Suma del array: " + str(suma));
println("Longitud: " + str(len(nums)));

let pi   = 3.14159;
let r    = 5;
let area = pi * r * r;
println("Area del circulo: " + str(area));

let activo = true;
if activo && c.edad >= 18 {
    println("Cliente adulto activo: " + c.nombre);
}
"#;

    println!("═══════════════════════════════════════════════════════");
    println!("  ARKEN Compiler — compilador completo (5 etapas)");
    println!("═══════════════════════════════════════════════════════\n");

    let tokens = match Lexer::new(source).tokenize() {
        Ok(t)  => { println!("✓ Lexer    : {} tokens", t.len() - 1); t }
        Err(e) => { eprintln!("✗ LexError: {}", e); return; }
    };

    let program = match Parser::new(tokens).parse() {
        Ok(p)  => { println!("✓ Parser   : {} nodos", p.stmts.len()); p }
        Err(e) => { eprintln!("✗ ParseError: {}", e); return; }
    };

    let mut checker = SemanticChecker::new();
    match checker.check(&program) {
        Ok(())   => println!("✓ Semántica: sin errores"),
        Err(errs) => {
            for e in &errs { eprintln!("✗ {}", e); }
            return;
        }
    }

    let report = RulesValidator::new(&checker.symbols).validate(&program);
    if report.has_problems() {
        for e in &report.rule_errors  { eprintln!("✗ {}", e); }
        for v in &report.violations   { eprintln!("✗ {}", v); }
        return;
    }
    println!("✓ Rules    : {} regla(s) OK", report.compiled.len());

    // Etapa 5: Intérprete
    println!("\n── Output del programa ─────────────────────────────────\n");
    let mut interp = Interpreter::new();
    match interp.run(&program) {
        Ok(())   => println!("\n✓ Ejecución exitosa"),
        Err(e)   => eprintln!("\n✗ RuntimeError: {}", e),
    }
}