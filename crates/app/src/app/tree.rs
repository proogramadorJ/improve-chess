//! Árvore de aberturas no app: consulta à base com cache.

use std::collections::HashMap;

use ic_core::{PlayerProfile, opening_book::position_key};
use ic_db::{INDEXED_PLIES, TreeMove};
use shakmaty::Color;

use super::ImproveChessApp;
use crate::ui::opening_tree::{self, TreeAction, TreeFilter, TreeView};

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
            .opening_tree(&pos, |id| match (filter, &sides) {
                (TreeFilter::All, _) => Some(Color::White),
                (_, None) => None,
                (TreeFilter::Mine, Some(s)) => s.get(&id).copied(),
                (TreeFilter::MineWhite, Some(s)) => s.get(&id).copied().filter(|c| c.is_white()),
                (TreeFilter::MineBlack, Some(s)) => s.get(&id).copied().filter(|c| c.is_black()),
            })
            .map_err(|e| self.tr().db_error(&e));
        self.tree_cache = Some(TreeCache {
            key,
            result: result.clone(),
        });
        result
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
            None => {}
        }
    }
}
