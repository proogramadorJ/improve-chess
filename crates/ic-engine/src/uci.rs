//! Parser puro das mensagens UCI enviadas pela engine (engine → GUI).

use std::fmt;

use shakmaty::uci::UciMove;

/// Avaliação de uma linha, sempre do ponto de vista de quem tem a vez
/// (como a engine reporta). Use [`Score::white_pov`] para normalizar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Score {
    /// Centipeões.
    Cp(i32),
    /// Mate em N lances (negativo = levando mate).
    Mate(i32),
}

impl Score {
    /// Converte para o ponto de vista das brancas.
    #[must_use]
    pub fn white_pov(self, white_to_move: bool) -> Score {
        if white_to_move {
            return self;
        }
        match self {
            Score::Cp(cp) => Score::Cp(-cp),
            Score::Mate(m) => Score::Mate(-m),
        }
    }
}

impl fmt::Display for Score {
    /// Formato estilo ChessBase: `+0.35`, `-1.20`, `#5`, `#-3`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Score::Cp(cp) => {
                let sign = if cp >= 0 { '+' } else { '-' };
                let abs = cp.unsigned_abs();
                write!(f, "{sign}{}.{:02}", abs / 100, abs % 100)
            }
            Score::Mate(m) => write!(f, "#{m}"),
        }
    }
}

/// Conteúdo de uma linha `info` relevante para a análise.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UciInfo {
    pub depth: Option<u32>,
    pub seldepth: Option<u32>,
    pub multipv: Option<u32>,
    pub score: Option<Score>,
    /// `true` se o score é apenas um limite (`lowerbound`/`upperbound`).
    pub bound: bool,
    pub nodes: Option<u64>,
    pub nps: Option<u64>,
    pub time_ms: Option<u64>,
    pub hashfull: Option<u32>,
    pub pv: Vec<UciMove>,
    pub currmove: Option<UciMove>,
    pub currmovenumber: Option<u32>,
    pub string: Option<String>,
}

/// Mensagem recebida da engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UciMessage {
    IdName(String),
    IdAuthor(String),
    UciOk,
    ReadyOk,
    /// Declaração de opção (`option name Threads type spin ...`), mantida crua.
    Option(String),
    Info(Box<UciInfo>),
    BestMove {
        best: Option<UciMove>,
        ponder: Option<UciMove>,
    },
    /// Qualquer outra linha (avisos, banner, etc.).
    Unknown(String),
}

/// Interpreta uma linha de saída da engine.
pub fn parse_line(line: &str) -> UciMessage {
    let line = line.trim();
    let mut tokens = line.split_whitespace();
    match tokens.next() {
        Some("id") => match tokens.next() {
            Some("name") => UciMessage::IdName(rest(line, "name")),
            Some("author") => UciMessage::IdAuthor(rest(line, "author")),
            _ => UciMessage::Unknown(line.to_owned()),
        },
        Some("uciok") => UciMessage::UciOk,
        Some("readyok") => UciMessage::ReadyOk,
        Some("option") => UciMessage::Option(rest(line, "option")),
        Some("info") => UciMessage::Info(Box::new(parse_info(tokens))),
        Some("bestmove") => {
            let best = tokens.next().and_then(parse_move);
            let ponder = match tokens.next() {
                Some("ponder") => tokens.next().and_then(parse_move),
                _ => None,
            };
            UciMessage::BestMove { best, ponder }
        }
        _ => UciMessage::Unknown(line.to_owned()),
    }
}

/// Texto após a primeira ocorrência de `keyword`.
fn rest(line: &str, keyword: &str) -> String {
    line.split_once(keyword)
        .map(|(_, r)| r.trim().to_owned())
        .unwrap_or_default()
}

fn parse_move(s: &str) -> Option<UciMove> {
    match s {
        "(none)" | "0000" => None,
        _ => s.parse().ok(),
    }
}

fn parse_info<'a>(mut tokens: impl Iterator<Item = &'a str>) -> UciInfo {
    fn num<'a, T: std::str::FromStr>(tokens: &mut impl Iterator<Item = &'a str>) -> Option<T> {
        tokens.next().and_then(|t| t.parse().ok())
    }

    let mut info = UciInfo::default();
    while let Some(tok) = tokens.next() {
        match tok {
            "depth" => info.depth = num(&mut tokens),
            "seldepth" => info.seldepth = num(&mut tokens),
            "multipv" => info.multipv = num(&mut tokens),
            "nodes" => info.nodes = num(&mut tokens),
            "nps" => info.nps = num(&mut tokens),
            "time" => info.time_ms = num(&mut tokens),
            "hashfull" => info.hashfull = num(&mut tokens),
            "currmovenumber" => info.currmovenumber = num(&mut tokens),
            "currmove" => info.currmove = tokens.next().and_then(parse_move),
            "score" => match tokens.next() {
                Some("cp") => info.score = num(&mut tokens).map(Score::Cp),
                Some("mate") => info.score = num(&mut tokens).map(Score::Mate),
                _ => {}
            },
            "lowerbound" | "upperbound" => info.bound = true,
            "pv" => {
                // `pv` é sempre o último campo da linha.
                info.pv = tokens.by_ref().filter_map(parse_move).collect();
            }
            "string" => {
                let s: Vec<&str> = tokens.by_ref().collect();
                info.string = Some(s.join(" "));
            }
            _ => {}
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_info_line() {
        let line = "info depth 24 seldepth 33 multipv 2 score cp -35 nodes 1234567 nps 987654 \
                    hashfull 120 time 1250 pv e7e5 g1f3 b8c6";
        let UciMessage::Info(info) = parse_line(line) else {
            panic!("esperado Info");
        };
        assert_eq!(info.depth, Some(24));
        assert_eq!(info.multipv, Some(2));
        assert_eq!(info.score, Some(Score::Cp(-35)));
        assert_eq!(info.nps, Some(987_654));
        assert_eq!(info.pv.len(), 3);
        assert_eq!(info.pv[0].to_string(), "e7e5");
    }

    #[test]
    fn parses_mate_and_bounds() {
        let UciMessage::Info(info) = parse_line("info depth 10 score mate -3 lowerbound pv a1a2")
        else {
            panic!()
        };
        assert_eq!(info.score, Some(Score::Mate(-3)));
        assert!(info.bound);
    }

    #[test]
    fn parses_bestmove_and_id() {
        assert_eq!(
            parse_line("bestmove e2e4 ponder e7e5"),
            UciMessage::BestMove {
                best: Some("e2e4".parse().unwrap()),
                ponder: Some("e7e5".parse().unwrap()),
            }
        );
        assert_eq!(
            parse_line("bestmove (none)"),
            UciMessage::BestMove {
                best: None,
                ponder: None
            }
        );
        assert_eq!(
            parse_line("id name Stockfish 17"),
            UciMessage::IdName("Stockfish 17".into())
        );
    }

    #[test]
    fn score_display_and_pov() {
        assert_eq!(Score::Cp(35).to_string(), "+0.35");
        assert_eq!(Score::Cp(-120).to_string(), "-1.20");
        assert_eq!(Score::Cp(-5).to_string(), "-0.05");
        assert_eq!(Score::Mate(5).to_string(), "#5");
        assert_eq!(Score::Cp(50).white_pov(false), Score::Cp(-50));
        assert_eq!(Score::Mate(2).white_pov(false), Score::Mate(-2));
    }
}
