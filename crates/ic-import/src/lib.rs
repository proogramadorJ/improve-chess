//! Importação e exportação de partidas.
//!
//! - [`pgn`]: leitura e escrita de arquivos PGN (com variantes, comentários e NAGs).
//! - [`fen`]: criação de uma partida a partir de uma posição FEN.
//! - [`source`]: abstração para fontes remotas (Lichess, Chess.com — planejado).

pub mod error;
pub mod fen;
pub mod pgn;
pub mod source;

pub use error::ImportError;
