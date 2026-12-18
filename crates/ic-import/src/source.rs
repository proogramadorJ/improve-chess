//! Fontes remotas de partidas (Chess.com; Lichess planejado).
//!
//! A interface é síncrona de propósito; a GUI executa as buscas em uma thread
//! separada e acompanha o progresso pelo callback.

use std::ops::ControlFlow;

use ic_core::{Game, Headers};

use crate::ImportError;

/// Ritmo de jogo, deduzido da tag `TimeControl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeClass {
    Bullet,
    Blitz,
    Rapid,
    /// Partidas por correspondência (`1/86400` = um lance por dia).
    Daily,
}

impl TimeClass {
    pub const ALL: [Self; 4] = [Self::Bullet, Self::Blitz, Self::Rapid, Self::Daily];

    /// Classifica `TimeControl` (`180`, `180+2`, `1/86400`) como o Chess.com:
    /// tempo estimado = base + 40 × incremento; bullet < 3 min, blitz < 10 min.
    pub fn from_time_control(tc: &str) -> Option<Self> {
        let tc = tc.trim();
        if tc.contains('/') {
            return Some(Self::Daily);
        }
        let (base, inc) = tc.split_once('+').unwrap_or((tc, "0"));
        let base: u64 = base.parse().ok()?;
        let inc: u64 = inc.parse().ok()?;
        Some(match base + 40 * inc {
            0..180 => Self::Bullet,
            180..600 => Self::Blitz,
            _ => Self::Rapid,
        })
    }

    pub fn of(headers: &Headers) -> Option<Self> {
        headers.get("TimeControl").and_then(Self::from_time_control)
    }
}

/// Parâmetros de busca das partidas de um usuário.
#[derive(Debug, Clone, Default)]
pub struct UserGamesQuery {
    pub username: String,
    /// Quantos meses mais recentes buscar (`None` = todos).
    pub months: Option<usize>,
    /// Só meses a partir deste (`"AAAA/MM"`, inclusive): importação incremental.
    /// O mês da marca é baixado de novo, pois pode ter ficado incompleto.
    pub since: Option<String>,
    /// Ritmos aceitos (vazio = todos).
    pub time_classes: Vec<TimeClass>,
}

impl UserGamesQuery {
    pub fn accepts(&self, headers: &Headers) -> bool {
        self.time_classes.is_empty()
            || TimeClass::of(headers).is_some_and(|c| self.time_classes.contains(&c))
    }
}

/// Progresso de uma busca.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FetchProgress {
    /// Períodos (meses) já baixados.
    pub done: usize,
    pub total: usize,
    /// Partidas aceitas até agora.
    pub games: usize,
}

/// Resultado de uma busca. Partidas com erro são descartadas e contadas.
#[derive(Debug, Default)]
pub struct FetchedGames {
    /// Partidas, da mais recente para a mais antiga.
    pub games: Vec<Game>,
    pub skipped: usize,
    /// Marca do período mais recente baixado (`"AAAA/MM"`), para a próxima
    /// importação incremental.
    pub latest: Option<String>,
}

/// Uma fonte de partidas online.
pub trait GameSource {
    /// Nome legível da fonte, para exibição na interface.
    fn name(&self) -> &'static str;

    /// Busca as partidas de um usuário. `progress` é chamado a cada etapa;
    /// retornar `Break` cancela a busca com [`ImportError::Cancelled`].
    fn fetch_user_games(
        &self,
        query: &UserGamesQuery,
        progress: &mut dyn FnMut(FetchProgress) -> ControlFlow<()>,
    ) -> Result<FetchedGames, ImportError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_classes_follow_chess_com() {
        let c = TimeClass::from_time_control;
        assert_eq!(c("60"), Some(TimeClass::Bullet));
        assert_eq!(c("120+1"), Some(TimeClass::Bullet));
        assert_eq!(c("180+2"), Some(TimeClass::Blitz));
        assert_eq!(c("180"), Some(TimeClass::Blitz));
        assert_eq!(c("300+5"), Some(TimeClass::Blitz));
        assert_eq!(c("600"), Some(TimeClass::Rapid));
        assert_eq!(c("1/86400"), Some(TimeClass::Daily));
        assert_eq!(c("-"), None);
    }
}
