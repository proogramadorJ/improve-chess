//! Mensagens de `Display` em inglês (convenção Rust); a GUI traduz cada
//! variante para o idioma escolhido (ver `crates/app/src/i18n`).

use thiserror::Error;

/// Erros de importação/exportação.
#[derive(Debug, Error)]
pub enum ImportError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("game {game}: {source}")]
    Game {
        /// Índice (base 1) da partida dentro do arquivo.
        game: usize,
        #[source]
        source: ic_core::CoreError,
    },

    #[error(transparent)]
    Core(#[from] ic_core::CoreError),

    #[error("no games found")]
    Empty,

    #[error("network error: {0}")]
    Network(String),

    #[error("server returned HTTP {0}")]
    Http(u16),

    #[error("user \"{0}\" not found")]
    UserNotFound(String),

    #[error("invalid username \"{0}\"")]
    InvalidUsername(String),

    #[error("too many requests; try again in a minute")]
    RateLimited,

    #[error("unexpected server response: {0}")]
    InvalidResponse(String),

    #[error("cancelled")]
    Cancelled,
}
