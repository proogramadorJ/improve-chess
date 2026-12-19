//! Improve Chess — leitor e analisador de partidas de xadrez.

// Em builds release no Windows, não abre uma janela de console junto com a GUI.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
#[cfg(debug_assertions)]
mod dev_screenshot;
mod engine_download;
mod i18n;
mod library;
mod online;
mod theme;
mod ui;

use anyhow::Result;
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    // Um arquivo PGN pode ser passado na linha de comando: `improve-chess partida.pgn`.
    let initial_file = std::env::args_os().nth(1).map(std::path::PathBuf::from);

    // Ícone da janela (gerado por `assets/icon/make_icon.py`).
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon/icon-256.png"))
            .map_err(|e| tracing::warn!("invalid window icon: {e}"))
            .ok();
    let mut viewport = egui::ViewportBuilder::default()
        // No Wayland o ícone vem do arquivo .desktop com este id.
        .with_app_id("improve-chess");
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_title("Improve Chess")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Improve Chess",
        options,
        Box::new(move |cc| Ok(Box::new(app::ImproveChessApp::new(cc, initial_file)))),
    )
    .map_err(|e| anyhow::anyhow!("failed to start the UI: {e}"))
}
