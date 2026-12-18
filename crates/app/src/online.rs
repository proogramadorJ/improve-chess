//! Importação online em segundo plano.
//!
//! A busca roda em uma thread; a GUI acompanha o progresso por um canal e pode
//! cancelar a qualquer momento (o cancelamento vale ao fim do mês em download).
//! Com uma base aberta, a própria thread grava as partidas nela (conexão
//! própria; o SQLite em modo WAL permite à GUI continuar lendo).

use std::{
    ops::ControlFlow,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

use ic_core::Game;
use ic_db::{DbError, GameStore, Source};
use ic_import::{
    ImportError,
    chesscom::ChessCom,
    http::UreqClient,
    source::{FetchProgress, GameSource, UserGamesQuery},
};

/// Falha de uma importação.
#[derive(Debug)]
pub enum JobError {
    Import(ImportError),
    Db(DbError),
}

/// Resultado de uma importação concluída.
#[derive(Debug, Default)]
pub struct ImportReport {
    /// Partidas novas na base.
    pub added: usize,
    /// Partidas que já estavam na base.
    pub existing: usize,
    /// Partidas com erro no PGN (descartadas).
    pub skipped: usize,
    /// Partidas baixadas, quando não há base para gravá-las.
    pub games: Vec<Game>,
}

impl ImportReport {
    pub fn total(&self) -> usize {
        self.added + self.existing + self.games.len()
    }
}

enum Event {
    Progress(FetchProgress),
    Done(Result<ImportReport, JobError>),
}

/// Uma importação em andamento.
#[derive(Debug)]
pub struct ImportJob {
    pub username: String,
    pub progress: Option<FetchProgress>,
    rx: mpsc::Receiver<Event>,
    cancel: Arc<AtomicBool>,
}

/// Baixa, e grava na base em `db` (se houver), as partidas do Chess.com.
fn run_chess_com(
    query: &UserGamesQuery,
    db: Option<PathBuf>,
    progress: &mut dyn FnMut(FetchProgress) -> ControlFlow<()>,
) -> Result<ImportReport, JobError> {
    let api = ChessCom::new(UreqClient::new());
    let fetched = api
        .fetch_user_games(query, progress)
        .map_err(JobError::Import)?;
    let Some(path) = db else {
        return Ok(ImportReport {
            skipped: fetched.skipped,
            games: fetched.games,
            ..ImportReport::default()
        });
    };
    let mut store = GameStore::open(&path).map_err(JobError::Db)?;
    let outcome = store
        .insert_games(&fetched.games, Source::ChessCom)
        .map_err(JobError::Db)?;
    // A marca só vale para importações completas (sem filtro de ritmo);
    // senão a próxima "desde a última" pularia partidas dos outros ritmos.
    if query.time_classes.is_empty()
        && let Some(mark) = &fetched.latest
    {
        store
            .set_import_mark(Source::ChessCom, &query.username, mark)
            .map_err(JobError::Db)?;
    }
    Ok(ImportReport {
        added: outcome.added,
        existing: outcome.existing,
        skipped: fetched.skipped,
        games: Vec::new(),
    })
}

impl ImportJob {
    /// Começa a importar do Chess.com. `ctx` é acordado a cada evento.
    pub fn chess_com(query: UserGamesQuery, db: Option<PathBuf>, ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let username = query.username.trim().to_owned();
        let stop = Arc::clone(&cancel);
        std::thread::Builder::new()
            .name("chess.com import".into())
            .spawn(move || {
                let result = run_chess_com(&query, db, &mut |p| {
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

    /// Processa os eventos; devolve o resultado quando a importação termina.
    pub fn poll(&mut self) -> Option<Result<ImportReport, JobError>> {
        loop {
            match self.rx.try_recv() {
                Ok(Event::Progress(p)) => self.progress = Some(p),
                Ok(Event::Done(result)) => return Some(result),
                Err(mpsc::TryRecvError::Empty) => return None,
                // A thread morreu sem resposta (pânico ou falha ao iniciar).
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Some(Err(JobError::Import(ImportError::Network(
                        "import thread stopped".into(),
                    ))));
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
