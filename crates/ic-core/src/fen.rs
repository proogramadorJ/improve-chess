//! Utilitários para converter entre FEN e posições.

use shakmaty::{CastlingMode, Chess, EnPassantMode, fen::Fen};

use crate::CoreError;

/// FEN da posição inicial padrão.
pub const STARTING_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Converte uma string FEN em uma posição validada.
///
/// Aceita roque no formato Chess960 (Shredder-FEN/X-FEN) além do padrão.
pub fn parse_fen(fen: &str) -> Result<Chess, CoreError> {
    let parsed: Fen = fen
        .trim()
        .parse()
        .map_err(|e: shakmaty::fen::ParseFenError| CoreError::InvalidFen(e.to_string()))?;
    parsed
        .into_position(CastlingMode::Chess960)
        .map_err(|e| CoreError::IllegalPosition(e.to_string()))
}

/// Serializa uma posição em FEN.
pub fn to_fen(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_starting_position() {
        let pos = parse_fen(STARTING_FEN).unwrap();
        assert_eq!(pos, Chess::default());
        assert_eq!(to_fen(&pos), STARTING_FEN);
    }

    #[test]
    fn rejects_garbage() {
        assert!(matches!(
            parse_fen("not a fen"),
            Err(CoreError::InvalidFen(_))
        ));
    }

    #[test]
    fn rejects_illegal_position() {
        // Dois reis brancos.
        let err = parse_fen("KK6/8/8/8/8/8/8/7k w - - 0 1").unwrap_err();
        assert!(matches!(err, CoreError::IllegalPosition(_)));
    }
}
