//! Coleções de partidas: arquivo PGN aberto, base do usuário, importações e
//! gravação das edições.
//!
//! Regras:
//! - Abrir um PGN apenas o exibe (memória); "Importar PGN para a minha base"
//!   grava as partidas na base.
//! - Partidas da base (`game_db_id`) são salvas automaticamente ao trocar de
//!   partida e ao fechar o app, se tiverem mudado.

use std::{path::Path, time::Instant};

use ic_core::Game;
use ic_db::Source;
use ic_import::pgn::{self, ParsedGames};

use super::ImproveChessApp;
use crate::{
    library::Library,
    online::{ImportJob, ImportReport, JobError},
    ui::{
        accounts,
        online_import::{self, ChessComAction, ChessComDialog, ImportStatus},
    },
};

impl ImproveChessApp {
    /// Mensagem na barra de status e em destaque no canto da janela.
    pub(super) fn notify(&mut self, message: String) {
        self.toast = Some((message.clone(), Instant::now()));
        self.status = Some(message);
    }

    /// Carrega uma partida da coleção (com o id, se vier da base).
    fn set_loaded_game(&mut self, game: Game, db_id: Option<i64>) {
        self.set_game(game);
        self.game_db_id = db_id;
        self.saved_pgn = db_id
            .map(|_| pgn::write_pgn(&self.game))
            .unwrap_or_default();
    }

    /// Guarda as edições da partida atual na coleção e, se for da base, nela.
    pub(super) fn store_current_game(&mut self) {
        if let Some(i) = self.game_index {
            self.library.update(i, &self.game);
        }
        self.persist_current_game();
    }

    /// Grava a partida atual na base, se ela veio de lá e mudou.
    pub(super) fn persist_current_game(&mut self) {
        let (Some(id), Some(store)) = (self.game_db_id, &mut self.store) else {
            return;
        };
        let text = pgn::write_pgn(&self.game);
        if text == self.saved_pgn {
            return;
        }
        match store.update_game(id, &self.game) {
            Ok(()) => self.saved_pgn = text,
            Err(e) => self.status = Some(self.config.language.strings().db_error(&e)),
        }
    }

    pub(super) fn select_game(&mut self, index: usize) {
        if Some(index) == self.game_index {
            return;
        }
        self.store_current_game();
        match self.library.game(index, self.store.as_ref()) {
            Ok(Some((game, id))) => {
                self.game_index = Some(index);
                self.set_loaded_game(game, id);
                if let Some(key) = self.library.focus {
                    self.go_to_position(key);
                }
            }
            Ok(None) => {}
            Err(e) => self.status = Some(self.tr().db_error(&e)),
        }
    }

    pub(super) fn step_game(&mut self, delta: isize) {
        // Sem partida da coleção aberta, "próxima" começa pela primeira.
        let Some(i) = self.game_index else {
            if delta > 0 && !self.library.is_empty() {
                self.select_game(0);
            }
            return;
        };
        if let Some(next) = i
            .checked_add_signed(delta)
            .filter(|n| *n < self.library.len())
        {
            self.select_game(next);
        }
    }

    // ------------------------------------------------------------ arquivos

    pub(super) fn apply_parsed(&mut self, parsed: ParsedGames, name: String) {
        let failed = parsed.errors.len();
        self.show_file_games(parsed.games, failed, name, parsed.errors.first());
    }

    /// Exibe partidas de um arquivo (sem gravar na base).
    fn show_file_games(
        &mut self,
        games: Vec<Game>,
        failed: usize,
        name: String,
        first_error: Option<&ic_import::ImportError>,
    ) {
        let ok = games.len();
        if ok == 0 {
            let tr = self.tr();
            self.status = Some(match first_error {
                Some(e) => (tr.no_valid_games)(&tr.import_error(e)),
                None => tr.no_games_found.to_owned(),
            });
            return;
        }
        self.store_current_game();
        self.library = Library::from_games(name, games);
        self.game_index = None;
        self.select_game(0);
        self.dialogs.game_list_open = ok > 1;
        let tr = self.tr();
        self.status = Some(if failed > 0 {
            (tr.games_loaded_with_errors)(ok, failed)
        } else {
            (tr.games_loaded)(ok)
        });
    }

    fn read_pgn_file(&mut self, path: &Path) -> Option<ParsedGames> {
        let result = std::fs::File::open(path)
            .map_err(ic_import::ImportError::from)
            .and_then(|f| pgn::read_pgn(std::io::BufReader::new(f)));
        if let Some(dir) = path.parent() {
            self.config.last_dir = Some(dir.to_path_buf());
            self.save_config();
        }
        match result {
            Ok(parsed) => Some(parsed),
            Err(e) => {
                let tr = self.tr();
                self.status = Some((tr.open_failed)(
                    &path.display().to_string(),
                    &tr.import_error(&e),
                ));
                None
            }
        }
    }

    pub(super) fn load_pgn_file(&mut self, path: &Path) {
        if let Some(parsed) = self.read_pgn_file(path) {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            self.apply_parsed(parsed, name);
        }
    }

    fn pick_pgn_file(&self) -> Option<std::path::PathBuf> {
        let mut dlg = rfd::FileDialog::new()
            .set_title(self.tr().tb_open_hint)
            .add_filter("PGN", &["pgn", "PGN"]);
        if let Some(dir) = &self.config.last_dir {
            dlg = dlg.set_directory(dir);
        }
        dlg.pick_file()
    }

    pub(super) fn open_pgn_dialog(&mut self) {
        if let Some(path) = self.pick_pgn_file() {
            self.load_pgn_file(&path);
        }
    }

    // ---------------------------------------------------------------- base

    /// Abre a lista com as partidas da base.
    pub(super) fn open_my_database(&mut self) {
        let Some(store) = &self.store else {
            self.status.clone_from(&self.db_open_error);
            return;
        };
        match store.summaries() {
            Ok(summaries) => {
                self.store_current_game();
                self.library = Library::from_store(self.tr().my_database.to_owned(), summaries);
                // A partida aberta continua; se for da base, fica marcada na lista.
                self.game_index = self.game_db_id.and_then(|id| self.library.index_of(id));
                self.dialogs.game_list_open = true;
            }
            Err(e) => self.status = Some(self.tr().db_error(&e)),
        }
    }

    /// Grava a partida atual na base (ou as alterações, se já estiver lá).
    pub(super) fn save_current_to_db(&mut self) {
        if self.game_db_id.is_some() {
            self.persist_current_game();
            self.notify(self.tr().game_saved_to_db.to_owned());
            return;
        }
        let from_file = self.game_index.is_some() && !self.library.is_store();
        let source = if from_file {
            Source::Pgn
        } else {
            Source::Manual
        };
        let Some(store) = &mut self.store else { return };
        match store.insert_games(std::slice::from_ref(&self.game), source) {
            Ok(outcome) => {
                self.game_db_id = outcome.ids.first().copied();
                self.saved_pgn = pgn::write_pgn(&self.game);
                // Já existia: as edições feitas aqui valem para a cópia da base.
                self.persist_current_game();
                let tr = self.tr();
                let msg = if outcome.added > 0 {
                    tr.game_saved_to_db
                } else {
                    tr.game_already_in_db
                };
                self.notify(msg.to_owned());
                if self.library.is_store() {
                    self.open_my_database();
                }
            }
            Err(e) => self.status = Some(self.tr().db_error(&e)),
        }
    }

    /// Grava partidas na base e abre a lista dela.
    fn import_games_to_db(&mut self, games: &[Game], skipped: usize) {
        let Some(store) = &mut self.store else { return };
        match store.insert_games(games, Source::Pgn) {
            Ok(outcome) => {
                self.report_import(&ImportReport {
                    added: outcome.added,
                    existing: outcome.existing,
                    skipped,
                    games: Vec::new(),
                });
                self.open_my_database();
            }
            Err(e) => self.status = Some(self.tr().db_error(&e)),
        }
    }

    fn report_import(&mut self, report: &ImportReport) {
        let tr = self.tr();
        let mut msg = (tr.import_report)(report.added, report.existing);
        if report.skipped > 0 {
            msg = format!("{msg} {}", (tr.import_skipped)(report.skipped));
        }
        self.notify(msg);
    }

    pub(super) fn import_pgn_to_db_dialog(&mut self) {
        let Some(path) = self.pick_pgn_file() else {
            return;
        };
        if let Some(parsed) = self.read_pgn_file(&path) {
            if parsed.games.is_empty() {
                let tr = self.tr();
                self.status = Some(parsed.errors.first().map_or_else(
                    || tr.no_games_found.to_owned(),
                    |e| (tr.no_valid_games)(&tr.import_error(e)),
                ));
                return;
            }
            self.import_games_to_db(&parsed.games, parsed.errors.len());
        }
    }

    /// Grava na base todas as partidas do arquivo aberto.
    pub(super) fn add_library_to_db(&mut self) {
        self.store_current_game();
        if let Some(games) = self.library.file_games().map(<[Game]>::to_vec) {
            self.import_games_to_db(&games, 0);
        }
    }

    // ---------------------------------------------------- importação online

    pub(super) fn open_chess_com_dialog(&mut self) {
        if self.dialogs.chess_com.is_none() {
            let first = self.config.profile.chess_com.first().map(String::as_str);
            self.dialogs.chess_com = Some(ChessComDialog::new(first));
        }
    }

    pub(super) fn start_chess_com_import(&mut self, ctx: &egui::Context) {
        if self.import_job.is_some() {
            return;
        }
        let Some(d) = &mut self.dialogs.chess_com else {
            return;
        };
        d.error = None;
        let db = self.store.as_ref().and(self.db_path.clone());
        self.import_job = Some(ImportJob::chess_com(d.query(), db, ctx.clone()));
    }

    pub(super) fn poll_import(&mut self) {
        let Some(job) = &mut self.import_job else {
            return;
        };
        let Some(result) = job.poll() else {
            return;
        };
        let username = job.username.clone();
        self.import_job = None;
        let tr = self.tr();
        let error = match result {
            Ok(report) if report.total() == 0 => Some(tr.import_no_games.to_owned()),
            Ok(report) if !report.games.is_empty() => {
                // Sem base: só exibe as partidas baixadas.
                self.dialogs.chess_com = None;
                let name = format!("Chess.com: {username}");
                let count = report.games.len();
                self.show_file_games(report.games, report.skipped, name, None);
                self.notify((tr.games_loaded)(count));
                None
            }
            Ok(report) => {
                self.dialogs.chess_com = None;
                self.report_import(&report);
                self.open_my_database();
                None
            }
            Err(JobError::Import(ic_import::ImportError::Cancelled)) => {
                self.status = Some(tr.import_cancelled.to_owned());
                None
            }
            Err(JobError::Import(e)) => Some(tr.import_error(&e)),
            Err(JobError::Db(e)) => Some(tr.db_error(&e)),
        };
        if let Some(msg) = error {
            match &mut self.dialogs.chess_com {
                Some(d) => d.error = Some(msg),
                None => self.status = Some(msg),
            }
        }
    }

    pub(super) fn show_chess_com_dialog(&mut self, ctx: &egui::Context) {
        let tr = self.tr();
        let Some(d) = &mut self.dialogs.chess_com else {
            return;
        };
        // Marca da última importação do usuário digitado (importação incremental).
        if let Some(user) = d.mark_needed() {
            let mark = self
                .store
                .as_ref()
                .and_then(|s| s.import_mark(Source::ChessCom, &user).ok().flatten());
            d.set_mark(user, mark);
        }
        let status = self
            .import_job
            .as_ref()
            .map_or(ImportStatus::Idle, |j| ImportStatus::Running(j.progress));
        let action = online_import::window(ctx, tr, d, &self.config.profile.chess_com, status);
        match action {
            Some(ChessComAction::Start) => self.start_chess_com_import(ctx),
            Some(ChessComAction::Cancel) => {
                if let Some(job) = &self.import_job {
                    job.cancel();
                }
            }
            Some(ChessComAction::Close) => self.dialogs.chess_com = None,
            Some(ChessComAction::AddAccount) => {
                let user = d.username.clone();
                if accounts::add_unique(&mut self.config.profile.chess_com, &user) {
                    self.save_config();
                }
            }
            None => {}
        }
    }

    /// Aviso temporário no canto inferior direito (some sozinho ou ao clicar).
    pub(super) fn show_toast(&mut self, ctx: &egui::Context) {
        const DURATION: std::time::Duration = std::time::Duration::from_secs(10);
        let Some((message, since)) = &self.toast else {
            return;
        };
        let age = since.elapsed();
        if age >= DURATION {
            self.toast = None;
            return;
        }
        let response = egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -36.0])
            .order(egui::Order::Foreground)
            .sense(egui::Sense::click())
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(crate::theme::TOAST_BG)
                    .show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.label(
                            egui::RichText::new(message.as_str())
                                .color(egui::Color32::WHITE)
                                .size(15.0),
                        );
                    });
            })
            .response;
        if response.clicked() {
            self.toast = None;
        }
        ctx.request_repaint_after(DURATION.saturating_sub(age));
    }
}
