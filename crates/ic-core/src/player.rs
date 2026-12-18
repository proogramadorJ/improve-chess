//! Perfil do usuário: suas contas e nomes, para reconhecer as próprias partidas.
//!
//! Uma partida é "do usuário" quando um dos jogadores (`White`/`Black`) é uma
//! das contas dele na plataforma de origem (tag `Site`) ou, em partidas de
//! outras fontes (OTB, bases PGN), um dos nomes cadastrados.

use serde::{Deserialize, Serialize};
use shakmaty::Color;

use crate::Headers;

/// Plataforma de origem de uma partida, deduzida da tag `Site`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    ChessCom,
    Lichess,
    /// Qualquer outra origem (torneio presencial, base PGN...).
    Other,
}

impl Platform {
    pub fn of(headers: &Headers) -> Self {
        let site = headers.get("Site").unwrap_or("").to_ascii_lowercase();
        if site.contains("chess.com") {
            Self::ChessCom
        } else if site.contains("lichess.org") {
            Self::Lichess
        } else {
            Self::Other
        }
    }
}

/// Resultado de uma partida do ponto de vista do usuário.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

/// Contas e nomes do usuário.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerProfile {
    /// Usuários no Chess.com.
    pub chess_com: Vec<String>,
    /// Usuários no Lichess.
    pub lichess: Vec<String>,
    /// Nomes como aparecem em arquivos PGN (ex.: `Silva, Pedro`).
    pub names: Vec<String>,
}

impl PlayerProfile {
    pub fn is_empty(&self) -> bool {
        self.chess_com.is_empty() && self.lichess.is_empty() && self.names.is_empty()
    }

    /// Cor com que o usuário jogou, se a partida for dele.
    ///
    /// Se os dois jogadores combinarem (ex.: partida contra si mesmo), retorna
    /// `None`, pois não há um lado do usuário.
    pub fn side(&self, headers: &Headers) -> Option<Color> {
        let white = self.matches(headers, headers.white());
        let black = self.matches(headers, headers.black());
        match (white, black) {
            (true, false) => Some(Color::White),
            (false, true) => Some(Color::Black),
            _ => None,
        }
    }

    /// Resultado da partida para o usuário (`None` se não for dele ou sem resultado).
    pub fn outcome(&self, headers: &Headers) -> Option<Outcome> {
        let side = self.side(headers)?;
        match (headers.result(), side) {
            ("1/2-1/2", _) => Some(Outcome::Draw),
            ("1-0", Color::White) | ("0-1", Color::Black) => Some(Outcome::Win),
            ("1-0", Color::Black) | ("0-1", Color::White) => Some(Outcome::Loss),
            _ => None,
        }
    }

    /// `true` se `player` é o usuário, considerando a origem da partida.
    pub fn matches(&self, headers: &Headers, player: &str) -> bool {
        let username = |list: &[String]| {
            list.iter()
                .any(|u| u.trim().eq_ignore_ascii_case(player.trim()))
        };
        match Platform::of(headers) {
            // Em plataformas, o nome é o usuário: só as contas daquela plataforma.
            Platform::ChessCom => username(&self.chess_com),
            Platform::Lichess => username(&self.lichess),
            // Bases PGN podem ter partidas online sem `Site`: aceita tudo.
            Platform::Other => {
                let key = name_key(player);
                (!key.is_empty() && self.names.iter().any(|n| name_key(n) == key))
                    || username(&self.chess_com)
                    || username(&self.lichess)
            }
        }
    }
}

/// Chave de comparação de nomes: palavras em minúsculas, sem pontuação e em
/// ordem alfabética — assim `Silva, Pedro` e `Pedro Silva` são o mesmo nome.
fn name_key(name: &str) -> Vec<String> {
    let mut words: Vec<String> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.sort_unstable();
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(site: &str, white: &str, black: &str, result: &str) -> Headers {
        let mut h = Headers::default();
        h.set("Site", site);
        h.set("White", white);
        h.set("Black", black);
        h.set("Result", result);
        h
    }

    fn profile() -> PlayerProfile {
        PlayerProfile {
            chess_com: vec!["PedroXadrez".into()],
            lichess: vec!["pedro_li".into()],
            names: vec!["Silva, Pedro".into()],
        }
    }

    #[test]
    fn chess_com_games_match_only_chess_com_accounts() {
        let p = profile();
        let h = headers("Chess.com", "pedroxadrez", "Rival", "0-1");
        assert_eq!(p.side(&h), Some(Color::White));
        assert_eq!(p.outcome(&h), Some(Outcome::Loss));
        // Conta do Lichess não vale para partida do Chess.com.
        let h = headers("Chess.com", "Rival", "pedro_li", "0-1");
        assert_eq!(p.side(&h), None);
    }

    #[test]
    fn lichess_site_is_detected_from_url() {
        let p = profile();
        let h = headers("https://lichess.org/abcd1234", "x", "Pedro_Li", "0-1");
        assert_eq!(p.side(&h), Some(Color::Black));
        assert_eq!(p.outcome(&h), Some(Outcome::Win));
    }

    #[test]
    fn pgn_names_ignore_order_case_and_punctuation() {
        let p = profile();
        let h = headers("Berlin", "pedro silva", "Anderssen, Adolf", "1/2-1/2");
        assert_eq!(p.side(&h), Some(Color::White));
        assert_eq!(p.outcome(&h), Some(Outcome::Draw));
        let h = headers("Berlin", "Silva, Pedro Henrique", "x", "1-0");
        assert_eq!(p.side(&h), None, "nome diferente não combina");
    }

    #[test]
    fn unknown_result_and_empty_profile() {
        let h = headers("?", "PedroXadrez", "x", "*");
        assert_eq!(profile().side(&h), Some(Color::White));
        assert_eq!(profile().outcome(&h), None);
        assert_eq!(PlayerProfile::default().side(&h), None);
    }
}
