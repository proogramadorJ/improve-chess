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

use ic_core::CoreError;
use ic_engine::EngineError;
use ic_import::ImportError;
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
    pub detected: &'static str,
    pub not_found_on_path: &'static str,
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
}

impl Strings {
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
