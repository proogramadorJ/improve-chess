//! Mensagens de `Display` em inglês (convenção Rust); a GUI traduz cada
//! variante para o idioma escolhido (ver `crates/app/src/i18n`).

use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("could not start engine at {path}: {source}", path = path.display())]
    Spawn {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("engine communication failed: {0}")]
    Io(#[from] std::io::Error),

    #[error("engine did not answer the UCI handshake within {0:?}")]
    HandshakeTimeout(std::time::Duration),

    #[error("engine terminated unexpectedly")]
    Terminated,

    #[error("Stockfish executable not found")]
    NotFound,
}
