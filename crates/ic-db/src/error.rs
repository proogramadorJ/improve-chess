//! Mensagens de `Display` em inglês; a GUI traduz cada variante.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("could not create the database folder: {0}")]
    Io(#[from] std::io::Error),

    #[error("game {0} not found in the database")]
    NotFound(i64),

    #[error("stored game {id} is invalid: {reason}")]
    Corrupt { id: i64, reason: String },

    #[error("database was created by a newer version of the app (schema {0})")]
    TooNew(i64),
}
