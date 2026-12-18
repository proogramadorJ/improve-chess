//! Fontes remotas de partidas.
//!
//! Planejado: implementações para a API do Lichess e para a API pública do
//! Chess.com. A interface é síncrona de propósito; a GUI executa as buscas em
//! uma thread separada.

use ic_core::Game;

use crate::ImportError;

/// Parâmetros de busca de partidas de um usuário em uma plataforma online.
#[derive(Debug, Clone, Default)]
pub struct UserGamesQuery {
    pub username: String,
    /// Número máximo de partidas a buscar (`None` = padrão da plataforma).
    pub max_games: Option<usize>,
}

/// Uma fonte de partidas (arquivo, Lichess, Chess.com...).
pub trait GameSource {
    /// Nome legível da fonte, para exibição na interface.
    fn name(&self) -> &str;

    /// Busca as partidas de um usuário.
    fn fetch_user_games(&self, query: &UserGamesQuery) -> Result<Vec<Game>, ImportError>;
}
