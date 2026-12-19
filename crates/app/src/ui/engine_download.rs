//! Janela do download do Stockfish: confirmação (arquivo, tamanho, origem,
//! destino), progresso e resultado.

use egui::RichText;

use crate::{
    engine_download::{DownloadJob, SOURCE, Step},
    i18n::Strings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadAction {
    /// Baixar o pacote mostrado.
    Confirm,
    /// Interromper o download em andamento.
    Cancel,
    Close,
}

#[expect(clippy::cast_precision_loss, reason = "apenas exibição")]
fn megabytes(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

pub fn window(ctx: &egui::Context, tr: &Strings, job: &DownloadJob) -> Option<DownloadAction> {
    let mut action = None;
    let mut open = true;
    egui::Window::new(tr.download_title)
        .id(egui::Id::unique("stockfish_download"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(460.0)
        .show(ctx, |ui| match &job.step {
            Step::Checking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr.download_checking);
                });
            }
            Step::Confirm(r) => {
                ui.label((tr.download_question)(&r.version));
                ui.add_space(4.0);
                egui::Grid::new("download_info")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(tr.download_file);
                        ui.label(RichText::new(&r.asset).monospace());
                        ui.end_row();
                        ui.label(tr.download_size);
                        ui.label(format!("{:.0} MB", megabytes(r.size)));
                        ui.end_row();
                        ui.label(tr.download_source);
                        ui.label(SOURCE);
                        ui.end_row();
                        ui.label(tr.download_destination);
                        ui.label(job.engines_dir.display().to_string());
                        ui.end_row();
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .button(RichText::new(tr.download_confirm).strong())
                        .clicked()
                    {
                        action = Some(DownloadAction::Confirm);
                    }
                    if ui.button(tr.cancel).clicked() {
                        action = Some(DownloadAction::Close);
                    }
                });
            }
            Step::Downloading(r) => {
                let (got, total) = job.progress();
                let total = if total == 0 { r.size } else { total };
                ui.label((tr.downloading)(&r.asset));
                #[expect(clippy::cast_precision_loss, reason = "apenas exibição")]
                let fraction = if total > 0 {
                    got as f32 / total as f32
                } else {
                    0.0
                };
                ui.add(egui::ProgressBar::new(fraction).text(format!(
                    "{:.1} / {:.0} MB",
                    megabytes(got),
                    megabytes(total)
                )));
                if ui.button(tr.cancel).clicked() {
                    action = Some(DownloadAction::Cancel);
                }
            }
            Step::Installing => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr.download_installing);
                });
            }
            Step::Done(installed) => {
                ui.label((tr.download_done)(&installed.name));
                ui.label(RichText::new(installed.path.display().to_string()).weak());
                if ui.button(tr.ok).clicked() {
                    action = Some(DownloadAction::Close);
                }
            }
            Step::Failed(e) => {
                ui.colored_label(ui.visuals().error_fg_color, tr.download_error(e));
                ui.hyperlink_to(
                    tr.download_stockfish,
                    "https://stockfishchess.org/download/",
                );
                if ui.button(tr.ok).clicked() {
                    action = Some(DownloadAction::Close);
                }
            }
        });
    if !open {
        // Fechar a janela durante o download também o interrompe.
        action = Some(match job.step {
            Step::Downloading(_) => DownloadAction::Cancel,
            _ => DownloadAction::Close,
        });
    }
    action
}
