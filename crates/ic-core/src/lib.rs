//! Modelo de domínio do Improve Chess.
//!
//! Este crate não depende de GUI nem de I/O: contém apenas a representação de
//! uma partida (cabeçalhos + árvore de lances com variantes, comentários e NAGs)
//! e utilitários de posição (FEN).
//!
//! As regras do xadrez (geração de lances, SAN, FEN) são delegadas ao crate
//! [`shakmaty`], que é reexportado para conveniência.

pub mod annotation;
pub mod error;
pub mod fen;
pub mod game;
pub mod headers;
pub mod nag;
pub mod opening;
pub mod opening_book;
pub mod player;

pub use error::CoreError;
pub use game::{Game, MoveNode, NodeId};
pub use headers::Headers;
pub use nag::Nag;
pub use opening::Opening;
pub use player::{Outcome, Platform, PlayerProfile};
pub use shakmaty;
