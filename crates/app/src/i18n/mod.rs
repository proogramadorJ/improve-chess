//! Internacionalização da interface.
//!
//! O app **sempre** suporta três idiomas: inglês (padrão), português do Brasil e
//! espanhol. Cada idioma é uma constante [`Strings`] em seu próprio arquivo
//! (`en.rs`, `pt_br.rs`, `es.rs`). Como `Strings` é uma struct com um campo por
//! texto, esquecer uma tradução é **erro de compilação**: ao adicionar um texto,
//! acrescente o campo aqui e preencha-o nos três arquivos.
//!
//! Textos com valores variáveis (contagens, caminhos) são funções, para que cada
//! idioma trate plural e ordem das palavras do seu jeito.

mod en;
mod es;
mod pt_br;

use ic_core::{CoreError, Outcome};
use ic_db::DbError;
use ic_engine::EngineError;
use ic_import::{ImportError, source::TimeClass};
use serde::{Deserialize, Serialize};

/// Idiomas suportados pela interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "pt-BR")]
    PortugueseBrazil,
    #[serde(rename = "es")]
    Spanish,
}

impl Language {
    pub const ALL: [Language; 3] = [
        Language::English,
        Language::PortugueseBrazil,
        Language::Spanish,
    ];

    /// Idioma da interface para uma etiqueta de idioma do sistema
    /// (`pt-BR`, `pt_BR.UTF-8`, `es-419`, `en-US`...). Português de qualquer
    /// região usa pt-BR; idiomas sem tradução devolvem `None`.
    pub fn from_locale(tag: &str) -> Option<Self> {
        let primary = tag
            .split(['-', '_', '.', '@'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match primary.as_str() {
            "en" => Some(Language::English),
            "pt" => Some(Language::PortugueseBrazil),
            "es" => Some(Language::Spanish),
            _ => None,
        }
    }

    /// Idioma preferido do sistema operacional que a interface suporta
    /// (inglês, se nenhum).
    pub fn system() -> Self {
        sys_locale::get_locales()
            .find_map(|tag| Self::from_locale(&tag))
            .unwrap_or_default()
    }

    /// Nome do idioma escrito no próprio idioma (para o seletor).
    pub fn native_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::PortugueseBrazil => "Português (Brasil)",
            Language::Spanish => "Español",
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Language::English => &en::STRINGS,
            Language::PortugueseBrazil => &pt_br::STRINGS,
            Language::Spanish => &es::STRINGS,
        }
    }
}

/// Todos os textos da interface em um idioma.
#[derive(Debug)]
pub struct Strings {
    // Menus
    pub menu_file: &'static str,
    pub menu_game: &'static str,
    pub menu_board: &'static str,
    pub menu_engine: &'static str,
    pub menu_settings: &'static str,
    pub open_pgn: &'static str,
    pub paste_pgn: &'static str,
    pub import_fen: &'static str,
    pub save_pgn: &'static str,
    pub copy_pgn: &'static str,
    pub copy_fen: &'static str,
    pub quit: &'static str,
    pub new_game: &'static str,
    pub game_list: &'static str,
    pub flip_board: &'static str,
    pub show_eval_bar: &'static str,
    pub start_analysis: &'static str,
    pub stop_analysis: &'static str,
    pub shutdown_engine: &'static str,
    pub configure_engine: &'static str,
    pub language: &'static str,

    // Barra de ferramentas
    pub tb_open: &'static str,
    pub tb_open_hint: &'static str,
    pub tb_paste_pgn: &'static str,
    pub tb_fen_hint: &'static str,
    pub tb_save: &'static str,
    pub tb_save_hint: &'static str,
    pub tb_new: &'static str,
    pub tb_flip: &'static str,
    pub hint_first_move: &'static str,
    pub hint_prev_move: &'static str,
    pub hint_next_move: &'static str,
    pub hint_last_move: &'static str,
    pub prev_game: &'static str,
    pub next_game: &'static str,
    pub tb_list: &'static str,

    // Barra de status e mensagens
    pub copy: &'static str,
    pub pgn_copied: &'static str,
    pub fen_copied: &'static str,
    pub pasted_pgn: &'static str,
    pub no_games_found: &'static str,
    pub games_loaded: fn(usize) -> String,
    pub games_loaded_with_errors: fn(usize, usize) -> String,
    pub no_valid_games: fn(&str) -> String,
    pub open_failed: fn(&str, &str) -> String,
    pub game_saved: fn(&str) -> String,
    pub save_failed: fn(&str) -> String,

    // Janelas genéricas
    pub ok: &'static str,
    pub cancel: &'static str,
    pub save: &'static str,
    pub comment_title: &'static str,
    pub comment_hint: &'static str,
    pub save_game_title: &'static str,

    // Janela de configuração da engine
    pub engine_settings_title: &'static str,
    pub executable: &'static str,
    pub executable_hint: &'static str,
    pub browse: &'static str,
    pub stockfish_executable: &'static str,
    pub engine: &'static str,
    pub identifying: &'static str,
    pub version: &'static str,
    pub not_reported: &'static str,
    pub author: &'static str,
    pub threads: &'static str,
    pub hash_mb: &'static str,
    pub download_stockfish: &'static str,
    pub probe_interrupted: &'static str,

    // Painel da engine
    pub analyze: &'static str,
    pub stop: &'static str,
    pub fewer_lines: &'static str,
    pub more_lines: &'static str,
    pub line_count: fn(u32) -> String,
    pub depth: fn(u32, u32) -> String,
    pub click_analyze: &'static str,
    pub insert_line_hint: &'static str,

    // Importação online e contas do jogador
    pub import_chess_com: &'static str,
    pub chess_com_title: &'static str,
    pub username: &'static str,
    pub my_accounts_hint: &'static str,
    pub period: &'static str,
    pub period_last_month: &'static str,
    pub period_months: fn(usize) -> String,
    pub period_all: &'static str,
    pub time_control: &'static str,
    pub tc_bullet: &'static str,
    pub tc_blitz: &'static str,
    pub tc_rapid: &'static str,
    pub tc_daily: &'static str,
    pub import: &'static str,
    pub import_connecting: &'static str,
    pub import_progress: fn(usize, usize, usize) -> String,
    pub import_cancelled: &'static str,
    pub import_no_games: &'static str,
    pub add_to_my_accounts: &'static str,
    pub my_accounts: &'static str,
    pub accounts_title: &'static str,
    pub accounts_intro: &'static str,
    pub accounts_chess_com: &'static str,
    pub accounts_lichess: &'static str,
    pub accounts_names: &'static str,
    pub accounts_names_hint: &'static str,
    pub accounts_none: &'static str,
    pub add: &'static str,
    pub remove: &'static str,
    pub orient_to_me: &'static str,
    pub close: &'static str,
    pub col_me: &'static str,
    pub outcome_win: &'static str,
    pub outcome_draw: &'static str,
    pub outcome_loss: &'static str,
    pub only_my_games: &'static str,
    pub col_opening: &'static str,
    pub all_openings: &'static str,
    pub opening_unknown: &'static str,
    pub download_stockfish_button: &'static str,
    pub download_title: &'static str,
    pub download_checking: &'static str,
    pub download_question: fn(&str) -> String,
    pub download_file: &'static str,
    pub download_size: &'static str,
    pub download_source: &'static str,
    pub download_destination: &'static str,
    pub download_confirm: &'static str,
    pub downloading: fn(&str) -> String,
    pub download_installing: &'static str,
    pub download_done: fn(&str) -> String,
    pub err_download_no_build: &'static str,
    pub err_download_bad_release: fn(&str) -> String,
    pub err_download_not_in_archive: &'static str,
    pub err_download_archive: fn(&str) -> String,
    pub err_download_io: fn(&str) -> String,
    pub err_download_not_engine: fn(&str) -> String,
    pub engines_list: &'static str,
    pub engine_in_use: &'static str,
    pub add_engine: &'static str,
    pub add_detected: &'static str,
    pub remove_engine: &'static str,
    pub use_engine: &'static str,
    pub engine_name: &'static str,
    pub no_engines: &'static str,
    pub uci_options: &'static str,
    pub options_after_probe: &'static str,
    pub no_uci_options: &'static str,
    pub option_default: fn(&str) -> String,
    pub reset_options: &'static str,
    pub engine_starting: &'static str,
    pub tree_open_games: &'static str,
    pub tree_open_games_hint: &'static str,
    pub tree_move_games_hint: &'static str,
    pub position_games: fn(&str) -> String,
    pub position_games_start: &'static str,
    pub tab_engine: &'static str,
    pub tab_tree: &'static str,
    pub tree_filter_all: &'static str,
    pub tree_filter_mine: &'static str,
    pub tree_filter_mine_white: &'static str,
    pub tree_filter_mine_black: &'static str,
    pub tree_total: fn(u32) -> String,
    pub tree_col_move: &'static str,
    pub tree_col_games: &'static str,
    pub tree_col_results: &'static str,
    pub tree_col_score: &'static str,
    pub tree_col_last: &'static str,
    pub tree_results_hint_white: &'static str,
    pub tree_results_hint_mine: &'static str,
    pub tree_play_hint: &'static str,
    pub tree_empty: &'static str,
    pub tree_beyond_index: &'static str,
    pub tree_no_store: &'static str,
    pub tree_need_profile: &'static str,
    pub my_database: &'static str,
    pub open_my_database: &'static str,
    pub tb_database: &'static str,
    pub tb_database_hint: &'static str,
    pub import_pgn_to_db: &'static str,
    pub save_to_db: &'static str,
    pub add_all_to_db: &'static str,
    pub game_saved_to_db: &'static str,
    pub game_already_in_db: &'static str,
    pub db_empty: &'static str,
    pub period_since_last: fn(&str) -> String,
    pub import_report: fn(usize, usize) -> String,
    pub import_skipped: fn(usize) -> String,
    pub db_unavailable: fn(&str) -> String,
    pub err_db: fn(&str) -> String,
    pub err_db_not_found: &'static str,
    pub err_db_corrupt: fn(&str) -> String,
    pub err_db_too_new: &'static str,
    pub my_score: fn(usize, usize, usize) -> String,
    pub eval_bar_hint: fn(&str, u32) -> String,
    pub eval_bar_no_analysis: &'static str,

    // Lista de partidas
    pub games_window: fn(&str) -> String,
    pub filter: &'static str,
    pub game_count: fn(usize) -> String,
    pub col_white: &'static str,
    pub col_black: &'static str,
    pub col_result: &'static str,
    pub col_event: &'static str,
    pub col_date: &'static str,
    pub col_moves: &'static str,

    // Notação
    pub comment_hint_button: &'static str,
    pub promote: &'static str,
    pub promote_hint: &'static str,
    pub delete: &'static str,
    pub delete_hint: &'static str,

    // Erros
    pub err_invalid_fen: fn(&str) -> String,
    pub err_illegal_position: fn(&str) -> String,
    pub err_illegal_move: fn(&str, &str) -> String,
    pub err_unknown_node: &'static str,
    pub err_io: fn(&str) -> String,
    pub err_in_game: fn(usize, &str) -> String,
    pub err_engine_start: fn(&str, &str) -> String,
    pub err_engine_io: fn(&str) -> String,
    pub err_engine_timeout: fn(u64) -> String,
    pub err_engine_terminated: &'static str,
    pub err_engine_not_found: &'static str,
    pub err_network: fn(&str) -> String,
    pub err_http: fn(u16) -> String,
    pub err_user_not_found: fn(&str) -> String,
    pub err_invalid_username: fn(&str) -> String,
    pub err_rate_limited: &'static str,
    pub err_invalid_response: fn(&str) -> String,
}

impl Strings {
    pub fn time_class(&self, class: TimeClass) -> &'static str {
        match class {
            TimeClass::Bullet => self.tc_bullet,
            TimeClass::Blitz => self.tc_blitz,
            TimeClass::Rapid => self.tc_rapid,
            TimeClass::Daily => self.tc_daily,
        }
    }

    pub fn outcome(&self, outcome: Outcome) -> &'static str {
        match outcome {
            Outcome::Win => self.outcome_win,
            Outcome::Draw => self.outcome_draw,
            Outcome::Loss => self.outcome_loss,
        }
    }

    pub fn core_error(&self, e: &CoreError) -> String {
        match e {
            CoreError::InvalidFen(d) => (self.err_invalid_fen)(d),
            CoreError::IllegalPosition(d) => (self.err_illegal_position)(d),
            CoreError::IllegalMove { mv, fen } => (self.err_illegal_move)(mv, fen),
            CoreError::UnknownNode(_) => self.err_unknown_node.to_owned(),
        }
    }

    pub fn import_error(&self, e: &ImportError) -> String {
        match e {
            ImportError::Io(io) => (self.err_io)(&io.to_string()),
            ImportError::Game { game, source } => {
                (self.err_in_game)(*game, &self.core_error(source))
            }
            ImportError::Core(c) => self.core_error(c),
            ImportError::Empty => self.no_games_found.to_owned(),
            ImportError::Network(e) => (self.err_network)(e),
            ImportError::Http(status) => (self.err_http)(*status),
            ImportError::UserNotFound(u) => (self.err_user_not_found)(u),
            ImportError::InvalidUsername(u) => (self.err_invalid_username)(u),
            ImportError::RateLimited => self.err_rate_limited.to_owned(),
            ImportError::InvalidResponse(e) => (self.err_invalid_response)(e),
            ImportError::Cancelled => self.import_cancelled.to_owned(),
        }
    }

    pub fn download_error(&self, e: &crate::engine_download::DownloadError) -> String {
        use crate::engine_download::DownloadError as E;
        match e {
            E::Network(e) => self.import_error(e),
            E::NoBuild => self.err_download_no_build.to_owned(),
            E::BadRelease(e) => (self.err_download_bad_release)(e),
            E::NotInArchive => self.err_download_not_in_archive.to_owned(),
            E::Archive(e) => (self.err_download_archive)(e),
            E::Io(e) => (self.err_download_io)(&e.to_string()),
            E::NotAnEngine(e) => (self.err_download_not_engine)(&self.engine_error(e)),
        }
    }

    pub fn db_error(&self, e: &DbError) -> String {
        match e {
            DbError::Sqlite(e) => (self.err_db)(&e.to_string()),
            DbError::Io(e) => (self.err_db)(&e.to_string()),
            DbError::NotFound(_) => self.err_db_not_found.to_owned(),
            DbError::Corrupt { reason, .. } => (self.err_db_corrupt)(reason),
            DbError::TooNew(_) => self.err_db_too_new.to_owned(),
        }
    }

    pub fn engine_error(&self, e: &EngineError) -> String {
        match e {
            EngineError::Spawn { path, source } => {
                (self.err_engine_start)(&path.display().to_string(), &source.to_string())
            }
            EngineError::Io(io) => (self.err_engine_io)(&io.to_string()),
            EngineError::HandshakeTimeout(d) => (self.err_engine_timeout)(d.as_secs()),
            EngineError::Terminated => self.err_engine_terminated.to_owned(),
            EngineError::NotFound => self.err_engine_not_found.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_locale_tags_map_to_languages() {
        for (tag, lang) in [
            ("pt-BR", Some(Language::PortugueseBrazil)),
            ("pt_BR.UTF-8", Some(Language::PortugueseBrazil)),
            ("pt-PT", Some(Language::PortugueseBrazil)),
            ("es-419", Some(Language::Spanish)),
            ("es_ES@euro", Some(Language::Spanish)),
            ("EN-us", Some(Language::English)),
            ("de-DE", None),
            ("C", None),
            ("", None),
        ] {
            assert_eq!(Language::from_locale(tag), lang, "{tag}");
        }
    }

    #[test]
    fn english_is_default() {
        assert_eq!(Language::default(), Language::English);
    }

    #[test]
    fn serde_codes() {
        #[derive(Serialize, Deserialize)]
        struct W {
            lang: Language,
        }
        let text = toml::to_string(&W {
            lang: Language::PortugueseBrazil,
        })
        .unwrap();
        assert_eq!(text.trim(), r#"lang = "pt-BR""#);
        let back: W = toml::from_str(r#"lang = "es""#).unwrap();
        assert_eq!(back.lang, Language::Spanish);
    }

    #[test]
    fn languages_are_actually_translated() {
        let en = Language::English.strings();
        for lang in [Language::PortugueseBrazil, Language::Spanish] {
            let s = lang.strings();
            assert_ne!(s.menu_file, en.menu_file, "{lang:?}");
            assert_ne!(s.cancel, en.cancel, "{lang:?}");
            assert_ne!((s.games_loaded)(2), (en.games_loaded)(2), "{lang:?}");
        }
    }

    #[test]
    fn plurals_and_errors() {
        let en = Language::English.strings();
        assert_eq!((en.games_loaded)(1), "1 game loaded.");
        assert_eq!((en.games_loaded)(3), "3 games loaded.");
        for lang in Language::ALL {
            let s = lang.strings();
            let msg = s.import_error(&ImportError::Game {
                game: 2,
                source: CoreError::InvalidFen("x".into()),
            });
            assert!(msg.contains('2'), "{lang:?}: {msg}");
            assert_ne!(s.engine_error(&EngineError::NotFound), "");
        }
    }
}
