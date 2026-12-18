//! Leitura e escrita de PGN.

mod reader;
mod writer;

pub use reader::{ParsedGames, read_pgn, read_pgn_str};
pub use writer::write_pgn;
