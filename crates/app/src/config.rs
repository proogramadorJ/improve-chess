//! Configuração persistente do aplicativo (TOML no diretório de configuração do SO).
//!
//! - Linux: `~/.config/improve-chess/config.toml`
//! - macOS: `~/Library/Application Support/com.ImproveChess.improve-chess/config.toml`
//! - Windows: `%APPDATA%\ImproveChess\improve-chess\config\config.toml`

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};
use directories::ProjectDirs;
use ic_core::PlayerProfile;
use ic_engine::AnalysisSettings;
use serde::{Deserialize, Serialize};

use crate::i18n::Language;

/// Uma engine UCI cadastrada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineEntry {
    /// Nome exibido (editável).
    pub name: String,
    pub path: PathBuf,
    /// Opções UCI alteradas pelo usuário (nome → valor); as demais ficam no padrão.
    #[serde(default)]
    pub options: BTreeMap<String, String>,
}

impl EngineEntry {
    /// Engine com o nome tirado do arquivo (`stockfish-ubuntu-x86-64` → `Stockfish`).
    pub fn from_path(path: PathBuf) -> Self {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let base = stem.split(['-', '_']).next().unwrap_or("").trim();
        let mut name: String = base.chars().take(1).flat_map(char::to_uppercase).collect();
        name.extend(base.chars().skip(1));
        Self {
            name: if name.is_empty() {
                "Engine".to_owned()
            } else {
                name
            },
            path,
            options: BTreeMap::new(),
        }
    }

    pub fn option_list(&self) -> Vec<(String, String)> {
        self.options
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Idioma da interface (padrão: inglês).
    pub language: Language,
    /// Configuração antiga (uma só engine): lida e convertida em `engines`.
    #[serde(skip_serializing)]
    engine_path: Option<PathBuf>,
    /// Engines cadastradas. Vazia = usar o Stockfish detectado no sistema.
    pub engines: Vec<EngineEntry>,
    /// Índice da engine em uso em `engines`.
    pub active_engine: usize,
    pub engine_threads: u32,
    pub engine_hash_mb: u32,
    pub engine_multipv: u32,
    pub board_flipped: bool,
    /// Exibe a barra de avaliação ao lado do tabuleiro.
    pub show_eval_bar: bool,
    /// Último diretório usado em diálogos de arquivo.
    pub last_dir: Option<PathBuf>,
    /// Contas e nomes do usuário, para reconhecer as partidas dele.
    pub profile: PlayerProfile,
    /// Gira o tabuleiro para o lado do usuário ao abrir uma partida dele.
    pub orient_to_me: bool,
    /// Partidas usadas na árvore de aberturas.
    pub tree_filter: crate::ui::opening_tree::TreeFilter,
}

impl Default for AppConfig {
    fn default() -> Self {
        let a = AnalysisSettings::default();
        Self {
            language: Language::default(),
            engine_path: None,
            engines: Vec::new(),
            active_engine: 0,
            engine_threads: a.threads,
            engine_hash_mb: a.hash_mb,
            engine_multipv: a.multipv,
            board_flipped: false,
            show_eval_bar: true,
            last_dir: None,
            profile: PlayerProfile::default(),
            orient_to_me: true,
            tree_filter: crate::ui::opening_tree::TreeFilter::default(),
        }
    }
}

impl AppConfig {
    pub fn analysis_settings(&self) -> AnalysisSettings {
        AnalysisSettings {
            threads: self.engine_threads.max(1),
            hash_mb: self.engine_hash_mb.max(16),
            multipv: self.engine_multipv.clamp(1, 10),
        }
    }

    /// Converte a configuração antiga (`engine_path`) na lista de engines.
    fn migrate(&mut self) {
        if let Some(path) = self.engine_path.take()
            && !self.engines.iter().any(|e| e.path == path)
        {
            // A engine antiga era a única e a usada; as já cadastradas mantêm a escolha.
            if !self.engines.is_empty() {
                self.active_engine += 1;
            }
            self.engines.insert(0, EngineEntry::from_path(path));
        }
        if self.active_engine >= self.engines.len() {
            self.active_engine = 0;
        }
    }

    /// Engine a usar: a escolhida ou, sem nenhuma cadastrada, o Stockfish
    /// encontrado no sistema.
    pub fn active_engine(&self) -> Option<EngineEntry> {
        self.engines.get(self.active_engine).cloned().or_else(|| {
            ic_engine::discovery::find_stockfish().map(|path| EngineEntry {
                name: "Stockfish".to_owned(),
                path,
                options: BTreeMap::new(),
            })
        })
    }

    /// Caminho padrão do arquivo de configuração.
    pub fn default_path() -> Option<PathBuf> {
        ProjectDirs::from("com", "ImproveChess", "improve-chess")
            .map(|d| d.config_dir().join("config.toml"))
    }

    /// Pasta das engines baixadas pelo app (`engines/` no diretório de dados).
    pub fn engines_dir() -> Option<PathBuf> {
        ProjectDirs::from("com", "ImproveChess", "improve-chess")
            .map(|d| d.data_dir().join("engines"))
    }

    /// Caminho da base de partidas (`games.db` no diretório de dados do SO).
    /// `IC_DB=/caminho/games.db` usa outra base (testes, várias bases).
    pub fn database_path() -> Option<PathBuf> {
        std::env::var_os("IC_DB").map(PathBuf::from).or_else(|| {
            ProjectDirs::from("com", "ImproveChess", "improve-chess")
                .map(|d| d.data_dir().join("games.db"))
        })
    }

    /// Carrega a configuração; usa os padrões se o arquivo for inválido.
    ///
    /// Na primeira execução (arquivo inexistente), o idioma vem do sistema e a
    /// configuração é gravada, para a escolha valer nas próximas vezes.
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut cfg: Self = toml::from_str(&text).unwrap_or_else(|e| {
                    tracing::warn!("invalid config at {}: {e}", path.display());
                    Self::default()
                });
                cfg.migrate();
                cfg
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let cfg = Self::first_run(Language::system());
                if let Err(e) = cfg.save(path) {
                    tracing::warn!("could not save config: {e:#}");
                }
                cfg
            }
            Err(e) => {
                tracing::warn!("could not read config at {}: {e}", path.display());
                Self::default()
            }
        }
    }

    /// Configuração inicial no idioma do sistema.
    fn first_run(language: Language) -> Self {
        tracing::info!("first run: interface language {language:?}");
        Self {
            language,
            ..Self::default()
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let text = toml::to_string_pretty(self)?;
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_saves_the_detected_language() {
        let dir = std::env::temp_dir().join(format!("ic-cfg-test-{}", std::process::id()));
        let path = dir.join("config.toml");
        let _ = std::fs::remove_dir_all(&dir);
        let first = AppConfig::load(&path);
        assert_eq!(first.language, Language::system());
        assert!(path.exists());
        // Depois de salvo, a escolha do usuário vale (não é detectada de novo).
        let mut cfg = first;
        cfg.language = Language::Spanish;
        cfg.save(&path).unwrap();
        assert_eq!(AppConfig::load(&path).language, Language::Spanish);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn engines_roundtrip_and_old_config_migrates() {
        let mut sf = EngineEntry::from_path(PathBuf::from("/opt/stockfish-ubuntu-x86-64-avx2"));
        assert_eq!(sf.name, "Stockfish");
        sf.options.insert("Skill Level".into(), "10".into());
        let cfg = AppConfig {
            engines: vec![sf, EngineEntry::from_path(PathBuf::from("/opt/lc0"))],
            active_engine: 1,
            ..AppConfig::default()
        };
        let text = toml::to_string_pretty(&cfg).unwrap();
        let back: AppConfig = toml::from_str(&text).unwrap();
        assert_eq!(back.engines, cfg.engines);
        assert_eq!(back.engines[1].name, "Lc0");
        assert_eq!(back.active_engine, 1);
        assert_eq!(back.active_engine().unwrap().name, "Lc0");

        let mut old: AppConfig = toml::from_str("engine_path = \"/usr/bin/stockfish\"").unwrap();
        old.migrate();
        assert_eq!(old.engines.len(), 1);
        assert_eq!(old.engines[0].path, PathBuf::from("/usr/bin/stockfish"));
        assert!(!toml::to_string(&old).unwrap().contains("engine_path"));
    }

    #[test]
    fn profile_roundtrip() {
        let mut cfg = AppConfig::default();
        cfg.profile.chess_com.push("PedroXadrez".into());
        cfg.profile.names.push("Silva, Pedro".into());
        let text = toml::to_string_pretty(&cfg).unwrap();
        assert!(text.contains("[profile]"), "{text}");
        let back: AppConfig = toml::from_str(&text).unwrap();
        assert_eq!(back.profile, cfg.profile);
        assert!(back.orient_to_me);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let cfg: AppConfig = toml::from_str("board_flipped = true").unwrap();
        assert!(cfg.board_flipped);
        assert_eq!(cfg.engine_multipv, AppConfig::default().engine_multipv);
    }
}
