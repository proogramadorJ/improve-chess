//! Numeric Annotation Glyphs (NAGs) — `!`, `?`, `+-`, etc.

use serde::{Deserialize, Serialize};

/// Um NAG do padrão PGN (`$1`, `$2`, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Nag(pub u8);

impl Nag {
    pub const GOOD_MOVE: Nag = Nag(1);
    pub const MISTAKE: Nag = Nag(2);
    pub const BRILLIANT_MOVE: Nag = Nag(3);
    pub const BLUNDER: Nag = Nag(4);
    pub const SPECULATIVE_MOVE: Nag = Nag(5);
    pub const DUBIOUS_MOVE: Nag = Nag(6);
    pub const ONLY_MOVE: Nag = Nag(7);
    pub const DRAWISH: Nag = Nag(10);
    pub const UNCLEAR: Nag = Nag(13);
    pub const WHITE_SLIGHT_ADVANTAGE: Nag = Nag(14);
    pub const BLACK_SLIGHT_ADVANTAGE: Nag = Nag(15);
    pub const WHITE_MODERATE_ADVANTAGE: Nag = Nag(16);
    pub const BLACK_MODERATE_ADVANTAGE: Nag = Nag(17);
    pub const WHITE_DECISIVE_ADVANTAGE: Nag = Nag(18);
    pub const BLACK_DECISIVE_ADVANTAGE: Nag = Nag(19);
    pub const ZUGZWANG: Nag = Nag(22);
    pub const INITIATIVE: Nag = Nag(36);
    pub const ATTACK: Nag = Nag(40);
    pub const COUNTERPLAY: Nag = Nag(132);
    pub const WITH_IDEA: Nag = Nag(140);
    pub const NOVELTY: Nag = Nag(146);

    /// NAGs de avaliação do lance (`!`, `?`, ...). Um lance tem no máximo um destes.
    pub fn is_move_assessment(self) -> bool {
        (1..=9).contains(&self.0)
    }

    /// NAGs de avaliação da posição (`=`, `+-`, ...). Um lance tem no máximo um destes.
    pub fn is_position_assessment(self) -> bool {
        (10..=21).contains(&self.0)
    }

    /// Símbolo curto para exibição (`!?`, `±`, ...). `None` se não houver símbolo conhecido.
    pub fn symbol(self) -> Option<&'static str> {
        Some(match self.0 {
            1 => "!",
            2 => "?",
            3 => "!!",
            4 => "??",
            5 => "!?",
            6 => "?!",
            7 => "□",
            10 => "=",
            13 => "∞",
            14 => "+/=",
            15 => "=/+",
            16 => "±",
            17 => "∓",
            18 => "+-",
            19 => "-+",
            22 | 23 => "⨀",
            32 | 33 => "⟳",
            36 | 37 => "→",
            40 | 41 => "↑",
            132 | 133 => "⇆",
            140 => "∆",
            146 => "N",
            _ => return None,
        })
    }

    /// Representação para exibir na notação: símbolo ou `$n`.
    pub fn display(self) -> String {
        self.symbol()
            .map_or_else(|| format!("${}", self.0), str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories() {
        assert!(Nag::BLUNDER.is_move_assessment());
        assert!(!Nag::BLUNDER.is_position_assessment());
        assert!(Nag::WHITE_DECISIVE_ADVANTAGE.is_position_assessment());
    }

    #[test]
    fn display() {
        assert_eq!(Nag::SPECULATIVE_MOVE.display(), "!?");
        assert_eq!(Nag(250).display(), "$250");
    }
}
