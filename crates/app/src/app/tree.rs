//! Árvore de aberturas no app: consulta à base com cache.

use std::collections::HashMap;

use ic_core::{NodeId, PlayerProfile, opening_book::position_key};
use ic_db::{INDEXED_PLIES, TreeMove};
use shakmaty::Color;

use super::ImproveChessApp;
use crate::{
    library::Library,
    ui::{
        engine_panel::pv_tokens,
        opening_tree::{self, TreeAction, TreeFilter, TreeView},
    },
};

/// Lado de que se contam os resultados da partida `id`; `None` a deixa de fora.
fn perspective(filter: TreeFilter, sides: Option<&HashMap<i64, Color>>, id: i64) -> Option<Color> {
    match (filter, sides) {
        (TreeFilter::All, _) => Some(Color::White),
        (_, None) => None,
        (TreeFilter::Mine, Some(s)) => s.get(&id).copied(),
        (TreeFilter::MineWhite, Some(s)) => s.get(&id).copied().filter(|c| c.is_white()),
        (TreeFilter::MineBlack, Some(s)) => s.get(&id).copied().filter(|c| c.is_black()),
    }
}

/// Resultado da última consulta, reaproveitado enquanto nada mudar.
#[derive(Debug)]
pub(super) struct TreeCache {
    key: (u64, TreeFilter, u64),
    result: Result<Vec<TreeMove>, String>,
}

/// Lado do usuário em cada partida da base (para "minhas partidas").
#[derive(Debug)]
pub(super) struct MySides {
    revision: u64,
    profile: PlayerProfile,
    sides: HashMap<i64, Color>,
}

impl ImproveChessApp {
    /// Partidas do usuário na base, recalculadas se a base ou as contas mudarem.
    fn my_sides(&mut self, revision: u64) -> Result<HashMap<i64, Color>, String> {
        let stale = self
            .my_sides
            .as_ref()
            .is_none_or(|m| m.revision != revision || m.profile != self.config.profile);
        if stale {
            let Some(store) = &self.store else {
                return Err(String::new());
            };
            let summaries = store.summaries().map_err(|e| self.tr().db_error(&e))?;
            let profile = &self.config.profile;
            let sides = summaries
                .iter()
                .filter_map(|s| profile.side(&s.headers).map(|c| (s.id, c)))
                .collect();
            self.my_sides = Some(MySides {
                revision,
                profile: profile.clone(),
                sides,
            });
        }
        Ok(self
            .my_sides
            .as_ref()
            .map(|m| m.sides.clone())
            .unwrap_or_default())
    }

    fn query_tree(&mut self) -> Result<Vec<TreeMove>, String> {
        let filter = self.config.tree_filter;
        let revision = self.store.as_ref().map_or(0, ic_db::GameStore::revision);
        let pos = self.game.position(self.current).clone();
        let key = (position_key(&pos), filter, revision);
        if let Some(c) = &self.tree_cache
            && c.key == key
            && self
                .my_sides
                .as_ref()
                .is_none_or(|m| m.profile == self.config.profile)
        {
            return c.result.clone();
        }
        let sides = if filter.is_mine() {
            Some(self.my_sides(revision)?)
        } else {
            None
        };
        let Some(store) = &self.store else {
            return Ok(Vec::new());
        };
        let result = store
            .opening_tree(&pos, |id| perspective(filter, sides.as_ref(), id))
            .map_err(|e| self.tr().db_error(&e));
        self.tree_cache = Some(TreeCache {
            key,
            result: result.clone(),
        });
        result
    }

    /// Lances até a posição atual (e `next`, se houver), para o título da lista.
    fn line_label(&self, next: Option<&str>) -> String {
        let path = self.game.path_to(self.current);
        let mut sans: Vec<String> = path
            .iter()
            .map(|&n| self.game.node(n).san().to_owned())
            .collect();
        if let Some(mv) = next
            .and_then(|u| u.parse::<shakmaty::uci::UciMove>().ok())
            .and_then(|u| u.to_move(self.game.position(self.current)).ok())
        {
            sans.push(
                shakmaty::san::San::from_move(self.game.position(self.current), mv).to_string(),
            );
        }
        pv_tokens(self.game.position(NodeId::ROOT), &sans).join(" ")
    }

    /// Abre na lista as partidas da base que passam pela posição atual
    /// (com `next`, as que jogaram esse lance), respeitando o filtro da árvore.
    pub(super) fn open_position_games(&mut self, next: Option<&str>) {
        let filter = self.config.tree_filter;
        let revision = self.store.as_ref().map_or(0, ic_db::GameStore::revision);
        let sides = if filter.is_mine() {
            match self.my_sides(revision) {
                Ok(s) => Some(s),
                Err(e) => {
                    self.status = Some(e);
                    return;
                }
            }
        } else {
            None
        };
        let Some(store) = &self.store else { return };
        let pos = self.game.position(self.current).clone();
        let found = store.games_at(&pos, next).and_then(|ids| {
            let keep: std::collections::HashSet<i64> = ids
                .into_iter()
                .filter(|&id| perspective(filter, sides.as_ref(), id).is_some())
                .collect();
            let mut summaries = store.summaries()?;
            summaries.retain(|s| keep.contains(&s.id));
            Ok(summaries)
        });
        match found {
            Ok(summaries) => {
                let line = self.line_label(next);
                let tr = self.tr();
                let name = if line.is_empty() {
                    tr.position_games_start.to_owned()
                } else {
                    (tr.position_games)(&line)
                };
                self.store_current_game();
                let mut library = Library::from_store(name, summaries);
                // Ao abrir uma partida da lista, vai para a posição depois do lance.
                library.focus = Some(
                    match next
                        .and_then(|u| u.parse::<shakmaty::uci::UciMove>().ok())
                        .and_then(|u| u.to_move(&pos).ok())
                    {
                        Some(mv) => {
                            let mut after = pos.clone();
                            shakmaty::Position::play_unchecked(&mut after, mv);
                            position_key(&after)
                        }
                        None => position_key(&pos),
                    },
                );
                self.library = library;
                self.game_index = self.game_db_id.and_then(|id| self.library.index_of(id));
                self.dialogs.game_list_open = true;
            }
            Err(e) => self.status = Some(self.tr().db_error(&e)),
        }
    }

    /// Vai ao primeiro nó da linha principal com a posição `key` (se houver).
    pub(super) fn go_to_position(&mut self, key: u64) {
        let target = std::iter::once(NodeId::ROOT)
            .chain(self.game.mainline())
            .find(|&n| position_key(self.game.position(n)) == key);
        if let Some(id) = target {
            self.go_to(id);
        }
    }

    pub(super) fn show_tree(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let filter = self.config.tree_filter;
        let action = if self.store.is_none() {
            opening_tree::show(ui, tr, filter, &TreeView::NoStore)
        } else if filter.is_mine() && self.config.profile.is_empty() {
            opening_tree::show(ui, tr, filter, &TreeView::NoProfile)
        } else {
            let result = self.query_tree();
            let ply = self.game.path_to(self.current).len();
            let position = self.game.position(self.current).clone();
            let view = match &result {
                Ok(moves) => TreeView::Moves {
                    position: &position,
                    moves,
                    beyond_index: ply >= INDEXED_PLIES as usize,
                },
                Err(e) => TreeView::Error(e.clone()),
            };
            opening_tree::show(ui, tr, filter, &view)
        };
        match action {
            Some(TreeAction::Play(mv)) => self.play_move(mv),
            Some(TreeAction::SetFilter(f)) => {
                self.config.tree_filter = f;
                self.save_config();
            }
            Some(TreeAction::OpenAccounts) => self.dialogs.accounts_open = true,
            Some(TreeAction::OpenGames(next)) => self.open_position_games(next.as_deref()),
            None => {}
        }
    }
}
