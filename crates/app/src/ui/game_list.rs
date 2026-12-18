//! Lista de partidas do arquivo PGN carregado ("banco de partidas").

use egui::RichText;
use ic_core::Game;

/// Mostra a janela com a lista de partidas. Retorna o índice escolhido.
pub fn window(
    ctx: &egui::Context,
    open: &mut bool,
    title: &str,
    games: &[Game],
    current: Option<usize>,
    filter: &mut String,
) -> Option<usize> {
    let mut chosen = None;
    egui::Window::new(format!("Partidas — {title}"))
        .open(open)
        .default_size([720.0, 420.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Filtrar:");
                ui.text_edit_singleline(filter);
                ui.weak(format!("{} partida(s)", games.len()));
            });
            ui.separator();
            let needle = filter.to_lowercase();
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("game_list")
                        .striped(true)
                        .num_columns(7)
                        .spacing([12.0, 4.0])
                        .show(ui, |ui| {
                            for h in [
                                "#",
                                "Brancas",
                                "Pretas",
                                "Resultado",
                                "Evento",
                                "Data",
                                "Lances",
                            ] {
                                ui.label(RichText::new(h).strong());
                            }
                            ui.end_row();

                            for (i, g) in games.iter().enumerate() {
                                let h = &g.headers;
                                if !needle.is_empty() {
                                    let hay = format!("{} {} {}", h.white(), h.black(), h.event())
                                        .to_lowercase();
                                    if !hay.contains(&needle) {
                                        continue;
                                    }
                                }
                                let selected = current == Some(i);
                                if ui.selectable_label(selected, (i + 1).to_string()).clicked() {
                                    chosen = Some(i);
                                }
                                for text in [
                                    h.white(),
                                    h.black(),
                                    h.result(),
                                    h.event(),
                                    h.get("Date").unwrap_or(""),
                                ] {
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
