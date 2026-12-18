//! Estado principal do aplicativo e layout das janelas.
//!
//! Layout inspirado no ChessBase Reader:
//! ```text
//! ┌──────────── menu + barra de ferramentas ────────────┐
//! │                        │  Notação (cabeçalho+lances)  │
//! │       Tabuleiro        │  Barra de anotações          │
//! │                        ├──────────────────────────────┤
//! │                        │  Engine (Kibitzer)           │
//! └────────────────── barra de status (FEN) ─────────────┘
//! ```

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use egui::{Key, KeyboardShortcut, Modifiers};
use ic_core::{
    Game, NodeId, Opening,
    opening_book::{game_opening, opening_at},
};
use ic_engine::{Analyzer, EngineError, EngineProcess};
use ic_import::pgn::{self, ParsedGames};
use shakmaty::{Move, uci::UciMove};

use crate::{
    config::AppConfig,
    i18n::{Language, Strings},
    online::ImportJob,
    theme,
    ui::{
        accounts,
        board::{self, Arrow, BoardState},
        dialogs::{self, Dialogs, EngineDialog, EngineDialogOutcome, TextDialog, TextOutcome},
        engine_panel::{self, EngineAction},
        eval_bar::{self, Evaluation},
        game_list::{self, GameListState},
        notation::{self, NotationAction},
        online_import::{self, ChessComAction, ChessComDialog, ImportStatus},
    },
};

const SHORTCUT_OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SHORTCUT_SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const SHORTCUT_NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);

#[derive(Debug)]
pub struct ImproveChessApp {
    config: AppConfig,
    config_path: Option<PathBuf>,

    /// Partidas do último PGN carregado.
    database: Vec<Game>,
    database_name: String,
    /// Abertura de cada partida do banco (pela base de aberturas), em cache.
    database_openings: Vec<Opening>,
    game_index: Option<usize>,
    list: GameListState,
    /// Importação online em andamento.
    import_job: Option<ImportJob>,

    game: Game,
    current: NodeId,
    scroll_to_current: bool,
    board: BoardState,

    analyzer: Option<Analyzer>,
    analysis_on: bool,
    engine_error: Option<EngineError>,

    dialogs: Dialogs,
    status: Option<String>,
    window_title: String,
    #[cfg(debug_assertions)]
    dev_screenshot: Option<crate::dev_screenshot::DevScreenshot>,
}

impl ImproveChessApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::Theme::Light);

        let config_path = AppConfig::default_path();
        let config = config_path
            .as_deref()
            .map(AppConfig::load)
            .unwrap_or_default();

        let mut app = Self {
            board: BoardState::new(config.board_flipped),
            config,
            config_path,
            database: Vec::new(),
            database_name: String::new(),
            database_openings: Vec::new(),
            game_index: None,
            list: GameListState::default(),
            import_job: None,
            game: Game::new(),
            current: NodeId::ROOT,
            scroll_to_current: false,
            analyzer: None,
            analysis_on: false,
            engine_error: None,
            dialogs: Dialogs::default(),
            status: None,
            window_title: String::new(),
            #[cfg(debug_assertions)]
            dev_screenshot: crate::dev_screenshot::DevScreenshot::from_env(),
        };
        if let Some(path) = initial_file {
            app.load_pgn_file(&path);
        }
        // Desenvolvimento: `IC_DEV_OPEN=engine` abre a janela de configuração da engine.
        #[cfg(debug_assertions)]
        match std::env::var("IC_DEV_OPEN").as_deref() {
            Ok("engine") => app.dialogs.engine = Some(EngineDialog::from_config(&app.config)),
            Ok("promotion") => {
                if let Ok(game) = Game::from_fen("8/1k2P3/8/8/8/8/8/4K3 w - - 0 1") {
                    app.set_game(game);
                    app.board
                        .dev_open_promotion(shakmaty::Square::E7, shakmaty::Square::E8);
                }
            }
            Ok("analysis") => app.handle_engine_action(EngineAction::ToggleAnalysis, &cc.egui_ctx),
            Ok("accounts") => app.dialogs.accounts_open = true,
            Ok("chess_com") => {
                app.open_chess_com_dialog();
                // `IC_DEV_USER=nome` já inicia a importação do último mês.
                if let (Ok(user), Some(d)) =
                    (std::env::var("IC_DEV_USER"), &mut app.dialogs.chess_com)
                {
                    d.username = user;
                    d.months = Some(1);
                    app.import_job = Some(ImportJob::chess_com(d.query(), cc.egui_ctx.clone()));
                }
            }
            Ok("game_list") => app.dialogs.game_list_open = true,
            _ => {}
        }
        // Desenvolvimento: `IC_DEV_PLY=n` avança n lances na linha principal.
        #[cfg(debug_assertions)]
        if let Some(ply) = std::env::var("IC_DEV_PLY")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            && let Some(&id) = app.game.mainline().get(ply.saturating_sub(1))
        {
            app.go_to(id);
        }
        app
    }

    /// Textos no idioma configurado.
    fn tr(&self) -> &'static Strings {
        self.config.language.strings()
    }

    fn set_language(&mut self, language: Language) {
        if self.config.language != language {
            self.config.language = language;
            // Mensagens já exibidas estão no idioma anterior.
            self.status = None;
            self.save_config();
        }
    }

    // ---------------------------------------------------------------- partida

    fn set_game(&mut self, game: Game) {
        self.game = game;
        self.current = NodeId::ROOT;
        self.scroll_to_current = true;
        self.board.clear_selection();
        // Partida do usuário: mostra do lado dele (sem mudar a preferência salva).
        if self.config.orient_to_me
            && let Some(side) = self.config.profile.side(&self.game.headers)
        {
            self.board.flipped = side == shakmaty::Color::Black;
        }
    }

    fn go_to(&mut self, id: NodeId) {
        if self.game.get(id).is_some() && id != self.current {
            self.current = id;
            self.scroll_to_current = true;
            self.board.clear_selection();
        }
    }

    fn back(&mut self) {
        if let Some(parent) = self.game.node(self.current).parent() {
            self.go_to(parent);
        }
    }

    fn forward(&mut self) {
        if let Some(&next) = self.game.node(self.current).children().first() {
            self.go_to(next);
        }
    }

    fn go_to_end(&mut self) {
        if let Some(&last) = self.game.line_from(self.current).last() {
            self.go_to(last);
        }
    }

    fn play_move(&mut self, mv: Move) {
        match self.game.add_move(self.current, mv) {
            Ok(id) => self.go_to(id),
            Err(e) => self.status = Some(e.to_string()),
        }
    }

    fn new_game(&mut self) {
        self.store_current_game();
        self.game_index = None;
        self.set_game(Game::new());
    }

    /// Guarda as edições da partida atual de volta no banco carregado.
    fn store_current_game(&mut self) {
        if let Some(i) = self.game_index
            && let Some(slot) = self.database.get_mut(i)
        {
            *slot = self.game.clone();
            // A abertura pode ter mudado com lances editados.
            if let Some(o) = self.database_openings.get_mut(i) {
                *o = game_opening(&self.game);
            }
        }
    }

    fn select_game(&mut self, index: usize) {
        if Some(index) == self.game_index {
            return;
        }
        self.store_current_game();
        if let Some(g) = self.database.get(index).cloned() {
            self.game_index = Some(index);
            self.set_game(g);
        }
    }

    fn step_game(&mut self, delta: isize) {
        let Some(i) = self.game_index else { return };
        if let Some(next) = i
            .checked_add_signed(delta)
            .filter(|n| *n < self.database.len())
        {
            self.select_game(next);
        }
    }

    // ----------------------------------------------------------- importação

    fn apply_parsed(&mut self, parsed: ParsedGames, name: String) {
        let failed = parsed.errors.len();
        self.load_database(parsed.games, failed, name, parsed.errors.first());
    }

    /// Substitui o banco carregado. `first_error` explica o fracasso se não houver partidas.
    fn load_database(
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
        self.database_openings = games.iter().map(game_opening).collect();
        self.database = games;
        self.database_name = name;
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

    fn load_pgn_file(&mut self, path: &Path) {
        let result = std::fs::File::open(path)
            .map_err(ic_import::ImportError::from)
            .and_then(|f| pgn::read_pgn(std::io::BufReader::new(f)));
        match result {
            Ok(parsed) => {
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                self.apply_parsed(parsed, name);
                if let Some(dir) = path.parent() {
                    self.config.last_dir = Some(dir.to_path_buf());
                    self.save_config();
                }
            }
            Err(e) => {
                let tr = self.tr();
                let msg = (tr.open_failed)(&path.display().to_string(), &tr.import_error(&e));
                self.status = Some(msg);
            }
        }
    }

    // -------------------------------------------------- importação online

    fn open_chess_com_dialog(&mut self) {
        if self.dialogs.chess_com.is_none() {
            let first = self.config.profile.chess_com.first().map(String::as_str);
            self.dialogs.chess_com = Some(ChessComDialog::new(first));
        }
    }

    fn poll_import(&mut self) {
        let Some(job) = &mut self.import_job else {
            return;
        };
        let Some(result) = job.poll() else {
            return;
        };
        let username = job.username.clone();
        self.import_job = None;
        let tr = self.tr();
        match result {
            Ok(fetched) if fetched.games.is_empty() => {
                if let Some(d) = &mut self.dialogs.chess_com {
                    d.error = Some(tr.import_no_games.to_owned());
                }
            }
            Ok(fetched) => {
                self.dialogs.chess_com = None;
                let name = format!("Chess.com: {username}");
                self.load_database(fetched.games, fetched.skipped, name, None);
            }
            Err(ic_import::ImportError::Cancelled) => {
                self.status = Some(tr.import_cancelled.to_owned());
            }
            Err(e) => {
                let msg = tr.import_error(&e);
                match &mut self.dialogs.chess_com {
                    Some(d) => d.error = Some(msg),
                    None => self.status = Some(msg),
                }
            }
        }
    }

    fn show_chess_com_dialog(&mut self, ctx: &egui::Context) {
        let tr = self.tr();
        let Some(d) = &mut self.dialogs.chess_com else {
            return;
        };
        let status = self
            .import_job
            .as_ref()
            .map_or(ImportStatus::Idle, |j| ImportStatus::Running(j.progress));
        let action = online_import::window(ctx, tr, d, &self.config.profile.chess_com, status);
        match action {
            Some(ChessComAction::Start) if self.import_job.is_none() => {
                d.error = None;
                self.import_job = Some(ImportJob::chess_com(d.query(), ctx.clone()));
            }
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
            Some(ChessComAction::Start) | None => {}
        }
    }

    fn open_pgn_dialog(&mut self) {
        let mut dlg = rfd::FileDialog::new()
            .set_title(self.tr().tb_open_hint)
            .add_filter("PGN", &["pgn", "PGN"]);
        if let Some(dir) = &self.config.last_dir {
            dlg = dlg.set_directory(dir);
        }
        if let Some(path) = dlg.pick_file() {
            self.load_pgn_file(&path);
        }
    }

    fn save_pgn_dialog(&mut self) {
        let suggested = format!(
            "{}-{}.pgn",
            self.game.headers.white().replace([',', ' '], "_"),
            self.game.headers.black().replace([',', ' '], "_")
        );
        let mut dlg = rfd::FileDialog::new()
            .set_title(self.tr().save_game_title)
            .add_filter("PGN", &["pgn"])
            .set_file_name(suggested);
        if let Some(dir) = &self.config.last_dir {
            dlg = dlg.set_directory(dir);
        }
        if let Some(path) = dlg.save_file() {
            match std::fs::write(&path, pgn::write_pgn(&self.game)) {
                Ok(()) => self.status = Some((self.tr().game_saved)(&path.display().to_string())),
                Err(e) => self.status = Some((self.tr().save_failed)(&e.to_string())),
            }
        }
    }

    // ---------------------------------------------------------------- engine

    fn save_config(&mut self) {
        if let Some(path) = &self.config_path
            && let Err(e) = self.config.save(path)
        {
            tracing::warn!("could not save config: {e:#}");
        }
    }

    fn start_engine(&mut self, ctx: &egui::Context) -> bool {
        if self.analyzer.is_some() {
            return true;
        }
        let Some(path) = self
            .config
            .engine_path
            .clone()
            .or_else(ic_engine::discovery::find_stockfish)
        else {
            self.engine_error = Some(EngineError::NotFound);
            self.dialogs.engine = Some(EngineDialog::from_config(&self.config));
            return false;
        };

        let repaint = ctx.clone();
        let notifier: ic_engine::process::Notifier = Arc::new(move || repaint.request_repaint());
        match EngineProcess::spawn(&path, Some(notifier))
            .and_then(|p| Analyzer::new(p, self.config.analysis_settings()))
        {
            Ok(a) => {
                tracing::info!("engine started: {} ({})", a.engine_name(), path.display());
                self.analyzer = Some(a);
                self.engine_error = None;
                true
            }
            Err(e) => {
                self.engine_error = Some(e);
                false
            }
        }
    }

    fn stop_engine(&mut self) {
        self.analysis_on = false;
        self.analyzer = None; // `Drop` encerra o processo.
    }

    fn poll_engine(&mut self) {
        let Some(analyzer) = &mut self.analyzer else {
            return;
        };
        if let Err(e) = analyzer.poll() {
            self.engine_error = Some(e);
            self.analyzer = None;
            self.analysis_on = false;
            return;
        }
        if self.analysis_on {
            let pos = self.game.position(self.current);
            // Só reinicia quando a posição muda: em mate/afogamento a engine
            // responde `bestmove (none)` na hora e não queremos repetir o `go`.
            if analyzer.position() != Some(pos)
                && let Err(e) = analyzer.analyze(pos.clone())
            {
                self.engine_error = Some(e);
            }
        }
    }

    fn handle_engine_action(&mut self, action: EngineAction, ctx: &egui::Context) {
        match action {
            EngineAction::ToggleAnalysis => {
                if self.analysis_on {
                    self.analysis_on = false;
                    if let Some(a) = &mut self.analyzer
                        && let Err(e) = a.stop()
                    {
                        self.engine_error = Some(e);
                    }
                } else if self.start_engine(ctx)
                    && let Some(a) = &mut self.analyzer
                {
                    self.analysis_on = true;
                    let pos = self.game.position(self.current).clone();
                    if let Err(e) = a.analyze(pos) {
                        self.engine_error = Some(e);
                    }
                }
            }
            EngineAction::MoreLines | EngineAction::FewerLines => {
                if let Some(a) = &mut self.analyzer {
                    let pv = a.settings().multipv;
                    let pv = if action == EngineAction::MoreLines {
                        pv + 1
                    } else {
                        pv.saturating_sub(1)
                    };
                    if let Err(e) = a.set_multipv(pv) {
                        self.engine_error = Some(e);
                    }
                    self.config.engine_multipv = a.settings().multipv;
                    self.save_config();
                }
            }
            EngineAction::OpenSettings => {
                self.dialogs.engine = Some(EngineDialog::from_config(&self.config));
            }
            EngineAction::InsertLine(moves) => self.insert_engine_line(&moves),
        }
    }

    /// Insere os lances de uma linha da engine a partir do lance atual e vai até
    /// o último. Lances que já existem são reaproveitados; os novos viram variante.
    fn insert_engine_line(&mut self, moves: &[UciMove]) {
        // A linha só vale para a posição em que foi calculada.
        let analyzed = self.analyzer.as_ref().and_then(Analyzer::position);
        if analyzed != Some(self.game.position(self.current)) {
            return;
        }
        match self.game.add_uci_line(self.current, moves) {
            Ok(node) => self.go_to(node),
            Err(e) => self.status = Some(self.tr().core_error(&e)),
        }
    }

    /// Avaliação atual da engine, se a análise for da posição exibida.
    fn current_evaluation(&self) -> Option<Evaluation> {
        let a = self.analyzer.as_ref()?;
        if !self.analysis_on || a.position() != Some(self.game.position(self.current)) {
            return None;
        }
        a.lines().first().map(|l| Evaluation {
            score: l.score,
            depth: l.depth,
        })
    }

    /// Tabuleiro centralizado, com a barra de avaliação à esquerda (opcional).
    fn board_area(
        &mut self,
        ui: &mut egui::Ui,
        pos: &shakmaty::Chess,
        last_move: Option<UciMove>,
        arrows: &[Arrow],
    ) -> Option<Move> {
        const GAP: f32 = 6.0;
        let avail = ui.available_size();
        let show_bar = self.config.show_eval_bar;
        let bar_w = if show_bar {
            (avail.y * 0.035).clamp(18.0, 30.0)
        } else {
            0.0
        };
        let extra = if show_bar { bar_w + GAP } else { 0.0 };
        let side = (avail.x - extra).min(avail.y).max(200.0);
        let left = ((avail.x - side - extra) / 2.0).max(0.0);
        let top = ((avail.y - side) / 2.0).max(0.0);

        ui.add_space(top);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(left);
            if show_bar {
                // A barra acompanha a altura das casas (sem a moldura).
                let margin = board::frame_margin(side);
                let min = ui.cursor().min + egui::vec2(0.0, margin);
                let rect = egui::Rect::from_min_size(min, egui::vec2(bar_w, side - 2.0 * margin));
                let evaluation = self.current_evaluation();
                eval_bar::show(ui, self.tr(), rect, evaluation, self.board.flipped);
                ui.add_space(GAP);
            }
            board::show(ui, side, &mut self.board, pos, last_move, arrows)
        })
        .inner
    }

    /// Seta do melhor lance da engine, se a análise for da posição exibida.
    fn engine_arrows(&self) -> Vec<Arrow> {
        let Some(a) = &self.analyzer else {
            return Vec::new();
        };
        if !self.analysis_on || a.position() != Some(self.game.position(self.current)) {
            return Vec::new();
        }
        a.lines()
            .first()
            .and_then(|l| l.pv.first())
            .and_then(|m| match m {
                UciMove::Normal { from, to, .. } => Some(Arrow {
                    from: *from,
                    to: *to,
                }),
                _ => None,
            })
            .into_iter()
            .collect()
    }

    // -------------------------------------------------------------- notação

    fn handle_notation_action(&mut self, action: NotationAction) {
        match action {
            NotationAction::Select(id) => self.go_to(id),
            NotationAction::ToggleNag(nag) => {
                if self.current != NodeId::ROOT {
                    self.game.node_mut(self.current).toggle_nag(nag);
                }
            }
            NotationAction::EditComment => {
                let existing = if self.current == NodeId::ROOT {
                    self.game.game_comment.clone()
                } else {
                    self.game.node(self.current).comment.clone()
                };
                self.dialogs.comment = Some(TextDialog::with_text(existing.unwrap_or_default()));
            }
            NotationAction::PromoteVariation => self.game.promote_variation(self.current),
            NotationAction::DeleteFrom => {
                if let Some(parent) = self.game.delete_from(self.current) {
                    self.go_to(parent);
                }
            }
        }
    }

    // ------------------------------------------------------------ interface

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_shortcut(&SHORTCUT_OPEN)) {
            self.open_pgn_dialog();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&SHORTCUT_SAVE)) {
            self.save_pgn_dialog();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&SHORTCUT_NEW)) {
            self.new_game();
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (left, right, home, end) = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
            )
        });
        if left {
            self.back();
        }
        if right {
            self.forward();
        }
        if home {
            self.go_to(NodeId::ROOT);
        }
        if end {
            self.go_to_end();
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let ctx = ui.ctx().clone();
        let item = |text: &'static str, shortcut: Option<&KeyboardShortcut>| {
            let b = egui::Button::new(text);
            match shortcut {
                Some(s) => b.shortcut_text(ctx.format_shortcut(s)),
                None => b,
            }
        };
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(tr.menu_file, |ui| {
                if ui.add(item(tr.open_pgn, Some(&SHORTCUT_OPEN))).clicked() {
                    self.open_pgn_dialog();
                }
                if ui.button(tr.paste_pgn).clicked() {
                    self.dialogs.pgn = Some(TextDialog::default());
                }
                if ui.button(tr.import_fen).clicked() {
                    self.dialogs.fen = Some(TextDialog::default());
                }
                if ui.button(tr.import_chess_com).clicked() {
                    self.open_chess_com_dialog();
                }
                ui.separator();
                if ui.add(item(tr.save_pgn, Some(&SHORTCUT_SAVE))).clicked() {
                    self.save_pgn_dialog();
                }
                if ui.button(tr.copy_pgn).clicked() {
                    ui.ctx().copy_text(pgn::write_pgn(&self.game));
                    self.status = Some(tr.pgn_copied.to_owned());
                }
                if ui.button(tr.copy_fen).clicked() {
                    ui.ctx()
                        .copy_text(ic_core::fen::to_fen(self.game.position(self.current)));
                    self.status = Some(tr.fen_copied.to_owned());
                }
                ui.separator();
                if ui.button(tr.quit).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button(tr.menu_game, |ui| {
                if ui.add(item(tr.new_game, Some(&SHORTCUT_NEW))).clicked() {
                    self.new_game();
                }
                let has_db = !self.database.is_empty();
                if ui
                    .add_enabled(has_db, egui::Button::new(tr.game_list))
                    .clicked()
                {
                    self.dialogs.game_list_open = true;
                }
            });
            ui.menu_button(tr.menu_board, |ui| {
                if ui.button(tr.flip_board).clicked() {
                    self.flip_board();
                }
                if ui
                    .checkbox(&mut self.config.show_eval_bar, tr.show_eval_bar)
                    .changed()
                {
                    self.save_config();
                }
            });
            ui.menu_button(tr.menu_engine, |ui| {
                let label = if self.analysis_on {
                    tr.stop_analysis
                } else {
                    tr.start_analysis
                };
                if ui.button(label).clicked() {
                    self.handle_engine_action(EngineAction::ToggleAnalysis, &ui.ctx().clone());
                }
                if ui
                    .add_enabled(
                        self.analyzer.is_some(),
                        egui::Button::new(tr.shutdown_engine),
                    )
                    .clicked()
                {
                    self.stop_engine();
                }
                if ui.button(tr.configure_engine).clicked() {
                    self.dialogs.engine = Some(EngineDialog::from_config(&self.config));
                }
            });
            ui.menu_button(tr.menu_settings, |ui| {
                ui.menu_button(tr.language, |ui| {
                    let mut lang = self.config.language;
                    for l in Language::ALL {
                        ui.radio_value(&mut lang, l, l.native_name());
                    }
                    self.set_language(lang);
                });
                if ui.button(tr.my_accounts).clicked() {
                    self.dialogs.accounts_open = true;
                }
            });
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let with_shortcut =
            |hint: &str, s: &KeyboardShortcut| format!("{hint} ({})", ui.ctx().format_shortcut(s));
        let open_hint = with_shortcut(tr.tb_open_hint, &SHORTCUT_OPEN);
        let save_hint = with_shortcut(tr.tb_save_hint, &SHORTCUT_SAVE);
        ui.horizontal(|ui| {
            if ui.button(tr.tb_open).on_hover_text(open_hint).clicked() {
                self.open_pgn_dialog();
            }
            if ui.button(tr.tb_paste_pgn).clicked() {
                self.dialogs.pgn = Some(TextDialog::default());
            }
            if ui.button("FEN").on_hover_text(tr.tb_fen_hint).clicked() {
                self.dialogs.fen = Some(TextDialog::default());
            }
            if ui.button(tr.tb_save).on_hover_text(save_hint).clicked() {
                self.save_pgn_dialog();
            }
            ui.separator();
            if ui.button(tr.tb_new).clicked() {
                self.new_game();
            }
            if ui.button(tr.tb_flip).clicked() {
                self.flip_board();
            }
            ui.separator();
            if ui.button("|◀").on_hover_text(tr.hint_first_move).clicked() {
                self.go_to(NodeId::ROOT);
            }
            if ui.button("◀").on_hover_text(tr.hint_prev_move).clicked() {
                self.back();
            }
            if ui.button("▶").on_hover_text(tr.hint_next_move).clicked() {
                self.forward();
            }
            if ui.button("▶|").on_hover_text(tr.hint_last_move).clicked() {
                self.go_to_end();
            }
            if !self.database.is_empty() {
                ui.separator();
                let i = self.game_index.unwrap_or(0);
                if ui
                    .add_enabled(i > 0, egui::Button::new(tr.prev_game))
                    .clicked()
                {
                    self.step_game(-1);
                }
                ui.label(format!("{}/{}", i + 1, self.database.len()));
                if ui
                    .add_enabled(i + 1 < self.database.len(), egui::Button::new(tr.next_game))
                    .clicked()
                {
                    self.step_game(1);
                }
                if ui.button(tr.tb_list).clicked() {
                    self.dialogs.game_list_open = true;
                }
            }
        });
    }

    fn flip_board(&mut self) {
        self.board.flipped = !self.board.flipped;
        self.config.board_flipped = self.board.flipped;
        self.save_config();
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let fen = ic_core::fen::to_fen(self.game.position(self.current));
            let tr = self.tr();
            if ui
                .small_button(tr.copy)
                .on_hover_text(tr.copy_fen)
                .clicked()
            {
                ui.ctx().copy_text(fen.clone());
            }
            ui.monospace(fen);
            if let Some(msg) = &self.status {
                ui.separator();
                ui.label(msg);
            }
        });
    }

    fn show_dialogs(&mut self, ctx: &egui::Context) {
        let tr = self.tr();
        if let Some(d) = &mut self.dialogs.fen {
            let hint = ic_core::fen::STARTING_FEN;
            match dialogs::text_window(ctx, tr, "fen", tr.import_fen, hint, false, d) {
                TextOutcome::Open => {}
                TextOutcome::Cancelled => self.dialogs.fen = None,
                TextOutcome::Confirmed(text) => match ic_import::fen::import_fen(&text) {
                    Ok(game) => {
                        self.store_current_game();
                        self.game_index = None;
                        self.set_game(game);
                        self.dialogs.fen = None;
                    }
                    Err(e) => d.error = Some(tr.import_error(&e)),
                },
            }
        }

        if let Some(d) = &mut self.dialogs.pgn {
            match dialogs::text_window(
                ctx,
                tr,
                "pgn",
                tr.paste_pgn,
                "[Event \"...\"]\n\n1.e4 e5 2.Nf3 ...",
                true,
                d,
            ) {
                TextOutcome::Open => {}
                TextOutcome::Cancelled => self.dialogs.pgn = None,
                TextOutcome::Confirmed(text) => match pgn::read_pgn_str(&text) {
                    Ok(parsed) if !parsed.games.is_empty() => {
                        self.dialogs.pgn = None;
                        self.apply_parsed(parsed, tr.pasted_pgn.into());
                    }
                    Ok(parsed) => {
                        d.error =
                            Some(parsed.errors.first().map_or_else(
                                || tr.no_games_found.to_owned(),
                                |e| tr.import_error(e),
                            ));
                    }
                    Err(e) => d.error = Some(tr.import_error(&e)),
                },
            }
        }

        if let Some(d) = &mut self.dialogs.comment {
            match dialogs::text_window(
                ctx,
                tr,
                "comment",
                tr.comment_title,
                tr.comment_hint,
                true,
                d,
            ) {
                TextOutcome::Open => {}
                TextOutcome::Cancelled => self.dialogs.comment = None,
                TextOutcome::Confirmed(text) => {
                    let text = text.trim();
                    let value = (!text.is_empty()).then(|| text.to_owned());
                    if self.current == NodeId::ROOT {
                        self.game.game_comment = value;
                    } else {
                        self.game.node_mut(self.current).comment = value;
                    }
                    self.dialogs.comment = None;
                }
            }
        }

        self.show_engine_dialog(ctx);
        self.show_chess_com_dialog(ctx);
        self.show_accounts_and_list(ctx);
    }

    fn show_accounts_and_list(&mut self, ctx: &egui::Context) {
        let tr = self.tr();
        if self.dialogs.accounts_open
            && accounts::window(
                ctx,
                tr,
                &mut self.dialogs.accounts_open,
                &mut self.dialogs.accounts,
                &mut self.config.profile,
                &mut self.config.orient_to_me,
            )
        {
            self.save_config();
        }

        if self.dialogs.game_list_open && !self.database.is_empty() {
            let mut open = true;
            if let Some(i) = game_list::window(
                ctx,
                tr,
                &mut open,
                game_list::Database {
                    name: &self.database_name,
                    games: &self.database,
                    openings: &self.database_openings,
                    current: self.game_index,
                },
                &mut self.list,
                &self.config.profile,
            ) {
                self.select_game(i);
            }
            self.dialogs.game_list_open = open;
        }
    }

    fn show_engine_dialog(&mut self, ctx: &egui::Context) {
        let tr = self.tr();
        if let Some(d) = &mut self.dialogs.engine {
            match dialogs::engine_window(ctx, tr, d) {
                EngineDialogOutcome::Open => {}
                EngineDialogOutcome::Cancelled => self.dialogs.engine = None,
                EngineDialogOutcome::Saved => {
                    let path = d.path.trim();
                    self.config.engine_path = (!path.is_empty()).then(|| PathBuf::from(path));
                    self.config.engine_threads = d.threads;
                    self.config.engine_hash_mb = d.hash_mb;
                    self.dialogs.engine = None;
                    self.save_config();
                    // Reinicia a engine para aplicar as novas opções.
                    let was_on = self.analysis_on;
                    self.stop_engine();
                    self.engine_error = None;
                    if was_on && self.start_engine(ctx) {
                        self.analysis_on = true;
                    }
                }
            }
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = if self.game.is_empty() && self.game_index.is_none() {
            "Improve Chess".to_owned()
        } else {
            format!("{} — Improve Chess", self.game.headers.title())
        };
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }
}

impl eframe::App for ImproveChessApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_engine();
        self.poll_import();
        self.handle_shortcuts(&ctx);

        egui::Panel::top("menu").show(ui, |ui| {
            self.menu_bar(ui);
            ui.add_space(2.0);
            self.toolbar(ui);
            ui.add_space(2.0);
        });

        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));

        let width = ctx.content_rect().width();
        egui::Panel::right("side")
            .resizable(true)
            .default_size(width * 0.45)
            .min_size(320.0)
            .show(ui, |ui| {
                egui::Panel::bottom("engine")
                    .resizable(true)
                    .default_size(220.0)
                    .min_size(120.0)
                    .show(ui, |ui| {
                        ui.add_space(4.0);
                        let tr = self.tr();
                        let error = self.engine_error.as_ref().map(|e| tr.engine_error(e));
                        let action =
                            engine_panel::show(ui, tr, self.analyzer.as_ref(), error.as_deref());
                        if let Some(a) = action {
                            self.handle_engine_action(a, &ctx);
                        }
                    });

                egui::CentralPanel::default_margins().show(ui, |ui| {
                    notation::header(ui, &self.game, &opening_at(&self.game, self.current));
                    ui.separator();
                    let mut action = None;
                    egui::Panel::bottom("nag_bar").show(ui, |ui| {
                        ui.add_space(2.0);
                        action = notation::toolbar(ui, self.tr(), &self.game, self.current);
                    });
                    let scroll = std::mem::take(&mut self.scroll_to_current);
                    if let Some(a) = notation::moves(ui, &self.game, self.current, scroll) {
                        action = Some(a);
                    }
                    if let Some(a) = action {
                        self.handle_notation_action(a);
                    }
                });
            });

        egui::CentralPanel::default_margins().show(ui, |ui| {
            let arrows = self.engine_arrows();
            let last_move = self.game.node(self.current).uci();
            let pos = self.game.position(self.current).clone();
            if let Some(mv) = self.board_area(ui, &pos, last_move, &arrows) {
                self.play_move(mv);
            }
        });

        self.show_dialogs(&ctx);
        self.update_title(&ctx);
        #[cfg(debug_assertions)]
        if let Some(s) = &mut self.dev_screenshot {
            s.tick(&ctx);
        }
    }
}
