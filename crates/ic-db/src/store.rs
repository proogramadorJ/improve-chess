//! Acesso à base: inserir, atualizar, carregar e listar partidas.

use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ic_core::{
    Game, Headers, NodeId, Opening,
    opening_book::{game_opening, position_key},
};
use ic_import::pgn::{read_pgn_str, write_pgn};
use rusqlite::{Connection, OptionalExtension, params};
use shakmaty::Chess;

use crate::{DbError, INDEXED_PLIES, schema};

/// De onde a partida veio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Arquivo PGN ou texto colado.
    Pgn,
    ChessCom,
    Lichess,
    /// Criada no próprio app (análise livre).
    Manual,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pgn => "pgn",
            Self::ChessCom => "chess.com",
            Self::Lichess => "lichess",
            Self::Manual => "manual",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "chess.com" => Self::ChessCom,
            "lichess" => Self::Lichess,
            "manual" => Self::Manual,
            _ => Self::Pgn,
        }
    }
}

/// Dados de uma partida para listas (sem os lances).
#[derive(Debug, Clone)]
pub struct GameSummary {
    pub id: i64,
    pub source: Source,
    pub headers: Headers,
    pub opening: Opening,
    /// Meios-lances da linha principal.
    pub plies: u32,
}

/// Resultado de uma inserção em lote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InsertOutcome {
    /// Id de cada partida recebida, na mesma ordem (novas ou já existentes).
    pub ids: Vec<i64>,
    pub added: usize,
    /// Partidas que já estavam na base (não foram alteradas).
    pub existing: usize,
}

/// Estatística de um lance em uma posição (árvore de aberturas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveStat {
    /// Lance em UCI (`e2e4`).
    pub uci: String,
    pub games: u32,
    pub white_wins: u32,
    pub draws: u32,
    pub black_wins: u32,
}

/// Conexão com a base de partidas.
#[derive(Debug)]
pub struct GameStore {
    conn: Connection,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// FNV-1a de 64 bits: estável entre versões do Rust (o `DefaultHasher` não é).
fn fnv1a(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Chave que identifica a partida, para evitar duplicatas.
///
/// Partidas do Chess.com (tag `Link`) e do Lichess (`Site` com a URL) usam o
/// link; as demais, um hash de jogadores, data, resultado, posição inicial e lances.
pub fn game_key(game: &Game) -> String {
    let h = &game.headers;
    if let Some(link) = h.get("Link").filter(|l| l.contains("chess.com/")) {
        return format!("chess.com:{}", link.trim());
    }
    if let Some(site) = h.get("Site").filter(|s| s.contains("lichess.org/")) {
        return format!("lichess:{}", site.trim());
    }
    let moves: Vec<String> = game
        .mainline()
        .iter()
        .filter_map(|&id| game.node(id).uci().map(|m| m.to_string()))
        .collect();
    let text = format!(
        "{}|{}|{}|{}|{}|{}",
        h.white(),
        h.black(),
        h.get("Date").unwrap_or(""),
        h.result(),
        ic_core::fen::to_fen(game.position(NodeId::ROOT)),
        moves.join(" ")
    );
    format!("pgn:{:016x}", fnv1a(&text))
}

/// Chave de ordenação (data e hora de início; em UTC quando disponível).
fn sort_key(h: &Headers) -> String {
    let date = h.get("UTCDate").or_else(|| h.get("Date")).unwrap_or("");
    let time = h
        .get("UTCTime")
        .or_else(|| h.get("StartTime"))
        .unwrap_or("");
    format!("{date} {time}")
}

impl GameStore {
    /// Abre (ou cria) a base em `path`, aplicando as migrações pendentes.
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        // WAL: a thread de importação grava enquanto a GUI lê.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(conn)
    }

    /// Base temporária em memória (testes).
    pub fn open_in_memory() -> Result<Self, DbError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self, DbError> {
        conn.busy_timeout(Duration::from_secs(10))?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        schema::migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn count(&self) -> Result<usize, DbError> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))?;
        Ok(usize::try_from(n).unwrap_or(0))
    }

    /// Insere partidas, ignorando as que já existem (mesma [`game_key`]).
    pub fn insert_games(
        &mut self,
        games: &[Game],
        source: Source,
    ) -> Result<InsertOutcome, DbError> {
        let tx = self.conn.transaction()?;
        let mut out = InsertOutcome::default();
        for game in games {
            let key = game_key(game);
            let existing: Option<i64> = tx
                .query_row("SELECT id FROM games WHERE external_id = ?1", [&key], |r| {
                    r.get(0)
                })
                .optional()?;
            if let Some(id) = existing {
                out.ids.push(id);
                out.existing += 1;
                continue;
            }
            let row = Row::new(game);
            tx.execute(
                "INSERT INTO games (external_id, source, white, black, result, date, sort_key,
                     event, site, eco, opening, plies, headers, pgn, added_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?15)",
                params![
                    key,
                    source.as_str(),
                    row.white,
                    row.black,
                    row.result,
                    row.date,
                    row.sort_key,
                    row.event,
                    row.site,
                    row.opening.eco,
                    row.opening.name,
                    row.plies,
                    row.headers,
                    row.pgn,
                    now()
                ],
            )?;
            let id = tx.last_insert_rowid();
            index_positions(&tx, id, game)?;
            out.ids.push(id);
            out.added += 1;
        }
        tx.commit()?;
        Ok(out)
    }

    /// Grava as alterações de uma partida já existente.
    pub fn update_game(&mut self, id: i64, game: &Game) -> Result<(), DbError> {
        let tx = self.conn.transaction()?;
        let row = Row::new(game);
        let changed = tx.execute(
            "UPDATE games SET white = ?2, black = ?3, result = ?4, date = ?5, sort_key = ?6,
                 event = ?7, site = ?8, eco = ?9, opening = ?10, plies = ?11, headers = ?12,
                 pgn = ?13, updated_at = ?14
             WHERE id = ?1",
            params![
                id,
                row.white,
                row.black,
                row.result,
                row.date,
                row.sort_key,
                row.event,
                row.site,
                row.opening.eco,
                row.opening.name,
                row.plies,
                row.headers,
                row.pgn,
                now()
            ],
        )?;
        if changed == 0 {
            return Err(DbError::NotFound(id));
        }
        tx.execute("DELETE FROM positions WHERE game_id = ?1", [id])?;
        index_positions(&tx, id, game)?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_game(&mut self, id: i64) -> Result<(), DbError> {
        match self.conn.execute("DELETE FROM games WHERE id = ?1", [id])? {
            0 => Err(DbError::NotFound(id)),
            _ => Ok(()),
        }
    }

    /// Carrega a partida completa (lances, variantes, comentários).
    pub fn load_game(&self, id: i64) -> Result<Game, DbError> {
        let pgn: String = self
            .conn
            .query_row("SELECT pgn FROM games WHERE id = ?1", [id], |r| r.get(0))
            .optional()?
            .ok_or(DbError::NotFound(id))?;
        let corrupt = |reason: String| DbError::Corrupt { id, reason };
        let mut parsed = read_pgn_str(&pgn).map_err(|e| corrupt(e.to_string()))?;
        if parsed.games.is_empty() {
            return Err(corrupt(
                parsed
                    .errors
                    .first()
                    .map_or_else(|| "no game".to_owned(), ToString::to_string),
            ));
        }
        Ok(parsed.games.swap_remove(0))
    }

    /// Todas as partidas, da mais recente para a mais antiga.
    pub fn summaries(&self) -> Result<Vec<GameSummary>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, source, headers, eco, opening, plies FROM games
             ORDER BY sort_key DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, u32>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, source, headers, eco, name, plies) = row?;
            let headers: Headers =
                serde_json::from_str(&headers).map_err(|e| DbError::Corrupt {
                    id,
                    reason: e.to_string(),
                })?;
            out.push(GameSummary {
                id,
                source: Source::parse(&source),
                headers,
                opening: Opening { eco, name },
                plies,
            });
        }
        Ok(out)
    }

    /// Marca da última importação (ex.: último mês baixado do Chess.com).
    pub fn import_mark(&self, source: Source, username: &str) -> Result<Option<String>, DbError> {
        Ok(self
            .conn
            .query_row(
                "SELECT mark FROM import_marks WHERE source = ?1 AND username = ?2",
                params![source.as_str(), username.trim()],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn set_import_mark(
        &mut self,
        source: Source,
        username: &str,
        mark: &str,
    ) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO import_marks (source, username, mark) VALUES (?1, ?2, ?3)
             ON CONFLICT (source, username) DO UPDATE SET mark = excluded.mark",
            params![source.as_str(), username.trim(), mark],
        )?;
        Ok(())
    }

    /// Lances jogados a partir de `pos` nas partidas da base, do mais jogado
    /// para o menos jogado, com os resultados.
    pub fn position_stats(&self, pos: &Chess) -> Result<Vec<MoveStat>, DbError> {
        // A chave é guardada como i64 (bits do u64).
        let key = position_key(pos).cast_signed();
        let mut stmt = self.conn.prepare(
            "SELECT p.next_mv, COUNT(*),
                    SUM(g.result = '1-0'), SUM(g.result = '1/2-1/2'), SUM(g.result = '0-1')
             FROM positions p JOIN games g ON g.id = p.game_id
             WHERE p.key = ?1 AND p.next_mv IS NOT NULL
             GROUP BY p.next_mv
             ORDER BY COUNT(*) DESC, p.next_mv",
        )?;
        let rows = stmt.query_map([key], |r| {
            Ok(MoveStat {
                uci: r.get(0)?,
                games: r.get(1)?,
                white_wins: r.get(2)?,
                draws: r.get(3)?,
                black_wins: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

/// Colunas derivadas de uma partida.
struct Row {
    white: String,
    black: String,
    result: String,
    date: String,
    sort_key: String,
    event: String,
    site: String,
    opening: Opening,
    plies: u32,
    headers: String,
    pgn: String,
}

impl Row {
    fn new(game: &Game) -> Self {
        let h = &game.headers;
        Self {
            white: h.white().to_owned(),
            black: h.black().to_owned(),
            result: h.result().to_owned(),
            date: h.get("Date").unwrap_or("").to_owned(),
            sort_key: sort_key(h),
            event: h.event().to_owned(),
            site: h.get("Site").unwrap_or("").to_owned(),
            opening: game_opening(game),
            plies: u32::try_from(game.mainline().len()).unwrap_or(u32::MAX),
            // `Headers` é uma lista de pares de texto: a serialização não falha.
            headers: serde_json::to_string(h).unwrap_or_default(),
            pgn: write_pgn(game),
        }
    }
}

/// Indexa as posições da linha principal (antes de cada lance) e o lance jogado.
fn index_positions(tx: &rusqlite::Transaction<'_>, id: i64, game: &Game) -> Result<(), DbError> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO positions (game_id, ply, key, next_mv) VALUES (?1, ?2, ?3, ?4)",
    )?;
    let mut node = NodeId::ROOT;
    let mainline = game.mainline();
    for ply in 0..=INDEXED_PLIES {
        let next = mainline.get(ply as usize);
        let key = position_key(game.position(node)).cast_signed();
        let mv = next
            .and_then(|&n| game.node(n).uci())
            .map(|m| m.to_string());
        stmt.execute(params![id, ply, key, mv])?;
        match next {
            Some(&n) => node = n,
            None => break,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(white: &str, result: &str, sans: &[&str]) -> Game {
        let mut g = Game::new();
        g.headers.set("White", white);
        g.headers.set("Black", "Rival");
        g.headers.set("Result", result);
        g.headers.set("Date", "2025.01.02");
        let mut node = NodeId::ROOT;
        for s in sans {
            node = g.add_san(node, s).unwrap();
        }
        g
    }

    #[test]
    fn insert_skips_duplicates_and_lists_newest_first() {
        let mut db = GameStore::open_in_memory().unwrap();
        let a = game("A", "1-0", &["e4", "e5"]);
        let mut b = game("B", "0-1", &["d4", "d5"]);
        b.headers.set("Date", "2025.03.01");
        let out = db.insert_games(&[a.clone(), b], Source::Pgn).unwrap();
        assert_eq!((out.added, out.existing), (2, 0));

        let again = db.insert_games(&[a], Source::Pgn).unwrap();
        assert_eq!((again.added, again.existing), (0, 1));
        assert_eq!(again.ids[0], out.ids[0]);
        assert_eq!(db.count().unwrap(), 2);

        let list = db.summaries().unwrap();
        let whites: Vec<_> = list.iter().map(|s| s.headers.white()).collect();
        assert_eq!(whites, ["B", "A"]);
        assert_eq!(list[1].opening.name.as_deref(), Some("King's Pawn Game"));
        assert_eq!(list[1].plies, 2);
    }

    #[test]
    fn chess_com_games_are_identified_by_link() {
        let mut g1 = game("A", "1-0", &["e4"]);
        g1.headers.set("Link", "https://www.chess.com/game/live/1");
        let mut g2 = g1.clone();
        g2.headers.set("Event", "outro nome");
        assert_eq!(game_key(&g1), game_key(&g2));
        assert!(game_key(&g1).starts_with("chess.com:"));
        assert_ne!(
            game_key(&game("A", "1-0", &["e4"])),
            game_key(&game("A", "1-0", &["d4"]))
        );
    }

    #[test]
    fn update_and_load_keep_variations_and_comments() {
        let mut db = GameStore::open_in_memory().unwrap();
        let mut g = game("A", "*", &["e4", "e5", "Nf3"]);
        let id = db
            .insert_games(std::slice::from_ref(&g), Source::Manual)
            .unwrap()
            .ids[0];

        let e4 = g.mainline()[0];
        g.add_san(e4, "c5").unwrap();
        g.node_mut(e4).comment = Some("Abre o jogo".into());
        db.update_game(id, &g).unwrap();

        let back = db.load_game(id).unwrap();
        let e4 = back.mainline()[0];
        assert_eq!(back.node(e4).children().len(), 2);
        assert_eq!(back.node(e4).comment.as_deref(), Some("Abre o jogo"));
        assert!(matches!(db.load_game(999), Err(DbError::NotFound(999))));
        assert!(matches!(
            db.update_game(999, &g),
            Err(DbError::NotFound(999))
        ));
    }

    #[test]
    fn position_stats_count_moves_and_results() {
        let mut db = GameStore::open_in_memory().unwrap();
        db.insert_games(
            &[
                game("A", "1-0", &["e4", "e5"]),
                game("B", "0-1", &["e4", "c5"]),
                game("C", "1/2-1/2", &["d4", "d5"]),
            ],
            Source::Pgn,
        )
        .unwrap();
        let stats = db.position_stats(&Chess::default()).unwrap();
        assert_eq!(
            stats[0],
            MoveStat {
                uci: "e2e4".into(),
                games: 2,
                white_wins: 1,
                draws: 0,
                black_wins: 1,
            }
        );
        assert_eq!(stats[1].uci, "d2d4");
        assert_eq!(stats[1].draws, 1);

        // Apagar a partida remove as posições dela.
        let id = db.summaries().unwrap()[0].id;
        db.delete_game(id).unwrap();
        let total: u32 = db
            .position_stats(&Chess::default())
            .unwrap()
            .iter()
            .map(|s| s.games)
            .sum();
        assert_eq!(total, 2);
    }

    #[test]
    fn import_marks_and_reopening_a_file() {
        let dir = std::env::temp_dir().join(format!("ic-db-test-{}", std::process::id()));
        let path = dir.join("games.db");
        {
            let mut db = GameStore::open(&path).unwrap();
            db.insert_games(&[game("A", "1-0", &["e4"])], Source::Pgn)
                .unwrap();
            db.set_import_mark(Source::ChessCom, "Pedro", "2025/01")
                .unwrap();
            db.set_import_mark(Source::ChessCom, "pedro", "2025/02")
                .unwrap();
        }
        let db = GameStore::open(&path).unwrap();
        assert_eq!(db.count().unwrap(), 1);
        assert_eq!(
            db.import_mark(Source::ChessCom, "PEDRO")
                .unwrap()
                .as_deref(),
            Some("2025/02")
        );
        assert_eq!(db.import_mark(Source::Lichess, "pedro").unwrap(), None);
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }
}
