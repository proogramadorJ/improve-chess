//! Leitura de PGN usando o parser em streaming do `pgn-reader`.

use std::{io::Read, ops::ControlFlow};

use ic_core::{CoreError, Game, Headers, Nag, NodeId, fen::parse_fen};
use pgn_reader::{Outcome, RawComment, RawTag, Reader, SanPlus, Skip, Visitor};
use shakmaty::Chess;

use crate::ImportError;

/// Resultado da leitura de um arquivo PGN: partidas válidas e erros por partida.
///
/// Uma partida inválida não interrompe a leitura das demais.
#[derive(Debug, Default)]
pub struct ParsedGames {
    pub games: Vec<Game>,
    pub errors: Vec<ImportError>,
}

/// Lê todas as partidas de um leitor PGN.
pub fn read_pgn<R: Read>(input: R) -> Result<ParsedGames, ImportError> {
    let mut reader = Reader::new(input);
    let mut builder = GameBuilder::default();
    let mut out = ParsedGames::default();
    while let Some(result) = reader.read_game(&mut builder)? {
        match result {
            Ok(game) => out.games.push(game),
            Err(err) => {
                tracing::warn!(%err, "skipping invalid game");
                out.errors.push(err);
            }
        }
    }
    Ok(out)
}

/// Lê todas as partidas de uma string PGN.
pub fn read_pgn_str(pgn: &str) -> Result<ParsedGames, ImportError> {
    read_pgn(pgn.as_bytes())
}

#[derive(Debug, Default)]
struct GameBuilder {
    /// Índice (base 1) da partida atual.
    index: usize,
}

#[derive(Debug)]
struct Tags {
    headers: Headers,
    start: Option<Chess>,
}

#[derive(Debug)]
struct Movetext {
    game: Game,
    current: NodeId,
    /// Nós de onde cada variante aberta partiu, para retornar em `)`.
    stack: Vec<NodeId>,
    /// Comentário lido antes do primeiro lance de uma variante.
    pending_comment: Option<String>,
    /// `true` logo após `(` — ainda não houve lance na variante.
    at_variation_start: bool,
}

type Output = Result<Game, ImportError>;

impl GameBuilder {
    fn error(&self, source: CoreError) -> ImportError {
        ImportError::Game {
            game: self.index,
            source,
        }
    }
}

fn append(slot: &mut Option<String>, text: String) {
    match slot {
        Some(existing) => {
            existing.push(' ');
            existing.push_str(&text);
        }
        None => *slot = Some(text),
    }
}

impl Visitor for GameBuilder {
    type Tags = Tags;
    type Movetext = Movetext;
    type Output = Output;

    fn begin_tags(&mut self) -> ControlFlow<Output, Tags> {
        self.index += 1;
        ControlFlow::Continue(Tags {
            headers: Headers::empty(),
            start: None,
        })
    }

    fn tag(&mut self, tags: &mut Tags, name: &[u8], value: RawTag<'_>) -> ControlFlow<Output> {
        let name = String::from_utf8_lossy(name).into_owned();
        let value = value.decode_utf8_lossy().into_owned();
        if name.eq_ignore_ascii_case("FEN") {
            match parse_fen(&value) {
                Ok(pos) => tags.start = Some(pos),
                Err(e) => return ControlFlow::Break(Err(self.error(e))),
            }
        }
        tags.headers.set(name, value);
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, tags: Tags) -> ControlFlow<Output, Movetext> {
        let mut game = Game::from_position(tags.start.unwrap_or_default());
        game.headers = tags.headers;
        ControlFlow::Continue(Movetext {
            game,
            current: NodeId::ROOT,
            stack: Vec::new(),
            pending_comment: None,
            at_variation_start: false,
        })
    }

    fn san(&mut self, mt: &mut Movetext, san_plus: SanPlus) -> ControlFlow<Output> {
        let pos = mt.game.position(mt.current);
        let Ok(mv) = san_plus.san.to_move(pos) else {
            let err = CoreError::IllegalMove {
                mv: san_plus.to_string(),
                fen: ic_core::fen::to_fen(pos),
            };
            return ControlFlow::Break(Err(self.error(err)));
        };
        match mt.game.add_move(mt.current, mv) {
            Ok(id) => {
                mt.current = id;
                mt.at_variation_start = false;
                if let Some(c) = mt.pending_comment.take() {
                    mt.game.node_mut(id).starting_comment = Some(c);
                }
                ControlFlow::Continue(())
            }
            Err(e) => ControlFlow::Break(Err(self.error(e))),
        }
    }

    fn nag(&mut self, mt: &mut Movetext, nag: pgn_reader::Nag) -> ControlFlow<Output> {
        if mt.current != NodeId::ROOT {
            let node = mt.game.node_mut(mt.current);
            let nag = Nag(nag.0);
            if !node.nags.contains(&nag) {
                node.nags.push(nag);
            }
        }
        ControlFlow::Continue(())
    }

    fn comment(&mut self, mt: &mut Movetext, comment: RawComment<'_>) -> ControlFlow<Output> {
        let text = String::from_utf8_lossy(comment.as_bytes())
            .trim()
            .to_owned();
        if text.is_empty() {
            return ControlFlow::Continue(());
        }
        if mt.at_variation_start {
            append(&mut mt.pending_comment, text);
        } else if mt.current == NodeId::ROOT {
            append(&mut mt.game.game_comment, text);
        } else {
            // `[%clk ...]` e afins ficam no nó, fora do texto exibido.
            let (text, commands) = ic_core::annotation::split_commands(&text);
            let node = mt.game.node_mut(mt.current);
            node.commands.extend(commands);
            if !text.is_empty() {
                append(&mut node.comment, text);
            }
        }
        ControlFlow::Continue(())
    }

    fn begin_variation(&mut self, mt: &mut Movetext) -> ControlFlow<Output, Skip> {
        // Uma variante é uma alternativa ao último lance jogado.
        match mt.game.node(mt.current).parent() {
            Some(parent) => {
                mt.stack.push(mt.current);
                mt.current = parent;
                mt.at_variation_start = true;
                ControlFlow::Continue(Skip(false))
            }
            // Variante antes de qualquer lance: inválida, ignoramos.
            None => ControlFlow::Continue(Skip(true)),
        }
    }

    fn end_variation(&mut self, mt: &mut Movetext) -> ControlFlow<Output> {
        if let Some(prev) = mt.stack.pop() {
            mt.current = prev;
        }
        mt.at_variation_start = false;
        mt.pending_comment = None;
        ControlFlow::Continue(())
    }

    fn outcome(&mut self, mt: &mut Movetext, outcome: Outcome) -> ControlFlow<Output> {
        if mt.game.headers.get("Result").is_none() {
            mt.game.headers.set("Result", outcome.to_string());
        }
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, mt: Movetext) -> Output {
        Ok(mt.game)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERGREEN: &str = r#"[Event "Berlin"]
[Site "Berlin GER"]
[Date "1852.??.??"]
[Round "?"]
[White "Anderssen, Adolf"]
[Black "Dufresne, Jean"]
[Result "1-0"]
[ECO "C52"]

{Partida sempre-viva.} 1.e4 e5 2.Nf3 Nc6 3.Bc4 Bc5 4.b4 Bxb4 5.c3 Ba5 6.d4 exd4
7.O-O d3 8.Qb3 Qf6 9.e5 Qg6 10.Re1 Nge7 11.Ba3 b5 12.Qxb5 Rb8 13.Qa4 Bb6
14.Nbd2 Bb7 15.Ne4 Qf5 16.Bxd3 $1 {Brancas têm grande vantagem.} Qh5
(16...Qxe4 {perde para} 17.Bxe4) 17.Nf6+ gxf6 18.exf6 Rg8 19.Rad1 Qxf3
20.Rxe7+ Nxe7 21.Qxd7+ Kxd7 22.Bf5+ Ke8 23.Bd7+ Kf8 24.Bxe7# 1-0
"#;

    #[test]
    fn clock_commands_are_split_from_comments_and_written_back() {
        let pgn = "[Site \"Chess.com\"]\n\n1. e4 {[%clk 0:03:00]} 1... e5 {[%clk 0:02:59.5] Simétrico} 2. Nf3 *";
        let parsed = read_pgn_str(pgn).unwrap();
        let game = &parsed.games[0];
        let main = game.mainline();
        assert_eq!(game.node(main[0]).comment, None);
        assert_eq!(game.node(main[0]).clock_tenths(), Some(1800));
        assert_eq!(game.node(main[1]).comment.as_deref(), Some("Simétrico"));
        assert_eq!(game.node(main[1]).clock_tenths(), Some(1795));
        assert_eq!(game.node(main[2]).clock_tenths(), None);

        let out = crate::pgn::write_pgn(game);
        assert!(
            out.contains("1.e4 {[%clk 0:03:00]} 1...e5 {[%clk 0:02:59.5] Simétrico} 2.Nf3"),
            "{out}"
        );
    }

    #[test]
    fn reads_headers_moves_comments_and_variations() {
        let parsed = read_pgn_str(EVERGREEN).unwrap();
        assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
        let game = &parsed.games[0];

        assert_eq!(game.headers.white(), "Anderssen, Adolf");
        assert_eq!(game.headers.get("ECO"), Some("C52"));
        assert_eq!(game.game_comment.as_deref(), Some("Partida sempre-viva."));

        let main = game.mainline();
        assert_eq!(main.len(), 47);
        assert_eq!(game.node(*main.last().unwrap()).san(), "Bxe7#");

        // 16.Bxd3 com NAG, comentário e uma variante para o lance seguinte.
        let bxd3 = main[30];
        assert_eq!(game.node(bxd3).san(), "Bxd3");
        assert_eq!(game.node(bxd3).nags, vec![Nag::GOOD_MOVE]);
        assert!(
            game.node(bxd3)
                .comment
                .as_deref()
                .unwrap()
                .contains("vantagem")
        );

        let alternatives = game.node(bxd3).children();
        assert_eq!(alternatives.len(), 2);
        let qxe4 = alternatives[1];
        assert_eq!(game.node(qxe4).san(), "Qxe4");
        assert_eq!(game.node(qxe4).comment.as_deref(), Some("perde para"));
        assert_eq!(game.line_from(qxe4).len(), 1);
    }

    #[test]
    fn invalid_game_does_not_stop_others() {
        let pgn = "1. e4 e5 2. Ke3 *\n\n1. d4 d5 *\n";
        let parsed = read_pgn_str(pgn).unwrap();
        assert_eq!(parsed.games.len(), 1);
        assert_eq!(parsed.errors.len(), 1);
        assert!(matches!(
            parsed.errors[0],
            ImportError::Game { game: 1, .. }
        ));
        assert_eq!(
            parsed.games[0].node(parsed.games[0].mainline()[0]).san(),
            "d4"
        );
    }

    #[test]
    fn reads_fen_tag() {
        let pgn = "[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n[SetUp \"1\"]\n\n1. e4 Kd7 *";
        let parsed = read_pgn_str(pgn).unwrap();
        assert_eq!(parsed.games[0].mainline().len(), 2);
    }
}
