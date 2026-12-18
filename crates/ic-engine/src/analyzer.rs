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

#[derive(Debug, Clone)]
enum State {
    Idle,
    Searching,
    /// `stop` enviado; aguardando `bestmove`. Pode haver uma posição pendente.
    Stopping {
        pending: Option<Box<Chess>>,
    },
}

/// Análise contínua sobre um [`EngineProcess`].
#[derive(Debug)]
pub struct Analyzer {
    engine: EngineProcess,
    settings: AnalysisSettings,
    state: State,
    position: Option<Chess>,
    lines: Vec<AnalysisLine>,
    terminated: bool,
}

impl Analyzer {
    /// Cria o analisador e aplica as configurações à engine.
    pub fn new(mut engine: EngineProcess, settings: AnalysisSettings) -> Result<Self, EngineError> {
        engine.set_option("Threads", settings.threads)?;
        engine.set_option("Hash", settings.hash_mb)?;
        engine.set_option("MultiPV", settings.multipv)?;
        engine.sync()?;
        Ok(Self {
            engine,
            settings,
            state: State::Idle,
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
        self.position.as_ref()
    }

    pub fn is_searching(&self) -> bool {
        !matches!(self.state, State::Idle)
    }

    /// `true` se o processo da engine encerrou.
    pub fn is_terminated(&self) -> bool {
        self.terminated
    }

    /// Começa (ou troca) a análise para `position`.
    pub fn analyze(&mut self, position: Chess) -> Result<(), EngineError> {
        match &mut self.state {
            State::Idle => self.start(position),
            State::Searching => {
                self.engine.send("stop")?;
                self.lines.clear();
                self.state = State::Stopping {
                    pending: Some(Box::new(position)),
                };
                Ok(())
            }
            State::Stopping { pending } => {
                *pending = Some(Box::new(position));
                Ok(())
            }
        }
    }

    /// Interrompe a análise.
    pub fn stop(&mut self) -> Result<(), EngineError> {
        match &mut self.state {
            State::Idle => Ok(()),
            State::Searching => {
                self.engine.send("stop")?;
                self.state = State::Stopping { pending: None };
                Ok(())
            }
            State::Stopping { pending } => {
                *pending = None;
                Ok(())
            }
        }
    }

    /// Altera o número de linhas (MultiPV) e reinicia a análise atual.
    pub fn set_multipv(&mut self, multipv: u32) -> Result<(), EngineError> {
        let multipv = multipv.clamp(1, 10);
        if multipv == self.settings.multipv {
            return Ok(());
        }
        self.settings.multipv = multipv;
        let current = self.position.clone();
        let was_searching = matches!(self.state, State::Searching);
        self.stop()?;
        self.drain_until_idle()?;
        self.engine.set_option("MultiPV", multipv)?;
        if was_searching && let Some(pos) = current {
            self.start(pos)?;
        }
        Ok(())
    }

    /// Bloqueia brevemente até a busca anterior terminar (usado ao mudar opções).
    fn drain_until_idle(&mut self) -> Result<(), EngineError> {
        if matches!(self.state, State::Idle) {
            return Ok(());
        }
        self.engine.sync()?;
        self.state = State::Idle;
        Ok(())
    }

    fn start(&mut self, position: Chess) -> Result<(), EngineError> {
        let fen = ic_core::fen::to_fen(&position);
        self.engine.send(&format!("position fen {fen}"))?;
        self.engine.send("go infinite")?;
        self.lines.clear();
        self.position = Some(position);
        self.state = State::Searching;
        Ok(())
    }

    /// Processa os eventos pendentes. Retorna `true` se algo mudou.
    pub fn poll(&mut self) -> Result<bool, EngineError> {
        let mut changed = false;
        while let Some(event) = self.engine.try_recv() {
            match event {
                EngineEvent::Terminated => {
                    self.terminated = true;
                    self.state = State::Idle;
                    return Err(EngineError::Terminated);
                }
                EngineEvent::Message(UciMessage::Info(info)) => {
                    if matches!(self.state, State::Searching) {
                        changed |= self.apply_info(&info);
                    }
                }
                EngineEvent::Message(UciMessage::BestMove { .. }) => {
                    if let State::Stopping { pending } =
                        std::mem::replace(&mut self.state, State::Idle)
                        && let Some(pos) = pending
                    {
                        self.start(*pos)?;
                    }
                    changed = true;
                }
                EngineEvent::Message(_) => {}
            }
        }
        Ok(changed)
    }

    fn apply_info(&mut self, info: &UciInfo) -> bool {
        let (Some(depth), Some(score), Some(pos)) =
            (info.depth, info.score, self.position.as_ref())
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

    #[test]
    fn pv_stops_at_illegal_move() {
        let pv: Vec<UciMove> = ["e2e4", "e2e4"]
            .iter()
            .map(|m| m.parse().unwrap())
            .collect();
        assert_eq!(pv_to_san(&Chess::default(), &pv), ["e4"]);
    }
}
