//! Lista de partidas do banco carregado (arquivo PGN ou importação online).

use egui::RichText;
use ic_core::{Game, Outcome, PlayerProfile};

use crate::i18n::Strings;

/// Estado da lista (filtros).
#[derive(Debug, Default)]
pub struct GameListState {
    pub filter: String,
    pub only_mine: bool,
}

fn outcome_color(ui: &egui::Ui, outcome: Outcome) -> egui::Color32 {
    match outcome {
        Outcome::Win => egui::Color32::from_rgb(0x2e, 0x7d, 0x32),
        Outcome::Draw => ui.visuals().weak_text_color(),
        Outcome::Loss => egui::Color32::from_rgb(0xc6, 0x28, 0x28),
    }
}

/// Partidas exibidas na lista.
#[derive(Debug, Clone, Copy)]
pub struct Database<'a> {
    pub name: &'a str,
    pub games: &'a [Game],
    /// Partida aberta no momento.
    pub current: Option<usize>,
}

/// Mostra a janela com a lista de partidas. Retorna o índice escolhido.
#[expect(
    clippy::too_many_lines,
    reason = "tabela com filtros e colunas; dividir não ajuda"
)]
pub fn window(
    ctx: &egui::Context,
    tr: &Strings,
    open: &mut bool,
    db: Database<'_>,
    state: &mut GameListState,
    profile: &PlayerProfile,
) -> Option<usize> {
    let Database {
        name: title,
        games,
        current,
    } = db;
    let mut chosen = None;
    let has_profile = !profile.is_empty();
    egui::Window::new((tr.games_window)(title))
        .id(egui::Id::unique("game_list_window"))
        .open(open)
        .default_size([760.0, 420.0])
        .show(ctx, |ui| {
            let needle = state.filter.to_lowercase();
            let visible: Vec<usize> = games
                .iter()
                .enumerate()
                .filter(|(_, g)| {
                    let h = &g.headers;
                    if state.only_mine && has_profile && profile.side(h).is_none() {
                        return false;
                    }
                    needle.is_empty()
                        || format!("{} {} {}", h.white(), h.black(), h.event())
                            .to_lowercase()
                            .contains(&needle)
                })
                .map(|(i, _)| i)
                .collect();

            ui.horizontal(|ui| {
                ui.label(tr.filter);
                ui.text_edit_singleline(&mut state.filter);
                if has_profile {
                    ui.checkbox(&mut state.only_mine, tr.only_my_games);
                }
                ui.weak((tr.game_count)(visible.len()));
                if has_profile {
                    let (mut w, mut d, mut l) = (0, 0, 0);
                    for &i in &visible {
                        match profile.outcome(&games[i].headers) {
                            Some(Outcome::Win) => w += 1,
                            Some(Outcome::Draw) => d += 1,
                            Some(Outcome::Loss) => l += 1,
                            None => {}
                        }
                    }
                    if w + d + l > 0 {
                        ui.separator();
                        ui.weak((tr.my_score)(w, d, l));
                    }
                }
            });
            ui.separator();

            let columns = if has_profile { 8 } else { 7 };
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("game_list")
                        .striped(true)
                        .num_columns(columns)
                        .spacing([12.0, 4.0])
                        .show(ui, |ui| {
                            let mut header = vec!["#"];
                            if has_profile {
                                header.push(tr.col_me);
                            }
                            header.extend([
                                tr.col_white,
                                tr.col_black,
                                tr.col_result,
                                tr.col_event,
                                tr.col_date,
                                tr.col_moves,
                            ]);
                            for h in header {
                                ui.label(RichText::new(h).strong());
                            }
                            ui.end_row();

                            for &i in &visible {
                                let g = &games[i];
                                let h = &g.headers;
                                let selected = current == Some(i);
                                if ui.selectable_label(selected, (i + 1).to_string()).clicked() {
                                    chosen = Some(i);
                                }
                                if has_profile {
                                    let text =
                                        profile.outcome(h).map_or_else(RichText::default, |o| {
                                            RichText::new(tr.outcome(o)).color(outcome_color(ui, o))
                                        });
                                    if ui.selectable_label(selected, text).clicked() {
                                        chosen = Some(i);
                                    }
                                }
                                for (text, player) in [
                                    (h.white(), true),
                                    (h.black(), true),
                                    (h.result(), false),
                                    (h.event(), false),
                                    (h.get("Date").unwrap_or(""), false),
                                ] {
                                    let mut rich = RichText::new(text);
                                    if player && profile.matches(h, text) {
                                        rich = rich.strong();
                                    }
                                    if ui.selectable_label(selected, rich).clicked() {
                                        chosen = Some(i);
                                    }
                                }
                                ui.label(g.mainline().len().div_ceil(2).to_string());
                                ui.end_row();
                            }
                        });
                });
        });
    chosen
}
