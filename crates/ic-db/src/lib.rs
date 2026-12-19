//! Base de partidas do usuário, em SQLite.
//!
//! Cada partida é guardada como texto PGN (preserva variantes, comentários e
//! relógio), ao lado de colunas para busca (jogadores, data, abertura...) e dos
//! cabeçalhos completos em JSON, para a lista não precisar ler o PGN.
//!
//! - **Sem duplicatas**: cada partida tem uma chave (`external_id`): o link da
//!   partida no Chess.com/Lichess ou, nas demais, um hash de jogadores, data,
//!   resultado e lances. Importar de novo não duplica.
//! - **Posições**: as posições da linha principal (até [`INDEXED_PLIES`]) ficam
//!   na tabela `positions`, com o lance jogado em cada uma — a base da árvore
//!   de aberturas ([`GameStore::opening_tree`]).
//! - **Versões do esquema**: `PRAGMA user_version`; ver [`schema`].

mod error;
mod schema;
mod store;
mod tree;

pub use error::DbError;
pub use store::{GameStore, GameSummary, InsertOutcome, Source, game_key};
pub use tree::TreeMove;

/// Meios-lances da linha principal indexados na tabela de posições.
pub const INDEXED_PLIES: u32 = 60;
