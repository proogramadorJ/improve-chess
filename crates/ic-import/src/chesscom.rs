//! Importação pela API pública do Chess.com (<https://www.chess.com/news/view/published-data-api>).
//!
//! - `GET /pub/player/{user}/games/archives` → lista de meses com partidas;
//! - `GET /pub/player/{user}/games/{AAAA}/{MM}/pgn` → PGN do mês.
//!
//! A API não exige autenticação, mas pede requisições em série (em paralelo
//! ela responde 429); por isso os meses são baixados um por vez.

use std::{ops::ControlFlow, time::Duration};

use serde::Deserialize;

use crate::{
    ImportError,
    http::HttpClient,
    pgn::read_pgn_str,
    source::{FetchProgress, FetchedGames, GameSource, UserGamesQuery},
};

const API: &str = "https://api.chess.com/pub/player";

/// Um mês com partidas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Archive {
    pub year: u16,
    pub month: u8,
}

impl Archive {
    /// Marca de importação (`"2025/01"`).
    pub fn mark(&self) -> String {
        format!("{}/{:02}", self.year, self.month)
    }

    pub fn parse(mark: &str) -> Option<Self> {
        let (y, m) = mark.trim().split_once('/')?;
        let month = m.parse().ok().filter(|m| (1..=12).contains(m))?;
        Some(Self {
            year: y.parse().ok()?,
            month,
        })
    }
}

/// Cliente da API do Chess.com.
#[derive(Debug)]
pub struct ChessCom<C> {
    client: C,
    /// Espera antes de repetir uma requisição recusada com 429.
    retry_delay: Duration,
}

impl<C: HttpClient> ChessCom<C> {
    pub fn new(client: C) -> Self {
        Self {
            client,
            retry_delay: Duration::from_secs(3),
        }
    }

    /// Altera a espera após um 429 (útil em testes).
    #[must_use]
    pub fn with_retry_delay(mut self, delay: Duration) -> Self {
        self.retry_delay = delay;
        self
    }

    /// Meses com partidas do usuário, do mais antigo para o mais recente.
    pub fn archives(&self, username: &str) -> Result<Vec<Archive>, ImportError> {
        #[derive(Deserialize)]
        struct Archives {
            archives: Vec<String>,
        }
        let user = normalize_username(username)?;
        let body = self.get(&format!("{API}/{user}/games/archives"), username)?;
        let parsed: Archives =
            serde_json::from_str(&body).map_err(|e| ImportError::InvalidResponse(e.to_string()))?;
        let mut archives: Vec<Archive> = parsed
            .archives
            .iter()
            .filter_map(|url| parse_archive_url(url))
            .collect();
        archives.sort_unstable();
        Ok(archives)
    }

    /// PGN de todas as partidas do usuário em um mês.
    pub fn month_pgn(&self, username: &str, archive: Archive) -> Result<String, ImportError> {
        let user = normalize_username(username)?;
        let Archive { year, month } = archive;
        self.get(
            &format!("{API}/{user}/games/{year}/{month:02}/pgn"),
            username,
        )
    }

    fn get(&self, url: &str, username: &str) -> Result<String, ImportError> {
        let mut response = self.client.get(url)?;
        if response.status == 429 {
            tracing::info!("chess.com rate limit; retrying in {:?}", self.retry_delay);
            std::thread::sleep(self.retry_delay);
            response = self.client.get(url)?;
        }
        match response.status {
            200 => Ok(response.body),
            404 => Err(ImportError::UserNotFound(username.trim().to_owned())),
            429 => Err(ImportError::RateLimited),
            status => Err(ImportError::Http(status)),
        }
    }
}

impl<C: HttpClient> GameSource for ChessCom<C> {
    fn name(&self) -> &'static str {
        "Chess.com"
    }

    fn fetch_user_games(
        &self,
        query: &UserGamesQuery,
        progress: &mut dyn FnMut(FetchProgress) -> ControlFlow<()>,
    ) -> Result<FetchedGames, ImportError> {
        let mut archives = self.archives(&query.username)?;
        // Mais recentes primeiro: limita pelos últimos N meses.
        archives.reverse();
        if let Some(since) = query.since.as_deref().and_then(Archive::parse) {
            archives.retain(|a| *a >= since);
        }
        if let Some(n) = query.months {
            archives.truncate(n);
        }
        let latest = archives.first().map(Archive::mark);

        let mut state = FetchProgress {
            done: 0,
            total: archives.len(),
            games: 0,
        };
        let mut result = FetchedGames {
            latest,
            ..FetchedGames::default()
        };
        if progress(state).is_break() {
            return Err(ImportError::Cancelled);
        }
        for archive in archives {
            let pgn = self.month_pgn(&query.username, archive)?;
            let parsed = read_pgn_str(&pgn).unwrap_or_default();
            result.skipped += parsed.errors.len();
            result.games.extend(
                parsed
                    .games
                    .into_iter()
                    .filter(|g| query.accepts(&g.headers)),
            );

            state.done += 1;
            state.games = result.games.len();
            if progress(state).is_break() {
                return Err(ImportError::Cancelled);
            }
        }
        // A ordem dentro de cada mês não é garantida pela API.
        result
            .games
            .sort_by_cached_key(|g| std::cmp::Reverse(start_time(&g.headers)));
        Ok(result)
    }
}

/// Início da partida (`AAAA.MM.DD HH:MM:SS`, em UTC quando disponível), para ordenar.
fn start_time(headers: &ic_core::Headers) -> String {
    let date = headers
        .get("UTCDate")
        .or_else(|| headers.get("Date"))
        .unwrap_or("");
    let time = headers
        .get("UTCTime")
        .or_else(|| headers.get("StartTime"))
        .unwrap_or("");
    format!("{date} {time}")
}

/// Valida o nome (letras, dígitos, `_` e `-`) e o põe em minúsculas, como a API exige.
fn normalize_username(username: &str) -> Result<String, ImportError> {
    let user = username.trim();
    let valid = !user.is_empty()
        && user.len() <= 50
        && user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if valid {
        Ok(user.to_ascii_lowercase())
    } else {
        Err(ImportError::InvalidUsername(user.to_owned()))
    }
}

/// `.../games/2024/01` → `Archive { 2024, 1 }`.
fn parse_archive_url(url: &str) -> Option<Archive> {
    let mut parts = url.trim_end_matches('/').rsplit('/');
    let month = parts
        .next()?
        .parse()
        .ok()
        .filter(|m| (1..=12).contains(m))?;
    let year = parts.next()?.parse().ok()?;
    Some(Archive { year, month })
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, sync::Mutex};

    use super::*;
    use crate::http::HttpResponse;
    use crate::source::TimeClass;

    /// Servidor falso: respostas por URL e registro das requisições.
    #[derive(Default)]
    struct FakeHttp {
        responses: Mutex<HashMap<String, Vec<HttpResponse>>>,
        requests: Mutex<Vec<String>>,
    }

    impl FakeHttp {
        fn on(self, path: &str, status: u16, body: &str) -> Self {
            self.responses
                .lock()
                .unwrap()
                .entry(format!("{API}/{path}"))
                .or_default()
                .push(HttpResponse {
                    status,
                    body: body.to_owned(),
                });
            self
        }
    }

    impl HttpClient for FakeHttp {
        fn get(&self, url: &str) -> Result<HttpResponse, ImportError> {
            self.requests.lock().unwrap().push(url.to_owned());
            let mut map = self.responses.lock().unwrap();
            let queue = map.get_mut(url).filter(|q| !q.is_empty());
            Ok(queue.map_or(
                HttpResponse {
                    status: 404,
                    body: String::new(),
                },
                |q| q.remove(0),
            ))
        }
    }

    fn game(date: &str, tc: &str, white: &str) -> String {
        format!(
            "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[UTCDate \"{date}\"]\n[White \"{white}\"]\n\
             [Black \"Rival\"]\n[Result \"1-0\"]\n[TimeControl \"{tc}\"]\n\n\
             1. e4 {{[%clk 0:03:00]}} 1... e5 {{[%clk 0:02:59]}} 1-0\n\n"
        )
    }

    fn archives_json(months: &[&str]) -> String {
        let urls: Vec<String> = months
            .iter()
            .map(|m| format!("\"{API}/pedro/games/{m}\""))
            .collect();
        format!("{{\"archives\":[{}]}}", urls.join(","))
    }

    fn fake() -> FakeHttp {
        FakeHttp::default()
            .on(
                "pedro/games/archives",
                200,
                &archives_json(&["2024/11", "2024/12", "2025/01"]),
            )
            .on(
                "pedro/games/2025/01/pgn",
                200,
                &(game("2025.01.02", "180", "a") + &game("2025.01.05", "600", "b")),
            )
            .on(
                "pedro/games/2024/12/pgn",
                200,
                // Mais recente primeiro (o mês de janeiro vem ao contrário).
                &(game("2024.12.30", "60", "c") + &game("2024.12.01", "60", "e")),
            )
            .on(
                "pedro/games/2024/11/pgn",
                200,
                &game("2024.11.01", "180", "d"),
            )
    }

    fn fetch(api: &ChessCom<FakeHttp>, query: &UserGamesQuery) -> FetchedGames {
        api.fetch_user_games(query, &mut |_| ControlFlow::Continue(()))
            .unwrap()
    }

    fn whites(fetched: &FetchedGames) -> Vec<&str> {
        fetched.games.iter().map(|g| g.headers.white()).collect()
    }

    #[test]
    fn fetches_latest_months_newest_first() {
        let api = ChessCom::new(fake());
        let q = UserGamesQuery {
            username: " Pedro ".into(),
            months: Some(2),
            ..UserGamesQuery::default()
        };
        let fetched = fetch(&api, &q);
        assert_eq!(whites(&fetched), ["b", "a", "c", "e"]);
        // O relógio vem separado do comentário.
        let first = &fetched.games[0];
        assert_eq!(first.node(first.mainline()[0]).clock_tenths(), Some(1800));
        let requests = api.client.requests.lock().unwrap();
        assert!(
            !requests.iter().any(|r| r.contains("2024/11")),
            "{requests:?}"
        );
    }

    #[test]
    fn filters_by_time_class_and_reports_progress() {
        let api = ChessCom::new(fake());
        let q = UserGamesQuery {
            username: "pedro".into(),
            months: None,
            time_classes: vec![TimeClass::Blitz],
            since: None,
        };
        let mut steps = Vec::new();
        let fetched = api
            .fetch_user_games(&q, &mut |p| {
                steps.push((p.done, p.total, p.games));
                ControlFlow::Continue(())
            })
            .unwrap();
        assert_eq!(whites(&fetched), ["a", "d"]);
        assert_eq!(steps, [(0, 3, 0), (1, 3, 1), (2, 3, 1), (3, 3, 2)]);
    }

    #[test]
    fn cancel_stops_downloading() {
        let api = ChessCom::new(fake());
        let q = UserGamesQuery {
            username: "pedro".into(),
            ..UserGamesQuery::default()
        };
        let err = api
            .fetch_user_games(&q, &mut |p| {
                if p.done == 1 {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            })
            .unwrap_err();
        assert!(matches!(err, ImportError::Cancelled));
        assert_eq!(api.client.requests.lock().unwrap().len(), 2);
    }

    #[test]
    fn unknown_user_and_invalid_names() {
        let api = ChessCom::new(fake());
        assert!(matches!(
            api.archives("ninguem").unwrap_err(),
            ImportError::UserNotFound(u) if u == "ninguem"
        ));
        for bad in ["", "a/b", "../x", "nome com espaço"] {
            assert!(matches!(
                api.archives(bad).unwrap_err(),
                ImportError::InvalidUsername(_)
            ));
        }
        assert_eq!(api.client.requests.lock().unwrap().len(), 1);
    }

    #[test]
    fn retries_once_after_rate_limit() {
        let http = FakeHttp::default().on("pedro/games/archives", 429, "").on(
            "pedro/games/archives",
            200,
            &archives_json(&["2025/01"]),
        );
        let api = ChessCom::new(http).with_retry_delay(Duration::ZERO);
        assert_eq!(
            api.archives("pedro").unwrap(),
            [Archive {
                year: 2025,
                month: 1
            }]
        );

        let http = FakeHttp::default().on("pedro/games/archives", 429, "").on(
            "pedro/games/archives",
            429,
            "",
        );
        let api = ChessCom::new(http).with_retry_delay(Duration::ZERO);
        assert!(matches!(
            api.archives("pedro").unwrap_err(),
            ImportError::RateLimited
        ));
    }

    #[test]
    fn invalid_json_is_reported() {
        let api = ChessCom::new(FakeHttp::default().on("pedro/games/archives", 200, "<html>"));
        assert!(matches!(
            api.archives("pedro").unwrap_err(),
            ImportError::InvalidResponse(_)
        ));
    }

    #[test]
    fn incremental_import_starts_at_the_mark() {
        let api = ChessCom::new(fake());
        let q = UserGamesQuery {
            username: "pedro".into(),
            since: Some("2024/12".into()),
            ..UserGamesQuery::default()
        };
        let fetched = fetch(&api, &q);
        assert_eq!(whites(&fetched), ["b", "a", "c", "e"]);
        assert_eq!(fetched.latest.as_deref(), Some("2025/01"));
        assert!(
            !api.client
                .requests
                .lock()
                .unwrap()
                .iter()
                .any(|r| r.contains("2024/11"))
        );
        assert_eq!(
            Archive::parse("2024/7"),
            Some(Archive {
                year: 2024,
                month: 7
            })
        );
        assert_eq!(Archive::parse("lixo"), None);
    }

    #[test]
    fn archive_urls() {
        assert_eq!(
            parse_archive_url("https://api.chess.com/pub/player/x/games/2023/07"),
            Some(Archive {
                year: 2023,
                month: 7
            })
        );
        assert_eq!(
            parse_archive_url("https://api.chess.com/pub/player/x/games/2023/13"),
            None
        );
    }
}

/// Teste contra a API real (rede). Rode com `cargo test -p ic-import -- --ignored`.
#[cfg(test)]
mod live {
    use super::*;
    use crate::http::UreqClient;

    #[test]
    #[ignore = "acessa a API real do Chess.com"]
    fn fetches_a_real_month() {
        let api = ChessCom::new(UreqClient::new());
        let archives = api.archives("hikaru").unwrap();
        let first = *archives.first().unwrap();
        let pgn = api.month_pgn("hikaru", first).unwrap();
        let parsed = read_pgn_str(&pgn).unwrap();
        assert!(!parsed.games.is_empty());
        assert!(matches!(
            api.archives("this-user-should-not-exist-zz9"),
            Err(ImportError::UserNotFound(_))
        ));
    }
}
