//! Mensagens de `Display` em inglês (convenção Rust); a GUI traduz cada
//! variante para o idioma escolhido (ver `crates/app/src/i18n`).

use thiserror::Error;

/// Erros do modelo de domínio.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid FEN: {0}")]
    InvalidFen(String),

    #[error("illegal position: {0}")]
    IllegalPosition(String),

    #[error("illegal move '{mv}' in position {fen}")]
    IllegalMove { mv: String, fen: String },

    #[error("unknown node in move tree: {0:?}")]
    UnknownNode(crate::NodeId),
}
