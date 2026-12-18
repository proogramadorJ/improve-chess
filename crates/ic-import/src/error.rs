use thiserror::Error;

/// Erros de importação/exportação.
#[derive(Debug, Error)]
pub enum ImportError {
    #[error("erro de E/S: {0}")]
    Io(#[from] std::io::Error),

    #[error("partida {game}: {source}")]
    Game {
        /// Índice (base 1) da partida dentro do arquivo.
        game: usize,
        #[source]
        source: ic_core::CoreError,
    },

    #[error(transparent)]
    Core(#[from] ic_core::CoreError),

    #[error("nenhuma partida encontrada")]
    Empty,
}
