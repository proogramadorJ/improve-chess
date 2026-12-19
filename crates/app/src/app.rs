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

mod collection;
mod tree;

use std::{path::PathBuf, sync::Arc, time::Instant};

use egui::{Key, KeyboardShortcut, Modifiers};
use ic_core::{Game, NodeId, opening_book::opening_at};
use ic_db::GameStore;
use ic_engine::{Analyzer, EngineError, EngineProcess, SearchPosition};
use ic_import::pgn;
use shakmaty::{Move, uci::UciMove};

use crate::{
    config::AppConfig,
    i18n::{Language, Strings},
    library::Library,
    online::ImportJob,
    theme,
    ui::{
        accounts,
        board::{self, Arrow, BoardState},
        dialogs::{self, Dialogs, TextDialog, TextOutcome},
        engine_panel::{self, EngineAction},
        engine_settings::{self, EngineDialog, EngineDialogOutcome},
        eval_bar::{self, Evaluation},
        game_list::{self, GameListState},
        notation::{self, NotationAction},
        online_import::Period,
    },
};

const SHORTCUT_OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SHORTCUT_SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const SHORTCUT_NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);

/// Abas do painel abaixo da notação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SideTab {
    Engine,
    Tree,
}

#[derive(Debug)]
pub struct ImproveChessApp {
    config: AppConfig,
    config_path: Option<PathBuf>,

    /// Coleção exibida na lista (arquivo aberto ou a base do usuário).
    library: Library,
    /// Posição da partida atual na coleção.
    game_index: Option<usize>,
    /// Base de partidas (SQLite). `None` se não pôde ser aberta.
    store: Option<GameStore>,
    db_path: Option<PathBuf>,
    /// Mensagem do erro ao abrir a base, se houve.
    db_open_error: Option<String>,
    /// Id da partida atual na base (edições são salvas nela).
    game_db_id: Option<i64>,
    /// PGN da partida atual como está na base (para saber se mudou).
    saved_pgn: String,
    /// Aviso temporário (mensagem e quando apareceu).
    toast: Option<(String, Instant)>,
    /// Aba do painel inferior direito.
    side_tab: SideTab,
    tree_cache: Option<tree::TreeCache>,
    my_sides: Option<tree::MySides>,
    list: GameListState,
    /// Importação online em andamento.
    import_job: Option<ImportJob>,

    game: Game,
    current: NodeId,
    scroll_to_current: bool,
    board: BoardState,

    analyzer: Option<Analyzer>,
    /// Download do Stockfish em andamento (ou a janela de confirmação).
    download: Option<crate::engine_download::DownloadJob>,
    /// Engine sendo iniciada em outra thread (handshake UCI e opções).
    engine_start: Option<std::sync::mpsc::Receiver<Result<Analyzer, EngineError>>>,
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

        let db_path = AppConfig::database_path();
        let (store, db_open_error) = match db_path.as_deref().map(GameStore::open) {
            Some(Ok(store)) => (Some(store), None),
            Some(Err(e)) => {
                tracing::error!("could not open the game database: {e}");
                let tr = config.language.strings();
                (None, Some((tr.db_unavailable)(&tr.db_error(&e))))
            }
            None => (None, None),
        };

        let mut app = Self {
            board: BoardState::new(config.board_flipped),
            config,
            config_path,
            library: Library::default(),
            game_index: None,
            store,
            db_path,
            status: db_open_error.clone(),
            db_open_error,
            game_db_id: None,
            saved_pgn: String::new(),
            toast: None,
            side_tab: SideTab::Engine,
            tree_cache: None,
            my_sides: None,
            list: GameListState::default(),
            import_job: None,
            game: Game::new(),
            current: NodeId::ROOT,
            scroll_to_current: false,
            analyzer: None,
            engine_start: None,
            download: None,
            analysis_on: false,
            engine_error: None,
            dialogs: Dialogs::default(),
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
                    d.period = Period::Months(1);
                    app.start_chess_com_import(&cc.egui_ctx);
                }
            }
            Ok("game_list") => app.dialogs.game_list_open = true,
            Ok("database") => app.open_my_database(),
            Ok("tree") => app.side_tab = SideTab::Tree,
            // Consulta a última versão no GitHub e mostra a confirmação (não baixa).
            Ok("download") => app.start_download(&cc.egui_ctx),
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
        // Desenvolvimento: `IC_DEV_OPEN=tree_games` lista as partidas da posição
        // (com `IC_DEV_MOVE=e2e4`, as do lance) e abre a primeira.
        #[cfg(debug_assertions)]
        if std::env::var("IC_DEV_OPEN").as_deref() == Ok("tree_games") {
            app.side_tab = SideTab::Tree;
            app.open_position_games(std::env::var("IC_DEV_MOVE").ok().as_deref());
            if !app.library.is_empty() {
                app.select_game(0);
            }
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

    /// Mostra `game`. Não pertence à base até ser salva (ver `collection`).
    fn set_game(&mut self, game: Game) {
        self.game = game;
        self.game_db_id = None;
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

    /// Inicia a engine em segundo plano (o handshake pode levar segundos).
    /// Devolve `false` se não há engine para iniciar.
    fn start_engine(&mut self, ctx: &egui::Context) -> bool {
        if self.analyzer.is_some() || self.engine_start.is_some() {
            return true;
        }
        let Some(entry) = self.config.active_engine() else {
            self.engine_error = Some(EngineError::NotFound);
            self.dialogs.engine = Some(EngineDialog::from_config(&self.config));
            return false;
        };

        let repaint = ctx.clone();
        let notifier: ic_engine::process::Notifier = Arc::new(move || repaint.request_repaint());
        let settings = self.config.analysis_settings();
        let options = entry.option_list();
        let path = entry.path;
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("engine-start".into())
            .spawn(move || {
                let result = EngineProcess::spawn(&path, Some(notifier))
                    .and_then(|p| Analyzer::with_options(p, settings, &options));
                if let Ok(a) = &result {
                    tracing::info!("engine started: {} ({})", a.engine_name(), path.display());
                }
                // Se o app desistiu (receptor descartado), a engine é encerrada aqui.
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        match spawned {
            Ok(_) => {
                self.engine_start = Some(rx);
                self.engine_error = None;
                true
            }
            Err(e) => {
                self.engine_error = Some(EngineError::Io(e));
                false
            }
        }
    }

    /// Reinicia a engine (outra engine ou outras opções), mantendo a análise
    /// ligada se estava.
    fn restart_engine(&mut self, ctx: &egui::Context) {
        let was_on = self.analysis_on;
        self.stop_engine();
        self.engine_error = None;
        if was_on && self.start_engine(ctx) {
            self.analysis_on = true;
        }
    }

    /// Recolhe o resultado da inicialização em segundo plano, se chegou.
    fn poll_engine_start(&mut self) {
        let Some(rx) = &self.engine_start else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(analyzer)) => {
                self.engine_start = None;
                self.analyzer = Some(analyzer);
            }
            Ok(Err(e)) => {
                self.engine_start = None;
                self.engine_error = Some(e);
                self.analysis_on = false;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.engine_start = None;
                self.engine_error = Some(EngineError::Terminated);
                self.analysis_on = false;
            }
        }
    }

    /// Posição atual com os lances desde o início (para a regra de repetição).
    fn search_position(&self) -> SearchPosition {
        let moves = self
            .game
            .path_to(self.current)
            .into_iter()
            .filter_map(|n| self.game.node(n).uci());
        SearchPosition::new(self.game.position(NodeId::ROOT), moves)
    }

    fn stop_engine(&mut self) {
        self.analysis_on = false;
        self.analyzer = None; // `Drop` encerra o processo.
        self.engine_start = None;
    }

    fn poll_engine(&mut self) {
        self.poll_engine_start();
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
            let search = self.search_position();
            let Some(analyzer) = &mut self.analyzer else {
                return;
            };
            // Só reinicia quando a posição (ou o caminho até ela) muda: em
            // mate/afogamento a engine responde `bestmove (none)` na hora e não
            // queremos repetir o `go`.
            if analyzer.search() != Some(&search)
                && let Err(e) = analyzer.analyze(search)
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
                } else if self.start_engine(ctx) {
                    // A busca começa no `poll_engine` do próximo quadro.
                    self.analysis_on = true;
                    ctx.request_repaint();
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
            EngineAction::SelectEngine(i) => {
                if i != self.config.active_engine && i < self.config.engines.len() {
                    self.config.active_engine = i;
                    self.save_config();
                    self.restart_engine(ctx);
                }
            }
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

    fn file_menu(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let ctx = ui.ctx().clone();
        let item = |text: &'static str, shortcut: &KeyboardShortcut| {
            egui::Button::new(text).shortcut_text(ctx.format_shortcut(shortcut))
        };
        if ui.add(item(tr.open_pgn, &SHORTCUT_OPEN)).clicked() {
            self.open_pgn_dialog();
        }
        if ui
            .add_enabled(self.store.is_some(), egui::Button::new(tr.import_pgn_to_db))
            .clicked()
        {
            self.import_pgn_to_db_dialog();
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
        if ui.add(item(tr.save_pgn, &SHORTCUT_SAVE)).clicked() {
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
            ui.menu_button(tr.menu_file, |ui| self.file_menu(ui));
            ui.menu_button(tr.menu_game, |ui| {
                if ui.add(item(tr.new_game, Some(&SHORTCUT_NEW))).clicked() {
                    self.new_game();
                }
                let has_store = self.store.is_some();
                if ui
                    .add_enabled(has_store, egui::Button::new(tr.open_my_database))
                    .clicked()
                {
                    self.open_my_database();
                }
                if ui
                    .add_enabled(!self.library.is_empty(), egui::Button::new(tr.game_list))
                    .clicked()
                {
                    self.dialogs.game_list_open = true;
                }
                ui.separator();
                if ui
                    .add_enabled(has_store, egui::Button::new(tr.save_to_db))
                    .clicked()
                {
                    self.save_current_to_db();
                }
                let file = self.library.file_games().is_some();
                if ui
                    .add_enabled(has_store && file, egui::Button::new(tr.add_all_to_db))
                    .clicked()
                {
                    self.add_library_to_db();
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
            if ui
                .add_enabled(self.store.is_some(), egui::Button::new(tr.tb_database))
                .on_hover_text(tr.tb_database_hint)
                .clicked()
            {
                self.open_my_database();
            }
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
            if !self.library.is_empty() {
                ui.separator();
                let len = self.library.len();
                let index = self.game_index;
                if ui
                    .add_enabled(
                        index.is_some_and(|i| i > 0),
                        egui::Button::new(tr.prev_game),
                    )
                    .clicked()
                {
                    self.step_game(-1);
                }
                // Nenhuma partida da lista aberta: "–/437".
                let position = index.map_or_else(|| "–".to_owned(), |i| (i + 1).to_string());
                ui.label(format!("{position}/{len}"));
                if ui
                    .add_enabled(
                        index.is_none_or(|i| i + 1 < len),
                        egui::Button::new(tr.next_game),
                    )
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

        if self.dialogs.game_list_open && (!self.library.is_empty() || self.library.is_store()) {
            let mut open = true;
            if let Some(pick) = game_list::window(
                ctx,
                tr,
                &mut open,
                game_list::Database {
                    name: &self.library.name,
                    entries: &self.library.entries,
                    current: self.game_index,
                },
                &mut self.list,
                &self.config.profile,
            ) {
                self.select_game(pick.index);
                if pick.close {
                    open = false;
                }
            }
            self.dialogs.game_list_open = open;
        }
    }

    fn show_engine_dialog(&mut self, ctx: &egui::Context) {
        let tr = self.tr();
        if let Some(d) = &mut self.dialogs.engine {
            match engine_settings::engine_window(ctx, tr, d) {
                EngineDialogOutcome::Open => {}
                EngineDialogOutcome::Cancelled => self.dialogs.engine = None,
                EngineDialogOutcome::DownloadStockfish => self.start_download(ctx),
                EngineDialogOutcome::Saved => {
                    self.config.engines = std::mem::take(&mut d.engines);
                    self.config.active_engine = d.active;
                    self.config.engine_threads = d.threads;
                    self.config.engine_hash_mb = d.hash_mb;
                    self.dialogs.engine = None;
                    self.save_config();
                    self.restart_engine(ctx);
                }
            }
        }
    }

    fn start_download(&mut self, ctx: &egui::Context) {
        if self.download.is_some() {
            return;
        }
        match AppConfig::engines_dir() {
            Some(dir) => {
                self.download = Some(crate::engine_download::DownloadJob::check(dir, ctx));
            }
            None => self.status = Some(self.tr().err_download_no_build.to_owned()),
        }
    }

    /// Janela do download e instalação do Stockfish baixado.
    fn show_download(&mut self, ctx: &egui::Context) {
        use crate::ui::engine_download::{self, DownloadAction};
        let Some(job) = &mut self.download else {
            return;
        };
        if let Some(installed) = job.poll() {
            let entry = crate::config::EngineEntry {
                name: installed.name.clone(),
                path: installed.path,
                options: std::collections::BTreeMap::new(),
            };
            // Vale já, mesmo se a janela de engines for cancelada depois.
            self.config.engines.push(entry.clone());
            self.config.active_engine = self.config.engines.len() - 1;
            self.save_config();
            if let Some(d) = &mut self.dialogs.engine {
                d.add_engine(entry);
                d.active = d.engines.len() - 1;
            }
            self.notify((self.tr().download_done)(&installed.name));
            self.restart_engine(ctx);
        }
        let Some(job) = &mut self.download else {
            return;
        };
        // Desenvolvimento: `IC_DEV_CONFIRM=1` confirma o download sozinho (só para testes).
        if matches!(job.step, crate::engine_download::Step::Confirm(_))
            && std::env::var_os("IC_DEV_CONFIRM").is_some()
        {
            job.confirm(ctx);
        }
        match engine_download::window(ctx, self.config.language.strings(), job) {
            Some(DownloadAction::Confirm) => job.confirm(ctx),
            Some(DownloadAction::Cancel) => job.cancel(),
            Some(DownloadAction::Close) => {
                job.cancel();
                self.download = None;
            }
            None => {}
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
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Edições na partida aberta, se ela é da base.
        self.persist_current_game();
    }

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
                    .default_size(260.0)
                    .min_size(120.0)
                    .show(ui, |ui| {
                        ui.add_space(4.0);
                        let tr = self.tr();
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.side_tab, SideTab::Engine, tr.tab_engine);
                            ui.selectable_value(&mut self.side_tab, SideTab::Tree, tr.tab_tree);
                        });
                        ui.separator();
                        match self.side_tab {
                            SideTab::Engine => {
                                let error = self.engine_error.as_ref().map(|e| tr.engine_error(e));
                                let names: Vec<&str> = self
                                    .config
                                    .engines
                                    .iter()
                                    .map(|e| e.name.as_str())
                                    .collect();
                                let action = engine_panel::show(
                                    ui,
                                    tr,
                                    &engine_panel::PanelState {
                                        analyzer: self.analyzer.as_ref(),
                                        starting: self.engine_start.is_some(),
                                        error: error.as_deref(),
                                        engines: &names,
                                        active: self.config.active_engine,
                                    },
                                );
                                if let Some(a) = action {
                                    self.handle_engine_action(a, &ctx);
                                }
                            }
                            SideTab::Tree => self.show_tree(ui),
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
        self.show_download(&ctx);
        self.show_toast(&ctx);
        self.update_title(&ctx);
        #[cfg(debug_assertions)]
        if let Some(s) = &mut self.dev_screenshot {
            s.tick(&ctx);
        }
    }
}
