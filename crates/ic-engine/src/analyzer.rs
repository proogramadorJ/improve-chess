//! Análise contínua de posições ("kibitzer").
//!
//! O [`Analyzer`] encapsula a máquina de estados necessária para trocar de
//! posição sem misturar resultados: ao pedir uma nova análise durante uma busca,
//! ele envia `stop`, descarta as linhas `info` antigas e só inicia a nova busca
//! após receber o `bestmove` da busca anterior.

use shakmaty::{Chess, Position, san::SanPlus, uci::UciMove};

use crate::{
    EngineError, EngineEvent, EngineProcess,
    uci::{Score, UciInfo, UciMessage},
};

/// Configurações de análise aplicadas à engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalysisSettings {
    pub threads: u32,
    pub hash_mb: u32,
    pub multipv: u32,
}

impl Default for AnalysisSettings {
    fn default() -> Self {
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| u32::try_from(n.get()).unwrap_or(1))
            .saturating_sub(1)
            .max(1);
        Self {
            threads,
            hash_mb: 256,
            multipv: 3,
        }
    }
}

/// Posição a analisar, com o histórico de lances desde a posição inicial.
///
/// Enviada como `position startpos moves ...` (ou `position fen ... moves ...`
/// se a partida começa em outra posição): assim a engine conhece as posições
/// anteriores e aplica a regra de repetição e a dos 50 lances.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchPosition {
    /// FEN da posição inicial; `None` = posição inicial padrão.
    start: Option<String>,
    moves: Vec<UciMove>,
    /// Posição depois de todos os lances.
    position: Chess,
}

impl SearchPosition {
    /// A partir da posição `start` e dos lances jogados nela. Lances
    /// ilegais encerram o histórico (a posição fica a do último lance válido).
    pub fn new(start: &Chess, moves: impl IntoIterator<Item = UciMove>) -> Self {
        let mut position = start.clone();
        let mut valid = Vec::new();
        for uci in moves {
            let Ok(mv) = uci.to_move(&position) else {
                tracing::warn!("illegal move {uci} in history; truncating");
                break;
            };
            position.play_unchecked(mv);
            valid.push(uci);
        }
        let start = (*start != Chess::default()).then(|| ic_core::fen::to_fen(start));
        Self {
            start,
            moves: valid,
            position,
        }
    }

    /// Posição final (a que a engine analisa).
    pub fn position(&self) -> &Chess {
        &self.position
    }

    /// Comando UCI `position ...`.
    pub fn command(&self) -> String {
        let mut cmd = match &self.start {
            None => "position startpos".to_owned(),
            Some(fen) => format!("position fen {fen}"),
        };
        if !self.moves.is_empty() {
            cmd.push_str(" moves");
            for m in &self.moves {
                cmd.push(' ');
                cmd.push_str(&m.to_string());
            }
        }
        cmd
    }
}

impl From<Chess> for SearchPosition {
    /// Só a posição, sem histórico (enviada como FEN).
    fn from(position: Chess) -> Self {
        Self {
            start: Some(ic_core::fen::to_fen(&position)),
            moves: Vec::new(),
            position,
        }
    }
}

/// Uma linha de análise (uma entrada de MultiPV).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisLine {
    /// Índice (base 1) da linha.
    pub multipv: u32,
    pub depth: u32,
    pub seldepth: Option<u32>,
    /// Avaliação do ponto de vista das brancas.
    pub score: Score,
    pub pv: Vec<UciMove>,
    /// A PV convertida para SAN a partir da posição analisada.
    pub pv_san: Vec<String>,
    pub nodes: Option<u64>,
    pub nps: Option<u64>,
    pub time_ms: Option<u64>,
}

/// Análise contínua sobre um [`EngineProcess`].
///
/// Invariante central: **no máximo uma busca por vez na engine**. Cada `go`
/// produz exatamente um `bestmove`; enquanto ele não chega (`awaiting_bestmove`),
/// não enviamos `go` nem `setoption` — o Stockfish trava se receber `go` durante
/// `go infinite`, e responde `readyok` *antes* do `bestmove` de uma busca parada,
/// então `isready` não serve para saber se a busca terminou.
#[derive(Debug)]
pub struct Analyzer {
    engine: EngineProcess,
    settings: AnalysisSettings,
    /// Um `go` foi enviado e o `bestmove` correspondente ainda não chegou.
    awaiting_bestmove: bool,
    /// `stop` já foi enviado para a busca em andamento.
    stop_sent: bool,
    /// Próxima posição a analisar quando a busca atual terminar.
    pending: Option<SearchPosition>,
    /// MultiPV a aplicar quando a engine estiver ociosa.
    pending_multipv: Option<u32>,
    position: Option<SearchPosition>,
    lines: Vec<AnalysisLine>,
    terminated: bool,
}

impl Analyzer {
    /// Cria o analisador e aplica as configurações à engine.
    pub fn new(engine: EngineProcess, settings: AnalysisSettings) -> Result<Self, EngineError> {
        Self::with_options(engine, settings, &[])
    }

    /// Como [`Self::new`], aplicando antes as opções escolhidas pelo usuário
    /// (nome, valor). Opções que a engine não declarou são ignoradas, e os
    /// valores são ajustados ao tipo declarado.
    pub fn with_options(
        mut engine: EngineProcess,
        settings: AnalysisSettings,
        options: &[(String, String)],
    ) -> Result<Self, EngineError> {
        for (name, value) in options {
            let declared = engine
                .options()
                .iter()
                .find(|o| o.name.eq_ignore_ascii_case(name) && !o.is_managed())
                .cloned();
            let normalized = declared.and_then(|o| o.normalize(value).map(|v| (o.name, v)));
            if let Some((name, value)) = normalized {
                engine.set_option(&name, value)?;
            } else {
                tracing::warn!("ignoring unknown or invalid option {name} = {value}");
            }
        }
        engine.set_option("Threads", settings.threads)?;
        engine.set_option("Hash", settings.hash_mb)?;
        engine.set_option("MultiPV", settings.multipv)?;
        engine.sync()?;
        Ok(Self {
            engine,
            settings,
            awaiting_bestmove: false,
            stop_sent: false,
            pending: None,
            pending_multipv: None,
            position: None,
            lines: Vec::new(),
            terminated: false,
        })
    }

    pub fn engine_name(&self) -> &str {
        self.engine.name()
    }

    pub fn settings(&self) -> AnalysisSettings {
        self.settings
    }

    /// Linhas atuais, ordenadas por `multipv`.
    pub fn lines(&self) -> &[AnalysisLine] {
        &self.lines
    }

    /// Posição atualmente analisada.
    pub fn position(&self) -> Option<&Chess> {
        self.position.as_ref().map(SearchPosition::position)
    }

    /// Posição analisada, com o histórico enviado à engine.
    pub fn search(&self) -> Option<&SearchPosition> {
        self.position.as_ref()
    }

    /// `true` enquanto há busca em andamento ou agendada.
    pub fn is_searching(&self) -> bool {
        self.awaiting_bestmove || self.pending.is_some()
    }

    /// `true` se o processo da engine encerrou.
    pub fn is_terminated(&self) -> bool {
        self.terminated
    }

    /// Começa (ou troca) a análise para `position`.
    pub fn analyze(&mut self, position: impl Into<SearchPosition>) -> Result<(), EngineError> {
        let position = position.into();
        if self.awaiting_bestmove {
            // Recomeça quando o `bestmove` da busca atual chegar.
            self.pending = Some(position);
            self.lines.clear();
            self.send_stop()
        } else {
            self.start(position)
        }
    }

    /// Interrompe a análise.
    pub fn stop(&mut self) -> Result<(), EngineError> {
        self.pending = None;
        if self.awaiting_bestmove {
            self.send_stop()?;
        }
        Ok(())
    }

    /// Altera o número de linhas (MultiPV) e reinicia a análise atual.
    ///
    /// Não bloqueia: se houver busca em andamento, ela é parada e a opção é
    /// aplicada quando o `bestmove` chegar.
    pub fn set_multipv(&mut self, multipv: u32) -> Result<(), EngineError> {
        let multipv = multipv.clamp(1, 10);
        if multipv == self.settings.multipv {
            return Ok(());
        }
        self.settings.multipv = multipv;
        if self.awaiting_bestmove {
            self.pending_multipv = Some(multipv);
            // Recomeça na mesma posição, a menos que já haja outra agendada
            // (ou que a análise tenha sido parada pelo usuário).
            if !self.stop_sent && self.pending.is_none() {
                self.pending.clone_from(&self.position);
            }
            self.lines.clear();
            self.send_stop()
        } else {
            self.engine.set_option("MultiPV", multipv)
        }
    }

    fn send_stop(&mut self) -> Result<(), EngineError> {
        if !self.stop_sent {
            self.engine.send("stop")?;
            self.stop_sent = true;
        }
        Ok(())
    }

    fn start(&mut self, position: SearchPosition) -> Result<(), EngineError> {
        debug_assert!(!self.awaiting_bestmove, "só uma busca por vez");
        if let Some(multipv) = self.pending_multipv.take() {
            self.engine.set_option("MultiPV", multipv)?;
        }
        self.engine.send(&position.command())?;
        self.engine.send("go infinite")?;
        self.awaiting_bestmove = true;
        self.stop_sent = false;
        self.lines.clear();
        self.position = Some(position);
        Ok(())
    }

    /// Processa os eventos pendentes. Retorna `true` se algo mudou.
    pub fn poll(&mut self) -> Result<bool, EngineError> {
        let mut changed = false;
        while let Some(event) = self.engine.try_recv() {
            match event {
                EngineEvent::Terminated => {
                    self.terminated = true;
                    self.awaiting_bestmove = false;
                    self.pending = None;
                    return Err(EngineError::Terminated);
                }
                EngineEvent::Message(UciMessage::Info(info)) => {
                    // Linhas de uma busca já parada não interessam mais.
                    if self.awaiting_bestmove && !self.stop_sent {
                        changed |= self.apply_info(&info);
                    }
                }
                EngineEvent::Message(UciMessage::BestMove { .. }) => {
                    if !self.awaiting_bestmove {
                        tracing::warn!("unexpected bestmove ignored");
                        continue;
                    }
                    self.awaiting_bestmove = false;
                    self.stop_sent = false;
                    if let Some(multipv) = self.pending_multipv.take() {
                        self.engine.set_option("MultiPV", multipv)?;
                    }
                    if let Some(pos) = self.pending.take() {
                        self.start(pos)?;
                    }
                    changed = true;
                }
                EngineEvent::Message(_) => {}
            }
        }
        Ok(changed)
    }

    fn apply_info(&mut self, info: &UciInfo) -> bool {
        let (Some(depth), Some(score), Some(pos)) = (info.depth, info.score, self.position())
        else {
            return false;
        };
        if info.pv.is_empty() || info.bound {
            return false;
        }
        let multipv = info.multipv.unwrap_or(1);
        let line = AnalysisLine {
            multipv,
            depth,
            seldepth: info.seldepth,
            score: score.white_pov(pos.turn().is_white()),
            pv_san: pv_to_san(pos, &info.pv),
            pv: info.pv.clone(),
            nodes: info.nodes,
            nps: info.nps,
            time_ms: info.time_ms,
        };
        if let Some(existing) = self.lines.iter_mut().find(|l| l.multipv == multipv) {
            *existing = line;
        } else {
            self.lines.push(line);
            self.lines.sort_by_key(|l| l.multipv);
        }
        true
    }
}

/// Converte uma PV em UCI para SAN, parando no primeiro lance inválido.
pub fn pv_to_san(position: &Chess, pv: &[UciMove]) -> Vec<String> {
    let mut pos = position.clone();
    let mut out = Vec::with_capacity(pv.len());
    for uci in pv {
        let Ok(mv) = uci.to_move(&pos) else { break };
        out.push(SanPlus::from_move_and_play_unchecked(&mut pos, mv).to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pv_conversion() {
        let pv: Vec<UciMove> = ["e2e4", "e7e5", "g1f3", "zzzz"]
            .iter()
            .filter_map(|m| m.parse().ok())
            .collect();
        assert_eq!(pv_to_san(&Chess::default(), &pv), ["e4", "e5", "Nf3"]);
    }

    fn ucis(moves: &[&str]) -> Vec<UciMove> {
        moves.iter().map(|m| m.parse().unwrap()).collect()
    }

    #[test]
    fn search_position_sends_the_move_history() {
        let s = SearchPosition::new(&Chess::default(), ucis(&["e2e4", "e7e5", "g1f3"]));
        assert_eq!(s.command(), "position startpos moves e2e4 e7e5 g1f3");
        assert!(s.position().turn().is_black());
        assert_eq!(
            SearchPosition::new(&Chess::default(), []).command(),
            "position startpos"
        );
        // Partida que começa em outra posição: FEN + lances.
        let fen = "8/1k2P3/8/8/8/8/8/4K3 w - - 0 1";
        let start = ic_core::fen::parse_fen(fen).unwrap();
        let s = SearchPosition::new(&start, ucis(&["e7e8q"]));
        assert_eq!(s.command(), format!("position fen {fen} moves e7e8q"));
        // Lance ilegal corta o histórico.
        let s = SearchPosition::new(&Chess::default(), ucis(&["e2e4", "e2e4"]));
        assert_eq!(s.command(), "position startpos moves e2e4");
    }

    #[test]
    fn pv_stops_at_illegal_move() {
        let pv: Vec<UciMove> = ["e2e4", "e2e4"]
            .iter()
            .map(|m| m.parse().unwrap())
            .collect();
        assert_eq!(pv_to_san(&Chess::default(), &pv), ["e4"]);
    }
}
