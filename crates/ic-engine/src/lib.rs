//! Integração com engines UCI (Stockfish e compatíveis).
//!
//! - [`uci`]: tipos e parser puro do protocolo UCI (sem I/O, fácil de testar).
//! - [`process`]: processo da engine, com uma thread leitora e um canal de eventos.
//! - [`analyzer`]: análise contínua ("kibitzer") que troca de posição com segurança.
//! - [`discovery`]: localização do executável do Stockfish em cada sistema.
//! - [`probe`]: identificação da engine (nome, versão, autor e opções).
//! - [`options`]: opções declaradas pela engine (`option name ... type ...`).

pub mod analyzer;
pub mod discovery;
pub mod error;
pub mod options;
pub mod probe;
pub mod process;
pub mod uci;

pub use analyzer::{AnalysisLine, AnalysisSettings, Analyzer, SearchPosition};
pub use error::EngineError;
pub use options::{OptionKind, UciOption};
pub use probe::EngineId;
pub use process::{EngineEvent, EngineProcess};
pub use uci::{Advantage, Score, UciInfo, UciMessage};
