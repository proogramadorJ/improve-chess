//! Árvore de aberturas: os lances jogados numa posição nas partidas da base.

use std::collections::HashMap;

use ic_core::opening_book::position_key;
use shakmaty::{Chess, Color};

use crate::{DbError, GameStore};

/// Um lance da árvore, com os resultados do ponto de vista escolhido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeMove {
    /// Lance em UCI (`e2e4`; roque como `e1g1`).
    pub uci: String,
    pub games: u32,
    /// Vitórias, empates e derrotas de quem está na perspectiva da partida
    /// (ver [`GameStore::opening_tree`]).
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    /// Data (tag `Date`) da partida mais recente com este lance.
    pub last_date: String,
}

impl TreeMove {
    /// Pontuação de 0 a 1 (vitória = 1, empate = ½), se houver resultados.
    pub fn score(&self) -> Option<f32> {
        let decided = self.wins + self.draws + self.losses;
        #[expect(clippy::cast_precision_loss, reason = "contagens pequenas")]
        (decided > 0).then(|| (self.wins as f32 + self.draws as f32 / 2.0) / decided as f32)
    }
}

impl GameStore {
    /// Lances jogados a partir de `pos`, do mais jogado para o menos jogado.
    ///
    /// `perspective(id)` diz de que lado contar os resultados de cada partida
    /// (ex.: sempre as brancas, ou o lado do usuário); `None` deixa a partida
    /// de fora (filtro). Só cobre os primeiros [`crate::INDEXED_PLIES`]
    /// meios-lances da linha principal de cada partida.
    pub fn opening_tree(
        &self,
        pos: &Chess,
        perspective: impl Fn(i64) -> Option<Color>,
    ) -> Result<Vec<TreeMove>, DbError> {
        // A chave é guardada como i64 (bits do u64).
        let key = position_key(pos).cast_signed();
        let mut stmt = self.conn.prepare_cached(
            "SELECT p.next_mv, p.game_id, g.result, g.date
             FROM positions p JOIN games g ON g.id = p.game_id
             WHERE p.key = ?1 AND p.next_mv IS NOT NULL",
        )?;
        let mut moves: HashMap<String, TreeMove> = HashMap::new();
        let mut rows = stmt.query([key])?;
        while let Some(row) = rows.next()? {
            let Some(side) = perspective(row.get(1)?) else {
                continue;
            };
            let uci: String = row.get(0)?;
            let result: String = row.get(2)?;
            let date: String = row.get(3)?;
            let entry = moves.entry(uci.clone()).or_insert_with(|| TreeMove {
                uci,
                games: 0,
                wins: 0,
                draws: 0,
                losses: 0,
                last_date: String::new(),
            });
            entry.games += 1;
            match (result.as_str(), side) {
                ("1-0", Color::White) | ("0-1", Color::Black) => entry.wins += 1,
                ("0-1", Color::White) | ("1-0", Color::Black) => entry.losses += 1,
                ("1/2-1/2", _) => entry.draws += 1,
                _ => {}
            }
            if date > entry.last_date {
                entry.last_date = date;
            }
        }
        let mut list: Vec<TreeMove> = moves.into_values().collect();
        list.sort_by(|a, b| b.games.cmp(&a.games).then_with(|| a.uci.cmp(&b.uci)));
        Ok(list)
    }
}

impl GameStore {
    /// Ids das partidas que passam por `pos` (nos meios-lances indexados),
    /// e, com `next`, que jogaram esse lance (UCI) ali.
    pub fn games_at(&self, pos: &Chess, next: Option<&str>) -> Result<Vec<i64>, DbError> {
        let key = position_key(pos).cast_signed();
        let mut stmt = self.conn.prepare_cached(
            "SELECT DISTINCT game_id FROM positions
             WHERE key = ?1 AND (?2 IS NULL OR next_mv = ?2)
             ORDER BY game_id",
        )?;
        let ids = stmt.query_map(rusqlite::params![key, next], |r| r.get(0))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use ic_core::{Game, NodeId};
    use shakmaty::Position;

    use super::*;
    use crate::Source;

    fn game(white: &str, result: &str, date: &str, sans: &[&str]) -> Game {
        let mut g = Game::new();
        g.headers.set("White", white);
        g.headers.set("Black", "Rival");
        g.headers.set("Result", result);
        g.headers.set("Date", date);
        let mut node = NodeId::ROOT;
        for s in sans {
            node = g.add_san(node, s).unwrap();
        }
        g
    }

    fn db() -> (GameStore, Vec<i64>) {
        let mut db = GameStore::open_in_memory().unwrap();
        let out = db
            .insert_games(
                &[
                    game("A", "1-0", "2025.01.01", &["e4", "e5", "Nf3"]),
                    game("B", "0-1", "2025.03.01", &["e4", "c5"]),
                    game("C", "1/2-1/2", "2025.02.01", &["d4", "d5"]),
                    // Transposição: 1.Nf3 d5 2.d4 chega à mesma posição de 1.d4 d5 2.Nf3.
                    game("D", "1-0", "2025.01.05", &["Nf3", "d5", "d4", "Nf6"]),
                    game("E", "0-1", "2025.01.06", &["d4", "d5", "Nf3", "e6"]),
                ],
                Source::Pgn,
            )
            .unwrap();
        (db, out.ids)
    }

    #[test]
    fn counts_moves_and_results_for_white() {
        let (db, _) = db();
        let tree = db
            .opening_tree(&Chess::default(), |_| Some(Color::White))
            .unwrap();
        assert_eq!(tree[0].uci, "d2d4");
        assert_eq!(
            (tree[0].games, tree[0].wins, tree[0].draws, tree[0].losses),
            (2, 0, 1, 1)
        );
        let e4 = &tree[1];
        assert_eq!(
            (e4.uci.as_str(), e4.games, e4.wins, e4.losses),
            ("e2e4", 2, 1, 1)
        );
        assert_eq!(e4.last_date, "2025.03.01");
        assert_eq!(e4.score(), Some(0.5));
        assert_eq!(tree[2].uci, "g1f3");
    }

    #[test]
    fn perspective_filters_and_flips_results() {
        let (db, ids) = db();
        // Só a partida B, vista das pretas: 0-1 é vitória.
        let tree = db
            .opening_tree(&Chess::default(), |id| {
                (id == ids[1]).then_some(Color::Black)
            })
            .unwrap();
        assert_eq!(tree.len(), 1);
        assert_eq!((tree[0].wins, tree[0].losses), (1, 0));
    }

    #[test]
    fn games_at_a_position_and_after_a_move() {
        let (db, ids) = db();
        let start = Chess::default();
        assert_eq!(db.games_at(&start, None).unwrap(), ids);
        assert_eq!(db.games_at(&start, Some("e2e4")).unwrap(), [ids[0], ids[1]]);
        assert_eq!(
            db.games_at(&start, Some("h2h4")).unwrap(),
            Vec::<i64>::new()
        );
        // Posição final de uma partida (sem lance seguinte) também conta.
        let mut pos = Chess::default();
        for san in ["e4", "c5"] {
            let mv = san
                .parse::<shakmaty::san::San>()
                .unwrap()
                .to_move(&pos)
                .unwrap();
            pos.play_unchecked(mv);
        }
        assert_eq!(db.games_at(&pos, None).unwrap(), [ids[1]]);
    }

    #[test]
    fn transpositions_meet_in_the_same_position() {
        let (db, _) = db();
        let mut pos = Chess::default();
        for san in ["d4", "d5", "Nf3"] {
            let mv = san
                .parse::<shakmaty::san::San>()
                .unwrap()
                .to_move(&pos)
                .unwrap();
            pos.play_unchecked(mv);
        }
        let tree = db.opening_tree(&pos, |_| Some(Color::White)).unwrap();
        let ucis: Vec<&str> = tree.iter().map(|m| m.uci.as_str()).collect();
        assert_eq!(ucis, ["e7e6", "g8f6"]);
    }
}
