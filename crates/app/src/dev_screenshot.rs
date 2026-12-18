//! Captura de tela para desenvolvimento (apenas builds de debug).
//!
//! `IC_SCREENSHOT=/caminho/saida.ppm cargo run -- partida.pgn` abre o app,
//! aguarda alguns frames, grava a janela em PPM e fecha. Útil para revisar a
//! interface em ambientes sem ferramenta de captura (ex.: Wayland, CI).
//! `IC_SCREENSHOT_WAIT=5` espera também 5 segundos (ex.: importação pela rede).

use std::{
    io::Write as _,
    path::PathBuf,
    time::{Duration, Instant},
};

/// Frames a aguardar antes de capturar (layout e fontes estabilizados).
const WARMUP_FRAMES: u32 = 30;

#[derive(Debug)]
pub struct DevScreenshot {
    path: PathBuf,
    frames: u32,
    requested: bool,
    not_before: Instant,
}

impl DevScreenshot {
    pub fn from_env() -> Option<Self> {
        std::env::var_os("IC_SCREENSHOT").map(|p| Self {
            path: PathBuf::from(p),
            frames: 0,
            requested: false,
            not_before: Instant::now()
                + Duration::from_secs(
                    std::env::var("IC_SCREENSHOT_WAIT")
                        .ok()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0),
                ),
        })
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        ctx.request_repaint();
        if self.requested || self.frames < WARMUP_FRAMES || Instant::now() < self.not_before {
            return;
        }
        self.requested = true;
        let path = self.path.clone();
        let ctx2 = ctx.clone();
        ctx.request_screenshot(move |image| {
            let [w, h] = image.resolution();
            let mut data = Vec::with_capacity(w * h * 3 + 32);
            let _ = write!(data, "P6\n{w} {h}\n255\n");
            for px in image.pixels() {
                data.extend_from_slice(&[px.r(), px.g(), px.b()]);
            }
            match std::fs::write(&path, data) {
                Ok(()) => tracing::info!("screenshot saved to {}", path.display()),
                Err(e) => tracing::error!("could not save screenshot: {e}"),
            }
            ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
        });
    }
}
