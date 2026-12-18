//! Importação e exportação de partidas.
//!
//! - [`pgn`]: leitura e escrita de arquivos PGN (com variantes, comentários e NAGs).
//! - [`fen`]: criação de uma partida a partir de uma posição FEN.
//! - [`source`]: abstração para fontes online; [`chesscom`]: API do Chess.com.
//! - [`http`]: cliente HTTP (trait, para testar sem rede).

pub mod chesscom;
pub mod error;
pub mod fen;
pub mod http;
pub mod pgn;
pub mod source;

pub use error::ImportError;
