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
use ic_core::{Game, NodeId};
use ic_engine::{Analyzer, EngineProcess};
use ic_import::pgn::{self, ParsedGames};
use shakmaty::{Move, uci::UciMove};

use crate::{
    config::AppConfig,
    theme,
    ui::{
        board::{self, Arrow, BoardState},
        dialogs::{self, Dialogs, EngineDialog, EngineDialogOutcome, TextDialog, TextOutcome},
        engine_panel::{self, EngineAction},
        game_list,
        notation::{self, NotationAction},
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
    game_index: Option<usize>,
    list_filter: String,

    game: Game,
    current: NodeId,
    scroll_to_current: bool,
    board: BoardState,

    analyzer: Option<Analyzer>,
    analysis_on: bool,
    engine_error: Option<String>,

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
            game_index: None,
            list_filter: String::new(),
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
            _ => {}
        }
        app
    }

    // ---------------------------------------------------------------- partida

    fn set_game(&mut self, game: Game) {
        self.game = game;
        self.current = NodeId::ROOT;
        self.scroll_to_current = true;
        self.board.clear_selection();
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
        let ok = parsed.games.len();
        let failed = parsed.errors.len();
        if ok == 0 {
            self.status = Some(match parsed.errors.first() {
                Some(e) => format!("Nenhuma partida válida: {e}"),
                None => "Nenhuma partida encontrada.".into(),
            });
            return;
        }
        self.store_current_game();
        self.database = parsed.games;
        self.database_name = name;
        self.game_index = None;
        self.select_game(0);
        self.dialogs.game_list_open = ok > 1;
        self.status = Some(if failed > 0 {
            format!("{ok} partida(s) carregada(s), {failed} com erro (ignoradas).")
        } else {
            format!("{ok} partida(s) carregada(s).")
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
            Err(e) => self.status = Some(format!("Erro ao abrir {}: {e}", path.display())),
        }
    }

    fn open_pgn_dialog(&mut self) {
        let mut dlg = rfd::FileDialog::new()
            .set_title("Abrir PGN")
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
            .set_title("Salvar partida")
            .add_filter("PGN", &["pgn"])
            .set_file_name(suggested);
        if let Some(dir) = &self.config.last_dir {
            dlg = dlg.set_directory(dir);
        }
        if let Some(path) = dlg.save_file() {
            match std::fs::write(&path, pgn::write_pgn(&self.game)) {
                Ok(()) => self.status = Some(format!("Partida salva em {}", path.display())),
                Err(e) => self.status = Some(format!("Erro ao salvar: {e}")),
            }
        }
    }

    // ---------------------------------------------------------------- engine

    fn save_config(&mut self) {
        if let Some(path) = &self.config_path
            && let Err(e) = self.config.save(path)
        {
            tracing::warn!("não foi possível salvar a configuração: {e:#}");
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
            self.engine_error =
                Some("Stockfish não encontrado. Informe o caminho do executável.".into());
            self.dialogs.engine = Some(EngineDialog::from_config(&self.config));
            return false;
        };

        let repaint = ctx.clone();
        let notifier: ic_engine::process::Notifier = Arc::new(move || repaint.request_repaint());
        match EngineProcess::spawn(&path, Some(notifier))
            .and_then(|p| Analyzer::new(p, self.config.analysis_settings()))
        {
            Ok(a) => {
                tracing::info!("engine iniciada: {} ({})", a.engine_name(), path.display());
                self.analyzer = Some(a);
                self.engine_error = None;
                true
            }
            Err(e) => {
                self.engine_error = Some(e.to_string());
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
            self.engine_error = Some(e.to_string());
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
                self.engine_error = Some(e.to_string());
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
                        self.engine_error = Some(e.to_string());
                    }
                } else if self.start_engine(ctx)
                    && let Some(a) = &mut self.analyzer
                {
                    self.analysis_on = true;
                    let pos = self.game.position(self.current).clone();
                    if let Err(e) = a.analyze(pos) {
                        self.engine_error = Some(e.to_string());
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
                        self.engine_error = Some(e.to_string());
                    }
                    self.config.engine_multipv = a.settings().multipv;
                    self.save_config();
                }
            }
            EngineAction::OpenSettings => {
                self.dialogs.engine = Some(EngineDialog::from_config(&self.config));
            }
        }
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
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Arquivo", |ui| {
                if ui.button("Abrir PGN…  (Ctrl+O)").clicked() {
                    self.open_pgn_dialog();
                }
                if ui.button("Colar PGN…").clicked() {
                    self.dialogs.pgn = Some(TextDialog::default());
                }
                if ui.button("Importar FEN…").clicked() {
                    self.dialogs.fen = Some(TextDialog::default());
                }
                ui.separator();
                if ui.button("Salvar partida como PGN…  (Ctrl+S)").clicked() {
                    self.save_pgn_dialog();
                }
                if ui.button("Copiar PGN").clicked() {
                    ui.ctx().copy_text(pgn::write_pgn(&self.game));
                    self.status = Some("PGN copiado para a área de transferência.".into());
                }
                if ui.button("Copiar FEN").clicked() {
                    ui.ctx()
                        .copy_text(ic_core::fen::to_fen(self.game.position(self.current)));
                    self.status = Some("FEN copiada para a área de transferência.".into());
                }
                ui.separator();
                if ui.button("Sair").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Partida", |ui| {
                if ui.button("Nova partida  (Ctrl+N)").clicked() {
                    self.new_game();
                }
                let has_db = !self.database.is_empty();
                if ui
                    .add_enabled(has_db, egui::Button::new("Lista de partidas…"))
                    .clicked()
                {
                    self.dialogs.game_list_open = true;
                }
            });
            ui.menu_button("Tabuleiro", |ui| {
                if ui.button("Girar tabuleiro").clicked() {
                    self.flip_board();
                }
            });
            ui.menu_button("Engine", |ui| {
                let label = if self.analysis_on {
                    "Parar análise"
                } else {
                    "Iniciar análise"
                };
                if ui.button(label).clicked() {
                    self.handle_engine_action(EngineAction::ToggleAnalysis, &ui.ctx().clone());
                }
                if ui
                    .add_enabled(
                        self.analyzer.is_some(),
                        egui::Button::new("Encerrar engine"),
                    )
                    .clicked()
                {
                    self.stop_engine();
                }
                if ui.button("Configurar…").clicked() {
                    self.dialogs.engine = Some(EngineDialog::from_config(&self.config));
                }
            });
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .button("Abrir")
                .on_hover_text("Abrir PGN (Ctrl+O)")
                .clicked()
            {
                self.open_pgn_dialog();
            }
            if ui.button("Colar PGN").clicked() {
                self.dialogs.pgn = Some(TextDialog::default());
            }
            if ui
                .button("FEN")
                .on_hover_text("Importar posição FEN")
                .clicked()
            {
                self.dialogs.fen = Some(TextDialog::default());
            }
            if ui
                .button("Salvar")
                .on_hover_text("Salvar PGN (Ctrl+S)")
                .clicked()
            {
                self.save_pgn_dialog();
            }
            ui.separator();
            if ui.button("Nova").clicked() {
                self.new_game();
            }
            if ui.button("Girar").clicked() {
                self.flip_board();
            }
            ui.separator();
            if ui.button("|◀").on_hover_text("Início (Home)").clicked() {
                self.go_to(NodeId::ROOT);
            }
            if ui.button("◀").on_hover_text("Lance anterior (←)").clicked() {
                self.back();
            }
            if ui.button("▶").on_hover_text("Próximo lance (→)").clicked() {
                self.forward();
            }
            if ui.button("▶|").on_hover_text("Fim (End)").clicked() {
                self.go_to_end();
            }
            if !self.database.is_empty() {
                ui.separator();
                let i = self.game_index.unwrap_or(0);
                if ui
                    .add_enabled(i > 0, egui::Button::new("◀ Partida anterior"))
                    .clicked()
                {
                    self.step_game(-1);
                }
                ui.label(format!("{}/{}", i + 1, self.database.len()));
                if ui
                    .add_enabled(
                        i + 1 < self.database.len(),
                        egui::Button::new("Próxima partida ▶"),
                    )
                    .clicked()
                {
                    self.step_game(1);
                }
                if ui.button("☰ Lista").clicked() {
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
            if ui
                .small_button("Copiar")
                .on_hover_text("Copiar FEN")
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
        if let Some(d) = &mut self.dialogs.fen {
            let hint = ic_core::fen::STARTING_FEN;
            match dialogs::text_window(ctx, "Importar FEN", hint, false, d) {
                TextOutcome::Open => {}
                TextOutcome::Cancelled => self.dialogs.fen = None,
                TextOutcome::Confirmed(text) => match ic_import::fen::import_fen(&text) {
                    Ok(game) => {
                        self.store_current_game();
                        self.game_index = None;
                        self.set_game(game);
                        self.dialogs.fen = None;
                    }
                    Err(e) => d.error = Some(e.to_string()),
                },
            }
        }

        if let Some(d) = &mut self.dialogs.pgn {
            match dialogs::text_window(
                ctx,
                "Colar PGN",
                "[Event \"...\"]\n\n1.e4 e5 2.Nf3 ...",
                true,
                d,
            ) {
                TextOutcome::Open => {}
                TextOutcome::Cancelled => self.dialogs.pgn = None,
                TextOutcome::Confirmed(text) => match pgn::read_pgn_str(&text) {
                    Ok(parsed) if !parsed.games.is_empty() => {
                        self.dialogs.pgn = None;
                        self.apply_parsed(parsed, "PGN colado".into());
                    }
                    Ok(parsed) => {
                        d.error = Some(parsed.errors.first().map_or_else(
                            || "Nenhuma partida encontrada.".into(),
                            ToString::to_string,
                        ));
                    }
                    Err(e) => d.error = Some(e.to_string()),
                },
            }
        }

        if let Some(d) = &mut self.dialogs.comment {
            match dialogs::text_window(ctx, "Comentário", "Texto do comentário", true, d) {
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

        if let Some(d) = &mut self.dialogs.engine {
            match dialogs::engine_window(ctx, d) {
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

        if self.dialogs.game_list_open && !self.database.is_empty() {
            let mut open = true;
            if let Some(i) = game_list::window(
                ctx,
                &mut open,
                &self.database_name,
                &self.database,
                self.game_index,
                &mut self.list_filter,
            ) {
                self.select_game(i);
            }
            self.dialogs.game_list_open = open;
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
                        let action = engine_panel::show(
                            ui,
                            self.analyzer.as_ref(),
                            self.engine_error.as_deref(),
                        );
                        if let Some(a) = action {
                            self.handle_engine_action(a, &ctx);
                        }
                    });

                egui::CentralPanel::default_margins().show(ui, |ui| {
                    notation::header(ui, &self.game);
                    ui.separator();
                    let mut action = None;
                    egui::Panel::bottom("nag_bar").show(ui, |ui| {
                        ui.add_space(2.0);
                        action = notation::toolbar(ui, &self.game, self.current);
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
            ui.centered_and_justified(|ui| {
                if let Some(mv) = board::show(ui, &mut self.board, &pos, last_move, &arrows) {
                    self.play_move(mv);
                }
            });
        });

        self.show_dialogs(&ctx);
        self.update_title(&ctx);
        #[cfg(debug_assertions)]
        if let Some(s) = &mut self.dev_screenshot {
            s.tick(&ctx);
        }
    }
}
