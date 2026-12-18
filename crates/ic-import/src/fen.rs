//! Importação de posições FEN.

use ic_core::Game;

use crate::ImportError;

/// Cria uma partida vazia a partir de uma FEN.
pub fn import_fen(fen: &str) -> Result<Game, ImportError> {
    Ok(Game::from_fen(fen)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_valid_fen() {
        let g =
            import_fen("r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3").unwrap();
        assert!(g.is_empty());
        assert_eq!(g.headers.get("SetUp"), Some("1"));
    }

    #[test]
    fn rejects_invalid_fen() {
        assert!(import_fen("xyz").is_err());
    }
}
