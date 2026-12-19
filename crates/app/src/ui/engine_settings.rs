//! Janela "Engines": engines cadastradas, a que está em uso, opções gerais
//! (threads, hash) e as opções UCI que cada engine declara.

use std::{path::PathBuf, sync::mpsc};

use egui::RichText;
use ic_engine::{EngineError, EngineId, OptionKind, UciOption};

use crate::{
    config::{AppConfig, EngineEntry},
    i18n::Strings,
};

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

/// Configuração das engines sendo editada (só vale ao salvar).
#[derive(Debug)]
pub struct EngineDialog {
    pub engines: Vec<EngineEntry>,
    pub active: usize,
    pub threads: u32,
    pub hash_mb: u32,
    selected: usize,
    /// Texto do campo do executável da engine selecionada.
    path_text: String,
    detected: Option<PathBuf>,
    /// Executável identificado (ou em identificação) em `probe`.
    probed: Option<PathBuf>,
    probe: ProbeState,
}

pub enum EngineDialogOutcome {
    Open,
    Saved,
    Cancelled,
    /// Baixar o Stockfish oficial (a janela continua aberta).
    DownloadStockfish,
}

impl EngineDialog {
    pub fn from_config(cfg: &AppConfig) -> Self {
        let mut d = Self {
            engines: cfg.engines.clone(),
            active: cfg.active_engine,
            threads: cfg.engine_threads,
            hash_mb: cfg.engine_hash_mb,
            selected: cfg.active_engine,
            path_text: String::new(),
            detected: ic_engine::discovery::find_stockfish(),
            probed: None,
            probe: ProbeState::NoEngine,
        };
        // Sem engines cadastradas, já sugere o Stockfish encontrado no sistema.
        if d.engines.is_empty()
            && let Some(path) = d.detected.clone()
        {
            d.engines.push(EngineEntry::from_path(path));
            d.active = 0;
        }
        d.select(d.selected.min(d.engines.len().saturating_sub(1)));
        d
    }

    /// Acrescenta uma engine (ex.: recém-baixada) e a seleciona.
    pub fn add_engine(&mut self, entry: EngineEntry) {
        self.commit_path();
        self.engines.push(entry);
        self.select(self.engines.len() - 1);
    }

    fn select(&mut self, index: usize) {
        self.selected = index;
        self.path_text = self
            .engines
            .get(index)
            .map(|e| e.path.display().to_string())
            .unwrap_or_default();
    }

    /// Grava o texto do campo do executável na engine selecionada.
    fn commit_path(&mut self) {
        let text = self.path_text.trim();
        if let Some(e) = self.engines.get_mut(self.selected)
            && !text.is_empty()
        {
            e.path = PathBuf::from(text);
        }
    }

    fn remove_selected(&mut self) {
        if self.selected >= self.engines.len() {
            return;
        }
        self.engines.remove(self.selected);
        if self.active > self.selected || self.active >= self.engines.len() {
            self.active = self.active.saturating_sub(1);
        }
        self.select(self.selected.min(self.engines.len().saturating_sub(1)));
    }

    /// Inicia a identificação se o executável mudou e recolhe o resultado.
    fn update_probe(&mut self, ctx: &egui::Context) {
        let target = self.engines.get(self.selected).map(|e| e.path.clone());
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
            ui.label(RichText::new(name).strong());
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
            Some(v) => ui.label(RichText::new(v).strong()),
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

/// Editor de uma opção; devolve o novo valor se mudou.
fn option_editor(ui: &mut egui::Ui, opt: &UciOption, current: &str) -> Option<String> {
    match &opt.kind {
        OptionKind::Check { .. } => {
            let mut v = current.eq_ignore_ascii_case("true");
            ui.checkbox(&mut v, "").changed().then(|| v.to_string())
        }
        OptionKind::Spin { min, max, .. } => {
            let mut v: i64 = current.parse().unwrap_or(*min);
            ui.add(egui::DragValue::new(&mut v).range(*min..=*max))
                .changed()
                .then(|| v.to_string())
        }
        OptionKind::Combo { choices, .. } => {
            let mut picked = None;
            egui::ComboBox::from_id_salt(("uci_opt", &opt.name))
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for c in choices {
                        if ui.selectable_label(c == current, c).clicked() && c != current {
                            picked = Some(c.clone());
                        }
                    }
                });
            picked
        }
        OptionKind::Text { .. } => {
            let mut v = current.to_owned();
            ui.add(egui::TextEdit::singleline(&mut v).desired_width(240.0))
                .changed()
                .then_some(v)
        }
        OptionKind::Button => None,
    }
}

/// Opções UCI da engine selecionada (as que o app não controla).
fn options_ui(ui: &mut egui::Ui, tr: &Strings, entry: &mut EngineEntry, probe: &ProbeState) {
    ui.label(RichText::new(tr.uci_options).strong());
    let ProbeState::Done(id) = probe else {
        ui.weak(tr.options_after_probe);
        return;
    };
    let editable: Vec<&UciOption> = id
        .options
        .iter()
        .filter(|o| !o.is_managed() && o.kind != OptionKind::Button)
        .collect();
    if editable.is_empty() {
        ui.weak(tr.no_uci_options);
        return;
    }
    egui::ScrollArea::vertical()
        .max_height(260.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new("uci_options")
                .num_columns(2)
                .striped(true)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for opt in editable {
                        let default = opt.default_value().unwrap_or_default();
                        let current = entry
                            .options
                            .get(&opt.name)
                            .and_then(|v| opt.normalize(v))
                            .unwrap_or_else(|| default.clone());
                        let changed = current != default;
                        let label = RichText::new(&opt.name);
                        ui.label(if changed { label.strong() } else { label })
                            .on_hover_text((tr.option_default)(&default));
                        if let Some(v) = option_editor(ui, opt, &current) {
                            if v == default {
                                entry.options.remove(&opt.name);
                            } else {
                                entry.options.insert(opt.name.clone(), v);
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    if !entry.options.is_empty() && ui.button(tr.reset_options).clicked() {
        entry.options.clear();
    }
}

/// Lista de engines com os botões de adicionar/remover.
fn engine_list(ui: &mut egui::Ui, tr: &Strings, d: &mut EngineDialog) {
    ui.set_width(190.0);
    ui.label(RichText::new(tr.engines_list).strong());
    let mut pick = None;
    for (i, e) in d.engines.iter().enumerate() {
        let text = if i == d.active {
            format!("{}  ({})", e.name, tr.engine_in_use)
        } else {
            e.name.clone()
        };
        if ui.selectable_label(i == d.selected, text).clicked() {
            pick = Some(i);
        }
    }
    if let Some(i) = pick {
        d.commit_path();
        d.select(i);
    }
    ui.add_space(6.0);
    if ui.button(tr.add_engine).clicked()
        && let Some(path) = rfd::FileDialog::new().set_title(tr.add_engine).pick_file()
    {
        d.add_engine(EngineEntry::from_path(path));
    }
    if let Some(det) = d.detected.clone()
        && !d.engines.iter().any(|e| e.path == det)
        && ui
            .button(tr.add_detected)
            .on_hover_text(det.display().to_string())
            .clicked()
    {
        d.add_engine(EngineEntry::from_path(det));
    }
    if ui
        .add_enabled(!d.engines.is_empty(), egui::Button::new(tr.remove_engine))
        .clicked()
    {
        d.remove_selected();
    }
}

/// Dados da engine selecionada.
fn engine_details(ui: &mut egui::Ui, tr: &Strings, d: &mut EngineDialog) -> bool {
    let mut path_focused = false;
    let Some(entry) = d.engines.get_mut(d.selected) else {
        ui.weak(tr.no_engines);
        return false;
    };
    egui::Grid::new("engine_cfg")
        .num_columns(2)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr.engine_name);
            ui.add(egui::TextEdit::singleline(&mut entry.name).desired_width(240.0));
            ui.end_row();

            ui.label(tr.executable);
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut d.path_text)
                        .hint_text(tr.executable_hint)
                        .desired_width(240.0),
                );
                path_focused = resp.has_focus();
                if ui.button(tr.browse).clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .set_title(tr.stockfish_executable)
                        .pick_file()
                {
                    d.path_text = p.display().to_string();
                }
            });
            ui.end_row();

            engine_id_rows(ui, tr, &d.probe);
        });
    if d.selected == d.active {
        ui.label(RichText::new(tr.engine_in_use).weak());
    } else if ui.button(tr.use_engine).clicked() {
        d.active = d.selected;
    }
    ui.add_space(4.0);
    if let Some(entry) = d.engines.get_mut(d.selected) {
        options_ui(ui, tr, entry, &d.probe);
    }
    path_focused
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
        .default_width(680.0)
        .show(ctx, |ui| {
            egui::Grid::new("engine_general")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tr.threads);
                    ui.add(egui::Slider::new(&mut dialog.threads, 1..=max_threads));
                    ui.end_row();
                    ui.label(tr.hash_mb);
                    ui.add(egui::Slider::new(&mut dialog.hash_mb, 16..=4096).logarithmic(true));
                    ui.end_row();
                });
            ui.separator();
            let mut path_focused = false;
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| engine_list(ui, tr, dialog));
                ui.add_space(12.0);
                ui.vertical(|ui| path_focused = engine_details(ui, tr, dialog));
            });
            // Não identifica a cada tecla digitada: só quando o campo perde o foco.
            if !path_focused {
                dialog.commit_path();
                dialog.update_probe(ui.ctx());
            }
            ui.horizontal(|ui| {
                if ui.button(tr.download_stockfish_button).clicked() {
                    outcome = EngineDialogOutcome::DownloadStockfish;
                }
                ui.hyperlink_to(
                    tr.download_stockfish,
                    "https://stockfishchess.org/download/",
                );
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr.save).clicked() {
                    dialog.commit_path();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn dialog(names: &[&str], active: usize) -> EngineDialog {
        let mut cfg = AppConfig::default();
        cfg.engines = names
            .iter()
            .map(|n| EngineEntry::from_path(PathBuf::from(format!("/opt/{n}"))))
            .collect();
        cfg.active_engine = active;
        EngineDialog::from_config(&cfg)
    }

    #[test]
    fn removing_engines_keeps_the_active_one() {
        let mut d = dialog(&["stockfish", "lc0", "berserk"], 2);
        d.select(0);
        d.remove_selected();
        assert_eq!(d.engines[d.active].name, "Berserk");
        d.select(d.active);
        d.remove_selected();
        assert_eq!(d.active, 0);
        assert_eq!(d.engines.len(), 1);
        d.remove_selected();
        assert_eq!(d.engines.len(), 0);
    }
}
