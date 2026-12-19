//! Painel da árvore de aberturas: lances jogados na posição atual nas
//! partidas da base, com frequência, resultados e pontuação.

use egui::{Color32, RichText, Sense, Stroke, Vec2};
use ic_db::TreeMove;
use serde::{Deserialize, Serialize};
use shakmaty::{Chess, Move, Position, san::San, uci::UciMove};

use crate::i18n::Strings;

/// Quais partidas entram na árvore.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TreeFilter {
    /// Todas as partidas da base (resultados do ponto de vista das brancas).
    #[default]
    All,
    /// Só as do usuário (resultados do ponto de vista dele).
    Mine,
    MineWhite,
    MineBlack,
}

impl TreeFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Mine, Self::MineWhite, Self::MineBlack];

    pub fn is_mine(self) -> bool {
        self != Self::All
    }

    fn label(self, tr: &Strings) -> &'static str {
        match self {
            Self::All => tr.tree_filter_all,
            Self::Mine => tr.tree_filter_mine,
            Self::MineWhite => tr.tree_filter_mine_white,
            Self::MineBlack => tr.tree_filter_mine_black,
        }
    }
}

/// O que mostrar no painel.
pub enum TreeView<'a> {
    /// Sem base de partidas.
    NoStore,
    /// Filtro de "minhas partidas" sem contas configuradas.
    NoProfile,
    Moves {
        position: &'a Chess,
        moves: &'a [TreeMove],
        /// A posição está além dos meios-lances indexados.
        beyond_index: bool,
    },
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeAction {
    Play(Move),
    SetFilter(TreeFilter),
    OpenAccounts,
    /// Abrir na lista as partidas da posição (com o lance UCI: só as que o jogaram).
    OpenGames(Option<String>),
}

const WIN: Color32 = Color32::from_rgb(76, 160, 80);
const LOSS: Color32 = Color32::from_rgb(205, 80, 70);
const DRAW: Color32 = Color32::from_gray(170);
const WHITE_SIDE: Color32 = Color32::from_gray(250);
const BLACK_SIDE: Color32 = Color32::from_gray(60);

/// Lance com número (`1.e4`, `3...Nf6`).
fn numbered_san(position: &Chess, mv: Move) -> String {
    let san = San::from_move(position, mv);
    let n = position.fullmoves().get();
    if position.turn().is_white() {
        format!("{n}.{san}")
    } else {
        format!("{n}...{san}")
    }
}

/// Barra de vitórias, empates e derrotas.
fn result_bar(ui: &mut egui::Ui, m: &TreeMove, mine: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(130.0, 14.0), Sense::hover());
    let total = m.wins + m.draws + m.losses;
    if total == 0 {
        return response;
    }
    let (win, loss) = if mine {
        (WIN, LOSS)
    } else {
        (WHITE_SIDE, BLACK_SIDE)
    };
    let painter = ui.painter();
    let mut x = rect.left();
    #[expect(clippy::cast_precision_loss, reason = "contagens pequenas")]
    for (count, color) in [(m.wins, win), (m.draws, DRAW), (m.losses, loss)] {
        let w = rect.width() * count as f32 / total as f32;
        let part =
            egui::Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(w, rect.height()));
        painter.rect_filled(part, 0.0, color);
        x += w;
    }
    painter.rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, Color32::from_gray(140)),
        egui::StrokeKind::Inside,
    );
    response
}

pub fn show(
    ui: &mut egui::Ui,
    tr: &Strings,
    filter: TreeFilter,
    view: &TreeView<'_>,
) -> Option<TreeAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("tree_filter")
            .selected_text(filter.label(tr))
            .show_ui(ui, |ui| {
                for f in TreeFilter::ALL {
                    if ui.selectable_label(f == filter, f.label(tr)).clicked() && f != filter {
                        action = Some(TreeAction::SetFilter(f));
                    }
                }
            });
        if let TreeView::Moves { moves, .. } = view {
            let total: u32 = moves.iter().map(|m| m.games).sum();
            ui.label(RichText::new((tr.tree_total)(total)).weak());
            if total > 0
                && ui
                    .button(tr.tree_open_games)
                    .on_hover_text(tr.tree_open_games_hint)
                    .clicked()
            {
                action = Some(TreeAction::OpenGames(None));
            }
        }
    });
    ui.add_space(4.0);

    let (position, moves, beyond) = match view {
        TreeView::NoStore => {
            ui.label(RichText::new(tr.tree_no_store).weak());
            return action;
        }
        TreeView::NoProfile => {
            ui.label(RichText::new(tr.tree_need_profile).weak());
            if ui.button(tr.accounts_title).clicked() {
                action = Some(TreeAction::OpenAccounts);
            }
            return action;
        }
        TreeView::Error(e) => {
            ui.colored_label(LOSS, e);
            return action;
        }
        TreeView::Moves {
            position,
            moves,
            beyond_index,
        } => (*position, *moves, *beyond_index),
    };
    if moves.is_empty() {
        ui.label(
            RichText::new(if beyond {
                tr.tree_beyond_index
            } else {
                tr.tree_empty
            })
            .weak(),
        );
        return action;
    }

    table(ui, tr, position, moves, filter.is_mine()).or(action)
}

/// Tabela de lances; devolve o lance clicado.
fn table(
    ui: &mut egui::Ui,
    tr: &Strings,
    position: &Chess,
    moves: &[TreeMove],
    mine: bool,
) -> Option<TreeAction> {
    let mut action = None;
    let total: u32 = moves.iter().map(|m| m.games).sum();
    let results_hint = if mine {
        tr.tree_results_hint_mine
    } else {
        tr.tree_results_hint_white
    };
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new("opening_tree")
                .striped(true)
                .num_columns(5)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new(tr.tree_col_move).strong());
                    ui.label(RichText::new(tr.tree_col_games).strong());
                    ui.label(RichText::new(tr.tree_col_results).strong())
                        .on_hover_text(results_hint);
                    ui.label(RichText::new(tr.tree_col_score).strong())
                        .on_hover_text(results_hint);
                    ui.label(RichText::new(tr.tree_col_last).strong());
                    ui.end_row();
                    for m in moves {
                        // Lance guardado na base que não vale aqui (não deveria acontecer).
                        let Some(mv) = m
                            .uci
                            .parse::<UciMove>()
                            .ok()
                            .and_then(|u| u.to_move(position).ok())
                        else {
                            continue;
                        };
                        let text = RichText::new(numbered_san(position, mv))
                            .strong()
                            .size(15.0);
                        if ui
                            .add(egui::Button::new(text).frame(false))
                            .on_hover_text(tr.tree_play_hint)
                            .clicked()
                        {
                            action = Some(TreeAction::Play(mv));
                        }
                        #[expect(clippy::cast_precision_loss, reason = "contagens pequenas")]
                        let share = 100.0 * m.games as f32 / total as f32;
                        let games =
                            egui::Button::new(format!("{}  ({share:.0}%)", m.games)).frame(false);
                        if ui
                            .add(games)
                            .on_hover_text(tr.tree_move_games_hint)
                            .clicked()
                        {
                            action = Some(TreeAction::OpenGames(Some(m.uci.clone())));
                        }
                        result_bar(ui, m, mine).on_hover_text(format!(
                            "+{} ={} -{}\n{results_hint}",
                            m.wins, m.draws, m.losses
                        ));
                        ui.label(
                            m.score()
                                .map_or_else(String::new, |s| format!("{:.0}%", s * 100.0)),
                        );
                        ui.label(RichText::new(m.last_date.replace(".??", "")).weak());
                        ui.end_row();
                    }
                });
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn san_gets_move_numbers() {
        let mut pos = Chess::default();
        let e4: Move = "e2e4".parse::<UciMove>().unwrap().to_move(&pos).unwrap();
        assert_eq!(numbered_san(&pos, e4), "1.e4");
        pos.play_unchecked(e4);
        let c5: Move = "c7c5".parse::<UciMove>().unwrap().to_move(&pos).unwrap();
        assert_eq!(numbered_san(&pos, c5), "1...c5");
    }
}
