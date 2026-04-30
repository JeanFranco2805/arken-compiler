// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — entry point
// ═══════════════════════════════════════════════════════════════════════════

mod lexer;

use lexer::Lexer;

fn main() {
    // ── Código ARKEN de prueba ──────────────────────────────────────────
    // Cubre todos los constructs del lenguaje para validar el lexer.
    let source = r#"
// ── Clase con atributos ─────────────────────────────
class Cliente {
    let nombre: String;
    let edad:   Int;
    let activo: Bool;
}

// ── Action (función) con tipo de retorno ─────────────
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

    while activo && i < 10 {
        i += 1;
    }

    return msg;
}

// ── Rules Module ────────────────────────────────────
rule MaxLength {
    target Cliente.nombre {
        length <= 128
    }
}

rule EdadValida {
    target Cliente.edad {
        value >= 0 && value <= 150
    }
}

apply MaxLength to Cliente;
apply EdadValida to Cliente;

// ── Expresiones y tipos mixtos ───────────────────────
let pi      = 3.14159;
let radio   = 5;
let area    = pi * radio * radio;
let activo  = true;
let vacio   = null;
let mensaje = "precio: \t$100\n";

// ── Array ────────────────────────────────────────────
let nums = [1, 2, 3, 42];

// ── Acceso a campos y llamada ────────────────────────
let c = new Cliente;
c.nombre = "Ana";
let s = saludar(c.nombre, 3);
"#;

    // ── Ejecutar el lexer ───────────────────────────────────────────────
    println!("═══════════════════════════════════════════════════");
    println!("  ARKEN Lexer — Etapa 1");
    println!("═══════════════════════════════════════════════════\n");

    let mut lexer = Lexer::new(source);

    match lexer.tokenize() {
        Ok(tokens) => {
            // Excluimos el EOF del conteo visual
            let count = tokens.len().saturating_sub(1);
            println!("✓  Tokenización exitosa: {} tokens\n", count);
            println!("{:<4}  {:<26}  {:<14}  {}", "Nº", "Kind", "Lexeme", "Posición");
            println!("{}", "─".repeat(68));

            for (i, tok) in tokens.iter().enumerate() {
                if tok.kind == lexer::TokenKind::Eof { break; }
                println!(
                    "{:<4}  {:<26}  {:<14}  línea {}:{}",
                    i + 1,
                    format!("{}", tok.kind),
                    format!("`{}`", tok.lexeme),
                    tok.span.line,
                    tok.span.col,
                );
            }

            println!("\n✓  Fin del stream — siguiente fase: Parser + AST");
        }

        Err(e) => {
            eprintln!("\n✗  {}", e);
            std::process::exit(1);
        }
    }
}