//! Importação online em segundo plano.
//!
//! A busca roda em uma thread; a GUI acompanha o progresso por um canal e pode
//! cancelar a qualquer momento (o cancelamento vale ao fim do mês em download).

use std::{
    ops::ControlFlow,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

use ic_import::{
    ImportError,
    chesscom::ChessCom,
    http::UreqClient,
    source::{FetchProgress, FetchedGames, GameSource, UserGamesQuery},
};

enum Event {
    Progress(FetchProgress),
    Done(Result<FetchedGames, ImportError>),
}

/// Uma importação em andamento.
#[derive(Debug)]
pub struct ImportJob {
    pub username: String,
    pub progress: Option<FetchProgress>,
    rx: mpsc::Receiver<Event>,
    cancel: Arc<AtomicBool>,
}

impl ImportJob {
    /// Começa a baixar as partidas do Chess.com. `ctx` é acordado a cada evento.
    pub fn chess_com(query: UserGamesQuery, ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let username = query.username.trim().to_owned();
        let stop = Arc::clone(&cancel);
        std::thread::Builder::new()
            .name("chess.com import".into())
            .spawn(move || {
                let api = ChessCom::new(UreqClient::new());
                let result = api.fetch_user_games(&query, &mut |p| {
                    let _ = tx.send(Event::Progress(p));
                    ctx.request_repaint();
                    if stop.load(Ordering::Relaxed) {
                        ControlFlow::Break(())
                    } else {
                        ControlFlow::Continue(())
                    }
                });
                let _ = tx.send(Event::Done(result));
                ctx.request_repaint();
            })
            .map_or_else(
                |e| tracing::error!("could not start import thread: {e}"),
                drop,
            );
        Self {
            username,
            progress: None,
            rx,
            cancel,
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Processa os eventos; devolve o resultado quando a busca termina.
    pub fn poll(&mut self) -> Option<Result<FetchedGames, ImportError>> {
        loop {
            match self.rx.try_recv() {
                Ok(Event::Progress(p)) => self.progress = Some(p),
                Ok(Event::Done(result)) => return Some(result),
                Err(mpsc::TryRecvError::Empty) => return None,
                // A thread morreu sem resposta (pânico ou falha ao iniciar).
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Some(Err(ImportError::Network("import thread stopped".into())));
                }
            }
        }
    }
}

impl Drop for ImportJob {
    fn drop(&mut self) {
        self.cancel();
    }
}
