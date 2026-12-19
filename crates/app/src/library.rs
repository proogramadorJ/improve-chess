//! Coleção de partidas exibida na lista: um arquivo PGN aberto (em memória)
//! ou a base do usuário (SQLite, carregada sob demanda).

use ic_core::{Game, opening_book::game_opening};
use ic_db::{DbError, GameStore, GameSummary};

use crate::ui::game_list::ListEntry;

#[derive(Debug, Default)]
enum Kind {
    #[default]
    Empty,
    /// Partidas de um arquivo/texto PGN, em memória.
    File(Vec<Game>),
    /// Ids das partidas na base; os lances são lidos ao abrir cada uma.
    Store(Vec<i64>),
}

#[derive(Debug, Default)]
pub struct Library {
    /// Nome exibido (arquivo ou "Minha base").
    pub name: String,
    kind: Kind,
    /// Dados da lista, na mesma ordem das partidas.
    pub entries: Vec<ListEntry>,
    /// Posição (chave Zobrist) em que cada partida abre, se a lista veio da
    /// árvore de aberturas.
    pub focus: Option<u64>,
}

impl ListEntry {
    pub fn from_game(game: &Game) -> Self {
        Self {
            headers: game.headers.clone(),
            opening: game_opening(game),
            plies: u32::try_from(game.mainline().len()).unwrap_or(u32::MAX),
        }
    }

    fn from_summary(s: GameSummary) -> Self {
        Self {
            headers: s.headers,
            opening: s.opening,
            plies: s.plies,
        }
    }
}

impl Library {
    pub fn from_games(name: String, games: Vec<Game>) -> Self {
        Self {
            name,
            entries: games.iter().map(ListEntry::from_game).collect(),
            kind: Kind::File(games),
            focus: None,
        }
    }

    pub fn from_store(name: String, summaries: Vec<GameSummary>) -> Self {
        let ids = summaries.iter().map(|s| s.id).collect();
        Self {
            name,
            entries: summaries.into_iter().map(ListEntry::from_summary).collect(),
            kind: Kind::Store(ids),
            focus: None,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `true` se a coleção é a base do usuário.
    pub fn is_store(&self) -> bool {
        matches!(self.kind, Kind::Store(_))
    }

    /// Partidas em memória (coleção de arquivo), para gravar na base.
    pub fn file_games(&self) -> Option<&[Game]> {
        match &self.kind {
            Kind::File(g) => Some(g),
            _ => None,
        }
    }

    /// Partida `index` e, se vier da base, o id dela.
    pub fn game(
        &self,
        index: usize,
        store: Option<&GameStore>,
    ) -> Result<Option<(Game, Option<i64>)>, DbError> {
        match &self.kind {
            Kind::Empty => Ok(None),
            Kind::File(games) => Ok(games.get(index).map(|g| (g.clone(), None))),
            Kind::Store(ids) => match (ids.get(index), store) {
                (Some(&id), Some(store)) => Ok(Some((store.load_game(id)?, Some(id)))),
                _ => Ok(None),
            },
        }
    }

    /// Atualiza a partida `index` após edições (memória e dados da lista).
    pub fn update(&mut self, index: usize, game: &Game) {
        if let Kind::File(games) = &mut self.kind
            && let Some(slot) = games.get_mut(index)
        {
            *slot = game.clone();
        }
        if let Some(entry) = self.entries.get_mut(index) {
            *entry = ListEntry::from_game(game);
        }
    }

    /// Posição na lista da partida `id` da base.
    pub fn index_of(&self, id: i64) -> Option<usize> {
        match &self.kind {
            Kind::Store(ids) => ids.iter().position(|&i| i == id),
            _ => None,
        }
    }
}
