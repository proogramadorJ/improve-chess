//! Janelas auxiliares: importar FEN, colar PGN, comentário e configuração da engine.

use std::{path::PathBuf, sync::mpsc};

use ic_engine::{EngineError, EngineId};

use crate::{config::AppConfig, i18n::Strings};

/// Estado das janelas abertas.
#[derive(Debug, Default)]
pub struct Dialogs {
    pub fen: Option<TextDialog>,
    pub pgn: Option<TextDialog>,
    pub comment: Option<TextDialog>,
    pub engine: Option<EngineDialog>,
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

/// Resultado da identificação da engine (feita em segundo plano).
#[derive(Debug)]
pub enum ProbeState {
    /// Nenhum executável para identificar.
    NoEngine,
    Running(mpsc::Receiver<Result<EngineId, EngineError>>),
    Done(EngineId),
    Failed(EngineError),
    /// A thread de identificação terminou sem responder.
    Interrupted,
}

/// Configuração da engine sendo editada.
#[derive(Debug)]
pub struct EngineDialog {
    pub path: String,
    pub threads: u32,
    pub hash_mb: u32,
    pub detected: Option<PathBuf>,
    /// Executável identificado (ou em identificação) em `probe`.
    probed: Option<PathBuf>,
    probe: ProbeState,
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
            probed: None,
            probe: ProbeState::NoEngine,
        }
    }

    /// Executável que será usado: o informado pelo usuário ou o detectado.
    fn effective_path(&self) -> Option<PathBuf> {
        let typed = self.path.trim();
        if typed.is_empty() {
            self.detected.clone()
        } else {
            Some(PathBuf::from(typed))
        }
    }

    /// Inicia a identificação se o executável mudou e recolhe o resultado.
    fn update_probe(&mut self, ctx: &egui::Context) {
        let target = self.effective_path();
        if target != self.probed {
            self.probed.clone_from(&target);
            self.probe = match target {
                None => ProbeState::NoEngine,
                Some(path) => {
                    let (tx, rx) = mpsc::channel();
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let result = ic_engine::probe::probe(&path);
                        // Se a janela já foi fechada o receptor não existe mais: tudo bem.
                        let _ = tx.send(result);
                        ctx.request_repaint();
                    });
                    ProbeState::Running(rx)
                }
            };
        }
        if let ProbeState::Running(rx) = &self.probe {
            match rx.try_recv() {
                Ok(Ok(id)) => self.probe = ProbeState::Done(id),
                Ok(Err(e)) => self.probe = ProbeState::Failed(e),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.probe = ProbeState::Interrupted;
                }
            }
        }
    }
}

pub enum EngineDialogOutcome {
    Open,
    Saved,
    Cancelled,
}

fn engine_id_rows(ui: &mut egui::Ui, tr: &Strings, probe: &ProbeState) {
    ui.label(tr.engine);
    match probe {
        ProbeState::NoEngine => {
            ui.weak("—");
        }
        ProbeState::Running(_) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak(tr.identifying);
            });
        }
        ProbeState::Done(id) => {
            let (name, _) = id.name_and_version();
            ui.label(egui::RichText::new(name).strong());
        }
        ProbeState::Failed(e) => {
            ui.colored_label(ui.visuals().error_fg_color, tr.engine_error(e));
        }
        ProbeState::Interrupted => {
            ui.colored_label(ui.visuals().error_fg_color, tr.probe_interrupted);
        }
    }
    ui.end_row();

    if let ProbeState::Done(id) = probe {
        ui.label(tr.version);
        match id.name_and_version().1 {
            Some(v) => ui.label(egui::RichText::new(v).strong()),
            None => ui.weak(tr.not_reported),
        };
        ui.end_row();

        if !id.author.is_empty() {
            ui.label(tr.author);
            ui.label(&id.author);
            ui.end_row();
        }
    }
}

pub fn engine_window(
    ctx: &egui::Context,
    tr: &Strings,
    dialog: &mut EngineDialog,
) -> EngineDialogOutcome {
    let mut outcome = EngineDialogOutcome::Open;
    let mut open = true;
    let max_threads =
        std::thread::available_parallelism().map_or(1, |n| u32::try_from(n.get()).unwrap_or(1));
    egui::Window::new(tr.engine_settings_title)
        .id(egui::Id::unique("engine_settings_window"))
        .open(&mut open)
        .collapsible(false)
        .default_width(480.0)
        .show(ctx, |ui| {
            let mut path_focused = false;
            egui::Grid::new("engine_cfg")
                .num_columns(2)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    ui.label(tr.executable);
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut dialog.path)
                                .hint_text(tr.executable_hint)
                                .desired_width(280.0),
                        );
                        path_focused = resp.has_focus();
                        if ui.button(tr.browse).clicked()
                            && let Some(p) = rfd::FileDialog::new()
                                .set_title(tr.stockfish_executable)
                                .pick_file()
                        {
                            dialog.path = p.display().to_string();
                        }
                    });
                    ui.end_row();

                    ui.label(tr.detected);
                    match &dialog.detected {
                        Some(p) => ui.label(p.display().to_string()),
                        None => ui.weak(tr.not_found_on_path),
                    };
                    ui.end_row();

                    engine_id_rows(ui, tr, &dialog.probe);

                    ui.label(tr.threads);
                    ui.add(egui::Slider::new(&mut dialog.threads, 1..=max_threads));
                    ui.end_row();

                    ui.label(tr.hash_mb);
                    ui.add(egui::Slider::new(&mut dialog.hash_mb, 16..=4096).logarithmic(true));
                    ui.end_row();
                });
            // Não identifica a cada tecla digitada: só quando o campo perde o foco.
            if !path_focused {
                dialog.update_probe(ui.ctx());
            }
            ui.hyperlink_to(
                tr.download_stockfish,
                "https://stockfishchess.org/download/",
            );
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr.save).clicked() {
                    outcome = EngineDialogOutcome::Saved;
                }
                if ui.button(tr.cancel).clicked() {
                    outcome = EngineDialogOutcome::Cancelled;
                }
            });
        });
    if !open {
        outcome = EngineDialogOutcome::Cancelled;
    }
    outcome
}
