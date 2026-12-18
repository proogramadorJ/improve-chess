use thiserror::Error;

/// Erros do modelo de domínio.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("FEN inválida: {0}")]
    InvalidFen(String),

    #[error("posição ilegal: {0}")]
    IllegalPosition(String),

    #[error("lance ilegal '{mv}' na posição {fen}")]
    IllegalMove { mv: String, fen: String },

    #[error("nó inexistente na árvore de lances: {0:?}")]
    UnknownNode(crate::NodeId),
}
