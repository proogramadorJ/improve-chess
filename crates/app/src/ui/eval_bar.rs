//! Barra de avaliação vertical exibida ao lado do tabuleiro.
//!
//! A parte branca cresce conforme a vantagem das brancas. A proporção usa a
//! probabilidade de vitória estimada a partir dos centipeões (curva logística),
//! então ±1 peão move bastante a barra e ±10 peões quase a enchem.

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, pos2};
use ic_engine::Score;

use crate::i18n::Strings;

/// Constante da curva logística (a mesma usada pelo Lichess para "win%").
const LOGISTIC_K: f64 = 0.003_682_08;

const WHITE: Color32 = Color32::from_rgb(242, 242, 242);
const BLACK: Color32 = Color32::from_rgb(48, 48, 48);
const BORDER: Color32 = Color32::from_rgb(90, 90, 90);
const MIDLINE: Color32 = Color32::from_rgba_premultiplied(200, 60, 60, 160);

/// Avaliação a exibir: score do ponto de vista das brancas e profundidade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evaluation {
    pub score: Score,
    pub depth: u32,
}

/// Fração da barra (0.0–1.0) que pertence às brancas.
pub fn white_share(score: Score) -> f32 {
    match score {
        Score::Mate(m) if m > 0 => 1.0,
        Score::Mate(m) if m < 0 => 0.0,
        // `mate 0`: o lado a jogar já levou mate; a engine não costuma enviar.
        Score::Mate(_) => 0.5,
        Score::Cp(cp) => {
            let win = 2.0 / (1.0 + (-LOGISTIC_K * f64::from(cp)).exp()) - 1.0;
            #[expect(clippy::cast_possible_truncation, reason = "valor em 0..1")]
            let share = f64::midpoint(1.0, win) as f32;
            share
        }
    }
}

/// Texto curto escrito na barra (sem sinal: a posição na barra indica o lado).
pub fn short_label(score: Score) -> String {
    match score {
        Score::Mate(m) => format!("M{}", m.unsigned_abs()),
        Score::Cp(cp) => {
            let abs = cp.unsigned_abs();
            if abs >= 1000 {
                format!("{}", abs / 100)
            } else {
                format!("{}.{}", abs / 100, (abs % 100) / 10)
            }
        }
    }
}

/// `true` se a avaliação favorece as brancas (ou é igual).
fn white_ahead(score: Score) -> bool {
    match score {
        Score::Cp(cp) => cp >= 0,
        Score::Mate(m) => m > 0,
    }
}

/// Desenha a barra no retângulo dado. `flipped`: brancas no topo.
pub fn show(
    ui: &mut egui::Ui,
    tr: &Strings,
    rect: Rect,
    evaluation: Option<Evaluation>,
    flipped: bool,
) {
    let response = ui.allocate_rect(rect, Sense::hover());
    let target = evaluation.map_or(0.5, |e| white_share(e.score));
    // Transição suave entre avaliações.
    let share = ui
        .ctx()
        .animate_value_with_time(response.id.with("share"), target, 0.25)
        .clamp(0.0, 1.0);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, BLACK);
    let white_h = rect.height() * share;
    let white_rect = if flipped {
        Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + white_h))
    } else {
        Rect::from_min_max(pos2(rect.min.x, rect.max.y - white_h), rect.max)
    };
    painter.rect_filled(white_rect, 2.0, WHITE);
    painter.line_segment(
        [
            pos2(rect.min.x, rect.center().y),
            pos2(rect.max.x, rect.center().y),
        ],
        Stroke::new(1.0, MIDLINE),
    );
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);

    if let Some(e) = evaluation {
        // O número fica na ponta do lado que está melhor, como no Lichess.
        let ahead_white = white_ahead(e.score);
        let at_bottom = ahead_white != flipped;
        let pad = 4.0;
        let (pos, anchor) = if at_bottom {
            (
                pos2(rect.center().x, rect.max.y - pad),
                Align2::CENTER_BOTTOM,
            )
        } else {
            (pos2(rect.center().x, rect.min.y + pad), Align2::CENTER_TOP)
        };
        let color = if ahead_white { BLACK } else { WHITE };
        let font = FontId::proportional((rect.width() * 0.42).clamp(9.0, 14.0));
        painter.text(pos, anchor, short_label(e.score), font, color);

        response.on_hover_text((tr.eval_bar_hint)(&e.score.to_string(), e.depth));
    } else {
        response.on_hover_text(tr.eval_bar_no_analysis);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_is_monotonic_and_symmetric() {
        assert!((white_share(Score::Cp(0)) - 0.5).abs() < 1e-6);
        let plus = white_share(Score::Cp(150));
        let minus = white_share(Score::Cp(-150));
        assert!(plus > 0.5 && minus < 0.5);
        assert!((plus + minus - 1.0).abs() < 1e-5);
        assert!(white_share(Score::Cp(300)) > plus);
        assert!(white_share(Score::Cp(2000)) > 0.99);
    }

    #[test]
    fn mate_fills_the_bar() {
        assert!((white_share(Score::Mate(3)) - 1.0).abs() < f32::EPSILON);
        assert!(white_share(Score::Mate(-2)).abs() < f32::EPSILON);
    }

    #[test]
    fn labels() {
        assert_eq!(short_label(Score::Cp(35)), "0.3");
        assert_eq!(short_label(Score::Cp(-120)), "1.2");
        assert_eq!(short_label(Score::Cp(1534)), "15");
        assert_eq!(short_label(Score::Mate(-4)), "M4");
    }
}
