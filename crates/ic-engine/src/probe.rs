//! Identificação de uma engine: nome, versão e autor.
//!
//! Abre a engine, faz o handshake UCI (`uci` → `id name`/`id author` → `uciok`)
//! e a encerra. Bloqueia por até alguns segundos: chame fora da thread da GUI.

use std::{path::Path, process::Command};

use crate::{EngineError, EngineProcess, UciOption};

/// Identificação informada pela engine em `id name` / `id author`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineId {
    /// Texto completo de `id name` (ex.: `Stockfish 17.1`).
    pub full_name: String,
    pub author: String,
    /// Opções declaradas pela engine.
    pub options: Vec<UciOption>,
}

impl EngineId {
    /// Separa nome e versão: `"Stockfish 17.1"` → `("Stockfish", Some("17.1"))`.
    ///
    /// A versão começa no primeiro termo iniciado por dígito ou por `dev`
    /// (builds de desenvolvimento do Stockfish, ex.: `dev-20250101-abc123`).
    pub fn name_and_version(&self) -> (&str, Option<&str>) {
        let s = self.full_name.trim();
        let mut offset = 0;
        for word in s.split(' ') {
            let looks_like_version = word.starts_with(|c: char| c.is_ascii_digit())
                || word.starts_with("dev")
                || (word.starts_with(['v', 'V'])
                    && word[1..].starts_with(|c: char| c.is_ascii_digit()));
            if offset > 0 && looks_like_version {
                return (s[..offset].trim_end(), Some(&s[offset..]));
            }
            offset += word.len() + 1;
        }
        (s, None)
    }
}

impl From<&EngineProcess> for EngineId {
    fn from(engine: &EngineProcess) -> Self {
        Self {
            full_name: engine.name().to_owned(),
            author: engine.author().to_owned(),
            options: engine.options().to_vec(),
        }
    }
}

/// Identifica a engine no caminho informado.
pub fn probe(path: impl AsRef<Path>) -> Result<EngineId, EngineError> {
    let engine = EngineProcess::spawn(path, None)?;
    Ok(EngineId::from(&engine))
}

/// Como [`probe`], com um [`Command`] já configurado.
pub fn probe_command(cmd: Command) -> Result<EngineId, EngineError> {
    let engine = EngineProcess::spawn_command(cmd, None)?;
    Ok(EngineId::from(&engine))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> EngineId {
        EngineId {
            full_name: name.to_owned(),
            author: String::new(),
            options: Vec::new(),
        }
    }

    #[test]
    fn splits_name_and_version() {
        assert_eq!(
            id("Stockfish 17.1").name_and_version(),
            ("Stockfish", Some("17.1"))
        );
        assert_eq!(
            id("Stockfish dev-20250101-abc123").name_and_version(),
            ("Stockfish", Some("dev-20250101-abc123"))
        );
        assert_eq!(
            id("Komodo Dragon 3.3").name_and_version(),
            ("Komodo Dragon", Some("3.3"))
        );
        assert_eq!(
            id("Lc0 v0.31.2").name_and_version(),
            ("Lc0", Some("v0.31.2"))
        );
        assert_eq!(id("MinhaEngine").name_and_version(), ("MinhaEngine", None));
    }
}
