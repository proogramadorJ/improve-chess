//! Janelas auxiliares: importar FEN, colar PGN e comentário.

use crate::i18n::Strings;

/// Estado das janelas abertas.
#[derive(Debug, Default)]
pub struct Dialogs {
    pub fen: Option<TextDialog>,
    pub pgn: Option<TextDialog>,
    pub comment: Option<TextDialog>,
    pub engine: Option<super::engine_settings::EngineDialog>,
    pub game_list_open: bool,
    pub chess_com: Option<super::online_import::ChessComDialog>,
    pub accounts_open: bool,
    pub accounts: super::accounts::AccountsDialog,
}

#[derive(Debug, Default)]
pub struct TextDialog {
    pub text: String,
    pub error: Option<String>,
}

impl TextDialog {
    pub fn with_text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: None,
        }
    }
}

/// Resultado de uma janela de texto.
pub enum TextOutcome {
    Open,
    Confirmed(String),
    Cancelled,
}

/// Janela modal genérica com um campo de texto.
///
/// `key` identifica a janela de forma estável (o título muda com o idioma).
pub fn text_window(
    ctx: &egui::Context,
    tr: &Strings,
    key: &'static str,
    title: &str,
    hint: &str,
    multiline: bool,
    dialog: &mut TextDialog,
) -> TextOutcome {
    let mut outcome = TextOutcome::Open;
    let mut open = true;
    egui::Window::new(title)
        .id(egui::Id::unique(("text_dialog", key)))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(520.0)
        .show(ctx, |ui| {
            let edit = if multiline {
                egui::TextEdit::multiline(&mut dialog.text).desired_rows(12)
            } else {
                egui::TextEdit::singleline(&mut dialog.text)
            };
            let resp = ui.add(
                edit.hint_text(hint)
                    .desired_width(f32::INFINITY)
                    .code_editor(),
            );
            if !multiline && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                outcome = TextOutcome::Confirmed(dialog.text.clone());
            }
            if let Some(err) = &dialog.error {
                ui.colored_label(ui.visuals().error_fg_color, err);
            }
            ui.horizontal(|ui| {
                if ui.button(tr.ok).clicked() {
                    outcome = TextOutcome::Confirmed(dialog.text.clone());
                }
                if ui.button(tr.cancel).clicked() {
                    outcome = TextOutcome::Cancelled;
                }
            });
        });
    if !open {
        outcome = TextOutcome::Cancelled;
    }
    outcome
}
