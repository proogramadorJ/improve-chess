//! Esquema e migrações. Cada versão é aplicada uma vez, em ordem; a versão
//! atual fica em `PRAGMA user_version`. Para mudar o esquema, acrescente um
//! passo em [`MIGRATIONS`] (nunca altere um passo já publicado).

use rusqlite::Connection;

use crate::DbError;

const MIGRATIONS: &[&str] = &[
    // v1
    "
    CREATE TABLE games (
        id           INTEGER PRIMARY KEY,
        external_id  TEXT    NOT NULL UNIQUE,
        source       TEXT    NOT NULL,
        white        TEXT    NOT NULL,
        black        TEXT    NOT NULL,
        result       TEXT    NOT NULL,
        date         TEXT    NOT NULL,
        sort_key     TEXT    NOT NULL,
        event        TEXT    NOT NULL,
        site         TEXT    NOT NULL,
        eco          TEXT,
        opening      TEXT,
        plies        INTEGER NOT NULL,
        headers      TEXT    NOT NULL,
        pgn          TEXT    NOT NULL,
        added_at     INTEGER NOT NULL,
        updated_at   INTEGER NOT NULL
    );
    CREATE INDEX games_sort ON games(sort_key DESC);
    CREATE INDEX games_white ON games(white COLLATE NOCASE);
    CREATE INDEX games_black ON games(black COLLATE NOCASE);
    CREATE INDEX games_eco ON games(eco);

    CREATE TABLE positions (
        game_id  INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        ply      INTEGER NOT NULL,
        key      INTEGER NOT NULL,
        next_mv  TEXT,
        PRIMARY KEY (game_id, ply)
    ) WITHOUT ROWID;
    CREATE INDEX positions_key ON positions(key);

    CREATE TABLE import_marks (
        source    TEXT NOT NULL,
        username  TEXT NOT NULL COLLATE NOCASE,
        mark      TEXT NOT NULL,
        PRIMARY KEY (source, username)
    );
    ",
];

/// Versão do esquema que este código entende.
#[expect(
    clippy::cast_possible_wrap,
    reason = "poucas migrações; nunca passa de i64"
)]
pub const CURRENT: i64 = MIGRATIONS.len() as i64;

pub fn migrate(conn: &mut Connection) -> Result<(), DbError> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > CURRENT {
        return Err(DbError::TooNew(version));
    }
    let pending = MIGRATIONS
        .iter()
        .skip(usize::try_from(version).unwrap_or(0));
    for (next, sql) in (version + 1..).zip(pending) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", next)?;
        tx.commit()?;
        tracing::info!("database migrated to schema {next}");
    }
    Ok(())
}
