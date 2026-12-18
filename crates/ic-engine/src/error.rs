use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("não foi possível iniciar a engine em {path}: {source}")]
    Spawn {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("falha de comunicação com a engine: {0}")]
    Io(#[from] std::io::Error),

    #[error("a engine não respondeu ao handshake UCI em {0:?}")]
    HandshakeTimeout(std::time::Duration),

    #[error("a engine encerrou inesperadamente")]
    Terminated,

    #[error("executável do Stockfish não encontrado")]
    NotFound,
}
