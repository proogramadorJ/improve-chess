//! Base de aberturas embutida: reconhece a abertura pelos lances.
//!
//! Os dados são a lista de aberturas do Lichess (`assets/openings/*.tsv`, CC0),
//! com código ECO, nome e lances de cada uma. Cada linha é jogada uma vez e a
//! posição final entra em um mapa por hash Zobrist. Para classificar uma
//! partida, procura-se a posição **mais avançada** da partida que está no mapa;
//! como a busca é por posição, transposições (outra ordem de lances) também
//! são reconhecidas.
//!
//! A base é montada na primeira consulta ([`book`]) e fica em memória.

use std::{collections::HashMap, sync::OnceLock};

use shakmaty::{Chess, EnPassantMode, Position, san::San, zobrist::Zobrist64};

use crate::{Game, NodeId, Opening};

const SOURCES: [&str; 5] = [
    include_str!("../../../assets/openings/a.tsv"),
    include_str!("../../../assets/openings/b.tsv"),
    include_str!("../../../assets/openings/c.tsv"),
    include_str!("../../../assets/openings/d.tsv"),
    include_str!("../../../assets/openings/e.tsv"),
];

/// Uma abertura da base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookOpening {
    pub eco: &'static str,
    /// Nome no padrão do Lichess (`Sicilian Defense: Najdorf Variation`).
    pub name: &'static str,
    /// Meios-lances da linha que define a abertura.
    pub ply: u32,
}

impl BookOpening {
    pub fn to_opening(self) -> Opening {
        Opening {
            eco: Some(self.eco.to_owned()),
            name: Some(self.name.to_owned()),
        }
    }
}

/// Base de aberturas indexada por posição.
#[derive(Debug)]
pub struct OpeningBook {
    by_position: HashMap<Zobrist64, BookOpening>,
    /// Maior número de meios-lances de uma linha (a busca para depois dele).
    max_ply: u32,
}

/// Base embutida, montada na primeira chamada.
pub fn book() -> &'static OpeningBook {
    static BOOK: OnceLock<OpeningBook> = OnceLock::new();
    BOOK.get_or_init(|| OpeningBook::parse(&SOURCES))
}

fn hash(pos: &Chess) -> Zobrist64 {
    pos.zobrist_hash(EnPassantMode::Legal)
}

/// Chave estável de uma posição (hash Zobrist de 64 bits, ignora os contadores
/// de lances). Usada para indexar posições, por exemplo na base de partidas.
pub fn position_key(pos: &Chess) -> u64 {
    hash(pos).0
}

impl OpeningBook {
    /// Monta a base a partir de arquivos TSV (`eco<TAB>name<TAB>pgn`, com cabeçalho).
    pub fn parse(sources: &[&'static str]) -> Self {
        let mut by_position = HashMap::new();
        let mut max_ply = 0;
        for source in sources {
            for line in source.lines().skip(1) {
                let mut cols = line.split('\t');
                let (Some(eco), Some(name), Some(pgn)) = (cols.next(), cols.next(), cols.next())
                else {
                    continue;
                };
                // Linhas inválidas são ignoradas; um teste garante que não há nenhuma.
                let Some((pos, ply)) = play_line(pgn) else {
                    continue;
                };
                max_ply = max_ply.max(ply);
                // Se duas linhas chegam à mesma posição, vale a primeira (a do arquivo).
                by_position
                    .entry(hash(&pos))
                    .or_insert(BookOpening { eco, name, ply });
            }
        }
        Self {
            by_position,
            max_ply,
        }
    }

    pub fn len(&self) -> usize {
        self.by_position.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_position.is_empty()
    }

    /// Abertura cuja posição é exatamente `pos`.
    pub fn lookup(&self, pos: &Chess) -> Option<BookOpening> {
        self.by_position.get(&hash(pos)).copied()
    }

    /// Abertura da linha que vai do início até `node`: a da posição mais
    /// avançada dessa linha que está na base. `None` se a partida não começa
    /// na posição inicial ou se nenhuma posição for conhecida.
    pub fn classify(&self, game: &Game, node: NodeId) -> Option<BookOpening> {
        if game.position(NodeId::ROOT) != &Chess::default() {
            return None;
        }
        let mut found = None;
        for id in game.path_to(node) {
            let n = game.node(id);
            if n.ply() > self.max_ply {
                break;
            }
            if let Some(o) = self.lookup(n.position()) {
                found = Some(o);
            }
        }
        found
    }

    /// Abertura da linha principal inteira.
    pub fn classify_game(&self, game: &Game) -> Option<BookOpening> {
        let end = game.mainline().last().copied()?;
        self.classify(game, end)
    }
}

/// Abertura até o lance `node`, para exibir durante a análise.
///
/// Pela base quando a partida começa na posição inicial (vazia antes de uma
/// posição conhecida); senão, pelas tags.
pub fn opening_at(game: &Game, node: NodeId) -> Opening {
    if game.position(NodeId::ROOT) == &Chess::default() {
        book()
            .classify(game, node)
            .map(BookOpening::to_opening)
            .unwrap_or_default()
    } else {
        Opening::from_headers(&game.headers)
    }
}

/// Abertura da partida inteira, para listas: pela base, com as tags como
/// alternativa (partidas a partir de FEN ou sem lances conhecidos).
pub fn game_opening(game: &Game) -> Opening {
    book().classify_game(game).map_or_else(
        || Opening::from_headers(&game.headers),
        BookOpening::to_opening,
    )
}

/// Joga os lances de uma linha (`1. e4 e5 2. Nf3`) a partir da posição inicial.
fn play_line(pgn: &str) -> Option<(Chess, u32)> {
    let mut pos = Chess::default();
    let mut ply = 0;
    for token in pgn.split_whitespace() {
        if token.ends_with('.') {
            continue; // número do lance
        }
        let mv = token.parse::<San>().ok()?.to_move(&pos).ok()?;
        pos.play_unchecked(mv);
        ply += 1;
    }
    (ply > 0).then_some((pos, ply))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(sans: &[&str]) -> (Game, NodeId) {
        let mut g = Game::new();
        let mut node = NodeId::ROOT;
        for s in sans {
            node = g.add_san(node, s).unwrap();
        }
        (g, node)
    }

    #[test]
    fn embedded_book_parses_completely() {
        let total: usize = SOURCES.iter().map(|s| s.lines().count() - 1).sum();
        let b = book();
        // Poucas linhas da base chegam à mesma posição por outra ordem.
        assert!(b.len() > total * 9 / 10, "{} de {total}", b.len());
        for s in SOURCES {
            for line in s.lines().skip(1) {
                let pgn = line.split('\t').nth(2).unwrap();
                assert!(play_line(pgn).is_some(), "linha inválida: {line}");
            }
        }
    }

    #[test]
    fn classifies_by_deepest_known_position() {
        let (g, node) = game(&[
            "e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "a6",
        ]);
        let o = book().classify(&g, node).unwrap();
        assert_eq!(
            (o.eco, o.name),
            ("B90", "Sicilian Defense: Najdorf Variation")
        );

        // Lances fora da base mantêm a última abertura conhecida.
        let (g, node) = game(&[
            "e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "a6", "h4", "h5",
        ]);
        assert_eq!(book().classify(&g, node).unwrap().eco, "B90");

        let (g, node) = game(&["e4", "e5"]);
        assert_eq!(book().classify(&g, node).unwrap().name, "King's Pawn Game");
    }

    #[test]
    fn recognizes_transpositions() {
        // Gambito da Dama Recusado por outra ordem: 1.c4 e6 2.Nc3 d5 3.d4.
        let (g, node) = game(&["c4", "e6", "Nc3", "d5", "d4"]);
        let direct = game(&["d4", "d5", "c4", "e6", "Nc3"]);
        let expected = book().classify(&direct.0, direct.1).unwrap();
        assert_eq!(book().classify(&g, node).unwrap(), expected);
        assert!(
            expected.name.starts_with("Queen's Gambit Declined"),
            "{}",
            expected.name
        );
    }

    #[test]
    fn game_opening_prefers_moves_over_tags() {
        let (mut g, node) = game(&["e4", "e5", "Nf3", "Nf6"]);
        g.headers.set("ECO", "A00");
        g.headers.set("Opening", "Tag errada");
        assert_eq!(game_opening(&g).name.as_deref(), Some("Petrov's Defense"));
        assert_eq!(opening_at(&g, NodeId::ROOT), Opening::default());
        assert_eq!(opening_at(&g, node).eco.as_deref(), Some("C42"));

        let mut fen = Game::from_fen("8/8/8/4k3/8/8/8/4K2R w K - 0 1").unwrap();
        fen.headers.set("ECO", "E00");
        assert_eq!(game_opening(&fen).eco.as_deref(), Some("E00"));
        assert_eq!(opening_at(&fen, NodeId::ROOT).eco.as_deref(), Some("E00"));
    }

    #[test]
    fn games_from_custom_positions_are_not_classified() {
        let g = Game::from_fen("8/8/8/4k3/8/8/8/4K2R w K - 0 1").unwrap();
        assert_eq!(book().classify(&g, NodeId::ROOT), None);
        assert_eq!(book().classify(&Game::new(), NodeId::ROOT), None);
    }
}
