// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — módulo lexer
// ═══════════════════════════════════════════════════════════════════════════

pub mod token;
pub mod lexer;

// Re-exportamos lo que el resto del compilador va a necesitar
pub use lexer::{Lexer, LexError};
pub use token::{Span, Token, TokenKind};