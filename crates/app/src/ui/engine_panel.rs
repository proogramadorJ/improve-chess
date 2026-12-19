//! Painel da engine ("Kibitzer"): avaliação, profundidade, velocidade e linhas.

use std::fmt::Write as _;

use egui::RichText;
use ic_engine::{AnalysisLine, Analyzer};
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

fn format_nps(nps: u64) -> String {
    if nps >= 1_000_000 {
        #[expect(clippy::cast_precision_loss, reason = "apenas exibição")]
        let m = nps as f64 / 1_000_000.0;
        format!("{m:.1} MN/s")
    } else {
        format!("{} kN/s", nps / 1000)
    }
}

pub fn show(
    ui: &mut egui::Ui,
    tr: &Strings,
    analyzer: Option<&Analyzer>,
    starting: bool,
    engine_error: Option<&str>,
) -> Option<EngineAction> {
    let mut action = None;
    let searching = starting || analyzer.is_some_and(Analyzer::is_searching);

    ui.horizontal(|ui| {
        let name = analyzer.map_or("Stockfish", Analyzer::engine_name);
        ui.label(RichText::new(name).strong());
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
            ui.label(RichText::new(best.score.to_string()).strong().size(16.0));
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
        ui.label(
            RichText::new(format!("{:>6}", line.score.to_string()))
                .monospace()
                .strong(),
        );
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
