// ═══════════════════════════════════════════════════════════════════════════
// ARKEN Compiler — Sistema de tipos
// ═══════════════════════════════════════════════════════════════════════════

/// Todos los tipos posibles en ARKEN.
#[derive(Debug, Clone, PartialEq)]
pub enum ArkenType {
    Int,
    Float,
    Bool,
    Str,
    Null,

    Class(String),

    Array(Box<ArkenType>),

    Action {
        params:  Vec<ArkenType>,
        returns: Box<ArkenType>,
    },

    Void,

    Unknown,
}

impl ArkenType {
    /// Convierte un nombre de tipo escrito en código a ArkenType.
    /// `"Int"` → `ArkenType::Int`, `"Cliente"` → `ArkenType::Class("Cliente")`
    pub fn from_name(name: &str) -> Self {
        match name {
            "Int"    => ArkenType::Int,
            "Float"  => ArkenType::Float,
            "Bool"   => ArkenType::Bool,
            "String" => ArkenType::Str,
            "Null"   => ArkenType::Null,
            "Void"   => ArkenType::Void,
            other    => ArkenType::Class(other.to_string()),
        }
    }
    
    pub fn is_compatible_with(&self, other: &ArkenType) -> bool {
        if self == other { return true; }
        if matches!(self, ArkenType::Null) {
            return matches!(other, ArkenType::Class(_) | ArkenType::Array(_));
        }
        if self == &ArkenType::Int && other == &ArkenType::Float { return true; }
        false
    }

    pub fn supports_add(&self) -> bool {
        matches!(self, ArkenType::Int | ArkenType::Float | ArkenType::Str)
    }

    pub fn supports_arithmetic(&self) -> bool {
        matches!(self, ArkenType::Int | ArkenType::Float)
    }

    pub fn supports_comparison(&self) -> bool {
        matches!(self, ArkenType::Int | ArkenType::Float | ArkenType::Str)
    }
}

impl std::fmt::Display for ArkenType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArkenType::Int           => write!(f, "Int"),
            ArkenType::Float         => write!(f, "Float"),
            ArkenType::Bool          => write!(f, "Bool"),
            ArkenType::Str           => write!(f, "String"),
            ArkenType::Null          => write!(f, "Null"),
            ArkenType::Void          => write!(f, "Void"),
            ArkenType::Unknown       => write!(f, "?"),
            ArkenType::Class(name)   => write!(f, "{}", name),
            ArkenType::Array(inner)  => write!(f, "[{}]", inner),
            ArkenType::Action { params, returns } => {
                let ps: Vec<_> = params.iter().map(|p| p.to_string()).collect();
                write!(f, "action({}) -> {}", ps.join(", "), returns)
            }
        }
    }
}