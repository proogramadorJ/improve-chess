//! Lista de partidas do banco carregado (arquivo PGN ou importação online).

use std::collections::HashMap;

use egui::RichText;
use ic_core::{Game, Opening, Outcome, PlayerProfile};

use crate::i18n::Strings;

/// Filtro por família de abertura.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum OpeningFilter {
    #[default]
    All,
    Family(String),
    /// Partidas sem abertura nos cabeçalhos.
    Unknown,
}

impl OpeningFilter {
    fn accepts(&self, opening: &Opening) -> bool {
        match self {
            Self::All => true,
            Self::Family(f) => opening.family() == Some(f.as_str()),
            Self::Unknown => opening.family().is_none(),
        }
    }
}

/// Estado da lista (filtros).
#[derive(Debug, Default)]
pub struct GameListState {
    pub filter: String,
    pub only_mine: bool,
    pub opening: OpeningFilter,
}

/// Famílias presentes em `openings`, da mais jogada para a menos jogada,
/// e o número de partidas sem abertura.
fn family_counts<'a>(openings: impl Iterator<Item = &'a Opening>) -> (Vec<(String, usize)>, usize) {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut unknown = 0;
    for o in openings {
        match o.family() {
            Some(f) => *counts.entry(f).or_default() += 1,
            None => unknown += 1,
        }
    }
    let mut families: Vec<(String, usize)> =
        counts.into_iter().map(|(f, c)| (f.to_owned(), c)).collect();
    families.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    (families, unknown)
}

/// Encurta textos longos para a coluna (o texto completo fica no tooltip).
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let cut: String = text.chars().take(max - 1).collect();
        format!("{}…", cut.trim_end())
    }
}

/// Filtro de aberturas (caixa de seleção com as famílias e contagens).
fn opening_combo(
    ui: &mut egui::Ui,
    tr: &Strings,
    state: &mut GameListState,
    families: &[(String, usize)],
    unknown: usize,
    total: usize,
) {
    let selected = match &state.opening {
        OpeningFilter::All => tr.all_openings.to_owned(),
        OpeningFilter::Family(f) => f.clone(),
        OpeningFilter::Unknown => tr.opening_unknown.to_owned(),
    };
    ui.label(tr.col_opening);
    egui::ComboBox::from_id_salt("opening_filter")
        .selected_text(shorten(&selected, 28))
        .height(400.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(
                &mut state.opening,
                OpeningFilter::All,
                format!("{} ({total})", tr.all_openings),
            );
            for (family, count) in families {
                ui.selectable_value(
                    &mut state.opening,
                    OpeningFilter::Family(family.clone()),
                    format!("{family} ({count})"),
                );
            }
            if unknown > 0 {
                ui.selectable_value(
                    &mut state.opening,
                    OpeningFilter::Unknown,
                    format!("{} ({unknown})", tr.opening_unknown),
                );
            }
        });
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
        .default_size([920.0, 440.0])
        .show(ctx, |ui| {
            let openings: Vec<Opening> = games
                .iter()
                .map(|g| Opening::from_headers(&g.headers))
                .collect();
            let needle = state.filter.to_lowercase();
            // Filtros de texto e "só minhas"; a abertura é filtrada depois, para
            // a caixa de aberturas contar só as partidas que passam nos demais.
            let base: Vec<usize> = (0..games.len())
                .filter(|&i| {
                    let h = &games[i].headers;
                    if state.only_mine && has_profile && profile.side(h).is_none() {
                        return false;
                    }
                    needle.is_empty()
                        || format!(
                            "{} {} {} {}",
                            h.white(),
                            h.black(),
                            h.event(),
                            openings[i].label()
                        )
                        .to_lowercase()
                        .contains(&needle)
                })
                .collect();
            let (families, unknown) = family_counts(base.iter().map(|&i| &openings[i]));
            let visible: Vec<usize> = base
                .iter()
                .copied()
                .filter(|&i| state.opening.accepts(&openings[i]))
                .collect();

            ui.horizontal(|ui| {
                ui.label(tr.filter);
                ui.add(egui::TextEdit::singleline(&mut state.filter).desired_width(160.0));
                opening_combo(ui, tr, state, &families, unknown, base.len());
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

            let columns = if has_profile { 9 } else { 8 };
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
                                tr.col_opening,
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
                                for (text, player) in
                                    [(h.white(), true), (h.black(), true), (h.result(), false)]
                                {
                                    let mut rich = RichText::new(text);
                                    if player && profile.matches(h, text) {
                                        rich = rich.strong();
                                    }
                                    if ui.selectable_label(selected, rich).clicked() {
                                        chosen = Some(i);
                                    }
                                }
                                let label = openings[i].label();
                                let cell = ui.selectable_label(selected, shorten(&label, 40));
                                let cell = if label.chars().count() > 40 {
                                    cell.on_hover_text(&label)
                                } else {
                                    cell
                                };
                                if cell.clicked() {
                                    chosen = Some(i);
                                }
                                for text in [h.event(), h.get("Date").unwrap_or("")] {
                                    if ui.selectable_label(selected, text).clicked() {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn opening(name: Option<&str>) -> Opening {
        Opening {
            eco: None,
            name: name.map(str::to_owned),
        }
    }

    #[test]
    fn families_sorted_by_count_then_name() {
        let list = [
            opening(Some("French Defense: Winawer")),
            opening(Some("Sicilian Defense: Najdorf")),
            opening(None),
            opening(Some("Sicilian Defense: Dragon")),
            opening(Some("Caro-Kann Defense")),
        ];
        let (families, unknown) = family_counts(list.iter());
        let names: Vec<_> = families.iter().map(|(f, c)| (f.as_str(), *c)).collect();
        assert_eq!(
            names,
            [
                ("Sicilian Defense", 2),
                ("Caro-Kann Defense", 1),
                ("French Defense", 1)
            ]
        );
        assert_eq!(unknown, 1);
        assert!(OpeningFilter::Unknown.accepts(&list[2]));
        assert!(OpeningFilter::Family("Sicilian Defense".into()).accepts(&list[3]));
    }

    #[test]
    fn shorten_keeps_short_text() {
        assert_eq!(shorten("abc", 5), "abc");
        assert_eq!(shorten("abcdefgh", 5), "abcd…");
    }
}
