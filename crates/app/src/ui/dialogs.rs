//! Janelas auxiliares: importar FEN, colar PGN, comentário e configuração da engine.

use std::path::PathBuf;

use crate::config::AppConfig;

/// Estado das janelas abertas.
#[derive(Debug, Default)]
pub struct Dialogs {
    pub fen: Option<TextDialog>,
    pub pgn: Option<TextDialog>,
    pub comment: Option<TextDialog>,
    pub engine: Option<EngineDialog>,
    pub game_list_open: bool,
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
pub fn text_window(
    ctx: &egui::Context,
    title: &str,
    hint: &str,
    multiline: bool,
    dialog: &mut TextDialog,
) -> TextOutcome {
    let mut outcome = TextOutcome::Open;
    let mut open = true;
    egui::Window::new(title)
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
                if ui.button("OK").clicked() {
                    outcome = TextOutcome::Confirmed(dialog.text.clone());
                }
                if ui.button("Cancelar").clicked() {
                    outcome = TextOutcome::Cancelled;
                }
            });
        });
    if !open {
        outcome = TextOutcome::Cancelled;
    }
    outcome
}

/// Configuração da engine sendo editada.
#[derive(Debug, Clone)]
pub struct EngineDialog {
    pub path: String,
    pub threads: u32,
    pub hash_mb: u32,
    pub detected: Option<PathBuf>,
}

impl EngineDialog {
    pub fn from_config(cfg: &AppConfig) -> Self {
        Self {
            path: cfg
                .engine_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            threads: cfg.engine_threads,
            hash_mb: cfg.engine_hash_mb,
            detected: ic_engine::discovery::find_stockfish(),
        }
    }
}

pub enum EngineDialogOutcome {
    Open,
    Saved,
    Cancelled,
}

pub fn engine_window(ctx: &egui::Context, dialog: &mut EngineDialog) -> EngineDialogOutcome {
    let mut outcome = EngineDialogOutcome::Open;
    let mut open = true;
    let max_threads =
        std::thread::available_parallelism().map_or(1, |n| u32::try_from(n.get()).unwrap_or(1));
    egui::Window::new("Configurar engine")
        .open(&mut open)
        .collapsible(false)
        .default_width(480.0)
        .show(ctx, |ui| {
            egui::Grid::new("engine_cfg")
                .num_columns(2)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Executável:");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut dialog.path)
                                .hint_text("vazio = detectar automaticamente")
                                .desired_width(280.0),
                        );
                        if ui.button("Procurar…").clicked()
                            && let Some(p) = rfd::FileDialog::new()
                                .set_title("Executável do Stockfish")
                                .pick_file()
                        {
                            dialog.path = p.display().to_string();
                        }
                    });
                    ui.end_row();

                    ui.label("Detectado:");
                    match &dialog.detected {
                        Some(p) => ui.label(p.display().to_string()),
                        None => ui.weak("Stockfish não encontrado no PATH"),
                    };
                    ui.end_row();

                    ui.label("Threads:");
                    ui.add(egui::Slider::new(&mut dialog.threads, 1..=max_threads));
                    ui.end_row();

                    ui.label("Hash (MB):");
                    ui.add(egui::Slider::new(&mut dialog.hash_mb, 16..=4096).logarithmic(true));
                    ui.end_row();
                });
            ui.hyperlink_to("Baixar o Stockfish", "https://stockfishchess.org/download/");
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Salvar").clicked() {
                    outcome = EngineDialogOutcome::Saved;
                }
                if ui.button("Cancelar").clicked() {
                    outcome = EngineDialogOutcome::Cancelled;
                }
            });
        });
    if !open {
        outcome = EngineDialogOutcome::Cancelled;
    }
    outcome
}
