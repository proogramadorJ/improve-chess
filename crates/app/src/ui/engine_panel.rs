//! Painel da engine ("Kibitzer"): avaliação, profundidade, velocidade e linhas.

use std::fmt::Write as _;

use egui::RichText;
use ic_engine::{Advantage, AnalysisLine, Analyzer, Score};
use shakmaty::{Chess, Position, uci::UciMove};

use crate::i18n::Strings;

/// Ação solicitada no painel da engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineAction {
    ToggleAnalysis,
    MoreLines,
    FewerLines,
    OpenSettings,
    /// Inserir na partida os lances de uma linha, a partir da posição analisada.
    /// Guarda os lances exibidos, para não depender de a linha mudar depois.
    InsertLine(Vec<UciMove>),
    /// Trocar para outra engine cadastrada (índice).
    SelectEngine(usize),
}

/// O que o painel mostra.
pub struct PanelState<'a> {
    pub analyzer: Option<&'a Analyzer>,
    /// A engine está sendo iniciada em segundo plano.
    pub starting: bool,
    pub error: Option<&'a str>,
    /// Nomes das engines cadastradas e a que está em uso.
    pub engines: &'a [&'a str],
    pub active: usize,
}

/// Lances de uma PV em SAN com numeração (`16...Dh5`, `17.Cf6+`, `gxf6`).
pub fn pv_tokens(position: &Chess, sans: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(sans.len());
    let mut number = position.fullmoves().get();
    let mut white = position.turn().is_white();
    for (i, san) in sans.iter().enumerate() {
        let mut tok = String::new();
        if white {
            let _ = write!(tok, "{number}.{san}");
        } else if i == 0 {
            let _ = write!(tok, "{number}...{san}");
        } else {
            tok.push_str(san);
        }
        out.push(tok);
        if !white {
            number += 1;
        }
        white = !white;
    }
    out
}

/// PV formatada em uma única linha (`16...Dh5 17.Cf6+ gxf6`).
#[cfg(test)]
pub fn format_pv(position: &Chess, sans: &[String]) -> String {
    pv_tokens(position, sans).join(" ")
}

/// Avaliação com cores: fundo = lado melhor, borda = tamanho da vantagem,
/// vermelho = mate. Mostra também o símbolo (`±`, `-+`...).
pub fn score_badge(ui: &mut egui::Ui, score: Score, big: bool) -> egui::Response {
    use crate::theme::eval::{
        BLACK_BG, BORDER, DARK_TEXT, EQUAL_BG, LIGHT_TEXT, MATE_BG, WHITE_BG,
    };
    let advantage = score.advantage();
    let (fill, text, border) = match advantage {
        Advantage::Equal => (EQUAL_BG, DARK_TEXT, BORDER[0]),
        Advantage::Mate(c) => {
            let bg = MATE_BG[usize::from(c.is_black())];
            (bg, LIGHT_TEXT, bg)
        }
        Advantage::Slight(c) | Advantage::Clear(c) | Advantage::Decisive(c) => {
            let level = match advantage {
                Advantage::Slight(_) => 0,
                Advantage::Clear(_) => 1,
                _ => 2,
            };
            if c.is_white() {
                (WHITE_BG[level], DARK_TEXT, BORDER[level])
            } else {
                (BLACK_BG[level], LIGHT_TEXT, BORDER[level])
            }
        }
    };
    let size = if big { 16.0 } else { 13.0 };
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.5, border))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{score:>6}"))
                        .monospace()
                        .strong()
                        .size(size)
                        .color(text),
                );
                ui.label(
                    RichText::new(advantage.symbol())
                        .size(size - 1.0)
                        .color(text),
                );
            });
        })
        .response
}

fn format_nps(nps: u64) -> String {
    if nps >= 1_000_000 {
        #[expect(clippy::cast_precision_loss, reason = "apenas exibição")]
        let m = nps as f64 / 1_000_000.0;
        format!("{m:.1} MN/s")
    } else {
        format!("{} kN/s", nps / 1000)
    }
}

/// Nome (ou seletor) da engine, ligar/parar, número de linhas e configuração.
fn header(
    ui: &mut egui::Ui,
    tr: &Strings,
    state: &PanelState<'_>,
    searching: bool,
) -> Option<EngineAction> {
    let analyzer = state.analyzer;
    let mut action = None;
    ui.horizontal(|ui| {
        let configured = state
            .engines
            .get(state.active)
            .copied()
            .unwrap_or("Stockfish");
        if state.engines.len() > 1 {
            // Troca rápida de engine; o nome informado pela engine fica na dica.
            let combo = egui::ComboBox::from_id_salt("engine_pick")
                .selected_text(RichText::new(configured).strong())
                .show_ui(ui, |ui| {
                    for (i, name) in state.engines.iter().enumerate() {
                        if ui.selectable_label(i == state.active, *name).clicked()
                            && i != state.active
                        {
                            action = Some(EngineAction::SelectEngine(i));
                        }
                    }
                });
            if let Some(a) = analyzer {
                combo.response.on_hover_text(a.engine_name());
            }
        } else {
            let name = analyzer.map_or(configured, Analyzer::engine_name);
            ui.label(RichText::new(name).strong());
        }
        let toggle = if searching { tr.stop } else { tr.analyze };
        if ui.button(toggle).clicked() {
            action = Some(EngineAction::ToggleAnalysis);
        }
        if let Some(a) = analyzer {
            let pv = a.settings().multipv;
            if ui
                .add_enabled(pv > 1, egui::Button::new("−"))
                .on_hover_text(tr.fewer_lines)
                .clicked()
            {
                action = Some(EngineAction::FewerLines);
            }
            ui.label((tr.line_count)(pv));
            if ui
                .add_enabled(pv < 10, egui::Button::new("+"))
                .on_hover_text(tr.more_lines)
                .clicked()
            {
                action = Some(EngineAction::MoreLines);
            }
            ui.label(format!("{} CPUs", a.settings().threads));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("⚙").on_hover_text(tr.configure_engine).clicked() {
                action = Some(EngineAction::OpenSettings);
            }
        });
    });

    action
}

pub fn show(ui: &mut egui::Ui, tr: &Strings, state: &PanelState<'_>) -> Option<EngineAction> {
    let (analyzer, starting, engine_error) = (state.analyzer, state.starting, state.error);
    let mut action = None;
    let searching = starting || analyzer.is_some_and(Analyzer::is_searching);

    if let Some(a) = header(ui, tr, state, searching) {
        action = Some(a);
    }

    if let Some(err) = engine_error {
        ui.colored_label(ui.visuals().error_fg_color, err);
    }

    let Some(analyzer) = analyzer else {
        if starting {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak(tr.engine_starting);
            });
        } else if engine_error.is_none() {
            ui.weak(tr.click_analyze);
        }
        return action;
    };

    let lines = analyzer.lines();
    if let Some(best) = lines.first() {
        ui.horizontal(|ui| {
            score_badge(ui, best.score, true);
            ui.separator();
            ui.label((tr.depth)(best.depth, best.seldepth.unwrap_or(best.depth)));
            if let Some(nps) = best.nps {
                ui.separator();
                ui.label(format_nps(nps));
            }
            if let Some(t) = best.time_ms {
                ui.separator();
                ui.label(format!("{}.{}s", t / 1000, (t % 1000) / 100));
            }
        });
    }
    ui.separator();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(pos) = analyzer.position() {
                for line in lines {
                    if let Some(moves) = line_ui(ui, tr, pos, line) {
                        action = Some(EngineAction::InsertLine(moves));
                    }
                }
            }
            if lines.is_empty() && searching {
                ui.spinner();
            }
        });
    action
}

/// Uma linha da engine. Clicar em um lance devolve a linha até ele (inclusive).
fn line_ui(
    ui: &mut egui::Ui,
    tr: &Strings,
    pos: &Chess,
    line: &AnalysisLine,
) -> Option<Vec<UciMove>> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        // Lances clicáveis, mas com o espaçamento de um texto corrido.
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.spacing_mut().button_padding = egui::vec2(2.0, 0.0);
        score_badge(ui, line.score, false);
        ui.label(RichText::new(format!("  d{}  ", line.depth)).weak());
        // `pv_san` pode ser mais curta que `pv` se algum lance for inválido.
        for (i, tok) in pv_tokens(pos, &line.pv_san).into_iter().enumerate() {
            let resp = ui
                .selectable_label(false, tok)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(tr.insert_line_hint);
            if resp.clicked() {
                clicked = Some(line.pv[..=i].to_vec());
            }
        }
    });
    ui.add_space(2.0);
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pv_numbering_from_black() {
        let pos: Chess =
            ic_core::fen::parse_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1")
                .unwrap();
        let sans: Vec<String> = ["e5", "Nf3", "Nc6"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        assert_eq!(format_pv(&pos, &sans), "1...e5 2.Nf3 Nc6");
    }
}
