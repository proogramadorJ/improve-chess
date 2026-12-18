//! Fontes e cores da interface.

use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily};

/// Família de fonte usada para desenhar as peças (glifos Unicode ♔♕♖♗♘♙).
pub const PIECE_FONT: &str = "pieces";

/// DejaVu Sans: contém os glifos de xadrez e símbolos de avaliação (±, ∓, ∞).
static DEJAVU_SANS: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans.ttf");

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "dejavu".into(),
        Arc::new(FontData::from_static(DEJAVU_SANS)),
    );
    fonts
        .families
        .insert(FontFamily::Name(PIECE_FONT.into()), vec!["dejavu".into()]);
    // Fallback para símbolos que a fonte padrão não possui.
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("dejavu".into());
    }
    ctx.set_fonts(fonts);
}

/// Paleta do tabuleiro (inspirada no tema "madeira" clássico).
pub mod board {
    use super::Color32;

    pub const LIGHT: Color32 = Color32::from_rgb(240, 217, 181);
    pub const DARK: Color32 = Color32::from_rgb(181, 136, 99);
    pub const FRAME: Color32 = Color32::from_rgb(110, 60, 35);
    pub const COORD: Color32 = Color32::from_rgb(235, 220, 200);
    pub const LAST_MOVE: Color32 = Color32::from_rgba_premultiplied(155, 170, 30, 110);
    pub const SELECTED: Color32 = Color32::from_rgba_premultiplied(20, 120, 60, 120);
    pub const LEGAL_DOT: Color32 = Color32::from_rgba_premultiplied(20, 60, 20, 90);
    pub const CHECK: Color32 = Color32::from_rgba_premultiplied(200, 30, 30, 150);
    pub const ARROW: Color32 = Color32::from_rgba_premultiplied(200, 40, 40, 170);
    pub const PROMOTION_DIM: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 110);
    pub const PROMOTION_SQUARE: Color32 = Color32::from_rgb(250, 245, 235);
    pub const PROMOTION_BG: Color32 = Color32::from_rgb(205, 205, 200);
    pub const PROMOTION_HOVER: Color32 = Color32::from_rgb(235, 150, 60);
}

/// Fundo do aviso temporário (importações, gravações).
pub const TOAST_BG: Color32 = Color32::from_rgb(46, 125, 50);

/// Cores da notação.
pub mod notation {
    use super::Color32;

    pub const COMMENT: Color32 = Color32::from_rgb(40, 90, 200);
    pub const VARIATION: Color32 = Color32::from_rgb(60, 110, 60);
    pub const CURRENT_BG: Color32 = Color32::from_rgb(20, 20, 20);
    pub const CURRENT_FG: Color32 = Color32::WHITE;
    /// Nome da abertura no cabeçalho.
    pub const OPENING: Color32 = Color32::from_rgb(150, 75, 20);
}
