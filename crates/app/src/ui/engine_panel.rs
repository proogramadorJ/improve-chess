//! Painel da engine ("Kibitzer"): avaliação, profundidade, velocidade e linhas.

use std::fmt::Write as _;

use egui::RichText;
use ic_engine::{AnalysisLine, Analyzer};
use shakmaty::{Chess, Position};

/// Ação solicitada no painel da engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineAction {
    ToggleAnalysis,
    MoreLines,
    FewerLines,
    OpenSettings,
}

/// Formata uma PV em SAN com numeração (`16...Dh5 17.Cf6+ gxf6`).
pub fn format_pv(position: &Chess, sans: &[String]) -> String {
    let mut out = String::new();
    let mut number = position.fullmoves().get();
    let mut white = position.turn().is_white();
    for (i, san) in sans.iter().enumerate() {
        if !out.is_empty() {
            out.push(' ');
        }
        if white {
            let _ = write!(out, "{number}.{san}");
        } else if i == 0 {
            let _ = write!(out, "{number}...{san}");
        } else {
            out.push_str(san);
        }
        if !white {
            number += 1;
        }
        white = !white;
    }
    out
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
    analyzer: Option<&Analyzer>,
    engine_error: Option<&str>,
) -> Option<EngineAction> {
    let mut action = None;
    let searching = analyzer.is_some_and(Analyzer::is_searching);

    ui.horizontal(|ui| {
        let name = analyzer.map_or("Stockfish", Analyzer::engine_name);
        ui.label(RichText::new(name).strong());
        let toggle = if searching {
            "■ Parar"
        } else {
            "▶ Analisar"
        };
        if ui.button(toggle).clicked() {
            action = Some(EngineAction::ToggleAnalysis);
        }
        if let Some(a) = analyzer {
            let pv = a.settings().multipv;
            if ui
                .add_enabled(pv > 1, egui::Button::new("−"))
                .on_hover_text("Menos linhas")
                .clicked()
            {
                action = Some(EngineAction::FewerLines);
            }
            ui.label(format!("{pv} linha(s)"));
            if ui
                .add_enabled(pv < 10, egui::Button::new("+"))
                .on_hover_text("Mais linhas")
                .clicked()
            {
                action = Some(EngineAction::MoreLines);
            }
            ui.label(format!("{} CPUs", a.settings().threads));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("⚙").on_hover_text("Configurar engine").clicked() {
                action = Some(EngineAction::OpenSettings);
            }
        });
    });

    if let Some(err) = engine_error {
        ui.colored_label(ui.visuals().error_fg_color, err);
    }

    let Some(analyzer) = analyzer else {
        if engine_error.is_none() {
            ui.weak("Clique em “Analisar” para iniciar o Stockfish.");
        }
        return action;
    };

    let lines = analyzer.lines();
    if let Some(best) = lines.first() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(best.score.to_string()).strong().size(16.0));
            ui.separator();
            ui.label(format!(
                "Prof. {}/{}",
                best.depth,
                best.seldepth.unwrap_or(best.depth)
            ));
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
                    line_ui(ui, pos, line);
                }
            }
            if lines.is_empty() && searching {
                ui.spinner();
            }
        });
    action
}

fn line_ui(ui: &mut egui::Ui, pos: &Chess, line: &AnalysisLine) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!("{:>6}", line.score.to_string()))
                .monospace()
                .strong(),
        );
        ui.label(RichText::new(format!("d{}", line.depth)).weak());
        ui.label(format_pv(pos, &line.pv_san));
    });
    ui.add_space(2.0);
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
