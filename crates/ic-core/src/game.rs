//! Partida de xadrez representada como árvore de lances.
//!
//! A árvore é armazenada em uma *arena* (`Vec<MoveNode>`) e os nós são
//! referenciados por [`NodeId`]. O nó raiz representa a posição inicial e não
//! possui lance. Em cada nó, `children[0]` é a continuação principal e os demais
//! filhos são variantes.

use shakmaty::{CastlingMode, Chess, Move, Position, san::San, uci::UciMove};

use crate::{CoreError, Headers, Nag, fen};

/// Identificador de um nó da árvore de lances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(usize);

impl NodeId {
    /// O nó raiz (posição inicial) de qualquer partida.
    pub const ROOT: NodeId = NodeId(0);
}

/// Um nó da árvore: o lance que leva até ele e a posição resultante.
#[derive(Debug, Clone)]
pub struct MoveNode {
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    /// Lance que leva a este nó (`None` apenas na raiz).
    mv: Option<Move>,
    /// SAN do lance, já calculada (ex.: `Nf3+`).
    san: String,
    /// Posição *após* o lance.
    position: Chess,
    /// Número de meios-lances desde a raiz.
    ply: u32,
    pub nags: Vec<Nag>,
    /// Comentário exibido *após* o lance.
    pub comment: Option<String>,
    /// Comentário exibido *antes* do lance (comum no início de variantes).
    pub starting_comment: Option<String>,
    /// Comandos PGN do comentário, sem colchetes (ex.: `%clk 0:03:00`);
    /// ver [`crate::annotation`].
    pub commands: Vec<String>,
}

impl MoveNode {
    pub fn parent(&self) -> Option<NodeId> {
        self.parent
    }

    pub fn children(&self) -> &[NodeId] {
        &self.children
    }

    pub fn mv(&self) -> Option<&Move> {
        self.mv.as_ref()
    }

    pub fn san(&self) -> &str {
        &self.san
    }

    pub fn position(&self) -> &Chess {
        &self.position
    }

    /// Tempo restante no relógio após o lance, em décimos de segundo.
    pub fn clock_tenths(&self) -> Option<u64> {
        crate::annotation::clock_tenths(&self.commands)
    }

    pub fn ply(&self) -> u32 {
        self.ply
    }

    /// Lance em notação UCI (`e2e4`), útil para destacar o último lance.
    pub fn uci(&self) -> Option<UciMove> {
        self.mv.as_ref().map(|m| m.to_uci(CastlingMode::Standard))
    }

    /// Adiciona um NAG respeitando a exclusividade por categoria
    /// (apenas um `!`/`?`/... e apenas um `=`/`±`/... por lance).
    /// Aplicar o mesmo NAG novamente o remove (comportamento de "toggle").
    pub fn toggle_nag(&mut self, nag: Nag) {
        if let Some(idx) = self.nags.iter().position(|n| *n == nag) {
            self.nags.remove(idx);
            return;
        }
        if nag.is_move_assessment() {
            self.nags.retain(|n| !n.is_move_assessment());
        } else if nag.is_position_assessment() {
            self.nags.retain(|n| !n.is_position_assessment());
        }
        self.nags.push(nag);
        self.nags.sort_unstable();
    }
}

/// Uma partida: cabeçalhos + árvore de lances.
#[derive(Debug, Clone)]
pub struct Game {
    pub headers: Headers,
    nodes: Vec<MoveNode>,
    /// Comentário antes do primeiro lance.
    pub game_comment: Option<String>,
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    /// Nova partida a partir da posição inicial padrão.
    pub fn new() -> Self {
        Self::from_position(Chess::default())
    }

    /// Nova partida a partir de uma posição arbitrária.
    pub fn from_position(position: Chess) -> Self {
        let root = MoveNode {
            parent: None,
            children: Vec::new(),
            mv: None,
            san: String::new(),
            position,
            ply: 0,
            nags: Vec::new(),
            comment: None,
            starting_comment: None,
            commands: Vec::new(),
        };
        let mut game = Self {
            headers: Headers::default(),
            nodes: vec![root],
            game_comment: None,
        };
        game.sync_setup_headers();
        game
    }

    /// Nova partida a partir de uma FEN.
    pub fn from_fen(fen_str: &str) -> Result<Self, CoreError> {
        Ok(Self::from_position(fen::parse_fen(fen_str)?))
    }

    /// Mantém as tags `SetUp`/`FEN` coerentes com a posição inicial.
    fn sync_setup_headers(&mut self) {
        let start = self.start_position();
        if *start == Chess::default() {
            self.headers.remove("SetUp");
            self.headers.remove("FEN");
        } else {
            let fen = fen::to_fen(start);
            self.headers.set("SetUp", "1");
            self.headers.set("FEN", fen);
        }
    }

    pub fn root(&self) -> NodeId {
        NodeId::ROOT
    }

    pub fn start_position(&self) -> &Chess {
        &self.nodes[0].position
    }

    /// Acesso a um nó. Entra em pânico se o `NodeId` não pertence a esta partida.
    pub fn node(&self, id: NodeId) -> &MoveNode {
        &self.nodes[id.0]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut MoveNode {
        &mut self.nodes[id.0]
    }

    pub fn get(&self, id: NodeId) -> Option<&MoveNode> {
        self.nodes.get(id.0)
    }

    pub fn position(&self, id: NodeId) -> &Chess {
        &self.node(id).position
    }

    /// Joga `mv` a partir de `parent`. Se o lance já existir como filho, reutiliza
    /// o nó existente; caso contrário cria uma nova variante (ou a linha principal,
    /// se for o primeiro filho).
    pub fn add_move(&mut self, parent: NodeId, mv: Move) -> Result<NodeId, CoreError> {
        if self.get(parent).is_none() {
            return Err(CoreError::UnknownNode(parent));
        }
        if let Some(existing) = self
            .node(parent)
            .children
            .iter()
            .copied()
            .find(|c| self.node(*c).mv.as_ref() == Some(&mv))
        {
            return Ok(existing);
        }

        let parent_node = self.node(parent);
        let pos = &parent_node.position;
        if !pos.is_legal(mv) {
            return Err(CoreError::IllegalMove {
                mv: mv.to_string(),
                fen: fen::to_fen(pos),
            });
        }
        let san = San::from_move(pos, mv);
        let mut position = pos.clone();
        position.play_unchecked(mv);
        let suffix = if position.is_checkmate() {
            "#"
        } else if position.is_check() {
            "+"
        } else {
            ""
        };

        let id = NodeId(self.nodes.len());
        let ply = parent_node.ply + 1;
        self.nodes.push(MoveNode {
            parent: Some(parent),
            children: Vec::new(),
            mv: Some(mv),
            san: format!("{san}{suffix}"),
            position,
            ply,
            nags: Vec::new(),
            comment: None,
            starting_comment: None,
            commands: Vec::new(),
        });
        self.nodes[parent.0].children.push(id);
        Ok(id)
    }

    /// Joga um lance em SAN (ex.: `"Nf3"`) a partir de `parent`.
    pub fn add_san(&mut self, parent: NodeId, san: &str) -> Result<NodeId, CoreError> {
        let pos = self.position(parent);
        let mv = san
            .parse::<San>()
            .ok()
            .and_then(|s| s.to_move(pos).ok())
            .ok_or_else(|| CoreError::IllegalMove {
                mv: san.to_owned(),
                fen: fen::to_fen(pos),
            })?;
        self.add_move(parent, mv)
    }

    /// Joga uma sequência de lances UCI (ex.: a linha de uma engine) a partir de
    /// `parent` e devolve o último nó. Lances já existentes são reaproveitados;
    /// os novos viram variante (ou continuação, se não houver lance seguinte).
    ///
    /// Para no primeiro lance ilegal, com erro; os anteriores ficam inseridos.
    pub fn add_uci_line(&mut self, parent: NodeId, moves: &[UciMove]) -> Result<NodeId, CoreError> {
        let mut node = parent;
        for uci in moves {
            let pos = self.position(node);
            let mv = uci.to_move(pos).map_err(|_| CoreError::IllegalMove {
                mv: uci.to_string(),
                fen: fen::to_fen(pos),
            })?;
            node = self.add_move(node, mv)?;
        }
        Ok(node)
    }

    /// Linha principal a partir da raiz (sem incluir a raiz).
    pub fn mainline(&self) -> Vec<NodeId> {
        self.line_from(NodeId::ROOT)
    }

    /// Continuação principal a partir de `start` (sem incluir `start`).
    pub fn line_from(&self, start: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut cur = start;
        while let Some(&next) = self.node(cur).children.first() {
            out.push(next);
            cur = next;
        }
        out
    }

    /// Caminho da raiz até `id` (sem incluir a raiz).
    pub fn path_to(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut cur = Some(id);
        while let Some(c) = cur {
            if c == NodeId::ROOT {
                break;
            }
            out.push(c);
            cur = self.node(c).parent;
        }
        out.reverse();
        out
    }

    /// `true` se `id` está na linha principal da partida.
    pub fn is_mainline(&self, id: NodeId) -> bool {
        let mut cur = id;
        while let Some(parent) = self.node(cur).parent {
            if self.node(parent).children.first() != Some(&cur) {
                return false;
            }
            cur = parent;
        }
        true
    }

    /// Último nó da linha principal.
    pub fn mainline_end(&self) -> NodeId {
        self.mainline().last().copied().unwrap_or(NodeId::ROOT)
    }

    /// Sobe a variante que contém `id` uma posição entre os irmãos.
    /// Se ela passar a ser o primeiro filho, torna-se a continuação principal.
    pub fn promote_variation(&mut self, id: NodeId) {
        // Encontra o primeiro ancestral (incluindo `id`) que não é o primeiro filho.
        let mut cur = id;
        while let Some(parent) = self.node(cur).parent {
            let siblings = &mut self.nodes[parent.0].children;
            if let Some(idx) = siblings.iter().position(|c| *c == cur)
                && idx > 0
            {
                siblings.swap(idx, idx - 1);
                return;
            }
            cur = parent;
        }
    }

    /// Remove `id` e toda a sub-árvore abaixo dele. Não é possível remover a raiz.
    ///
    /// Os nós removidos ficam "órfãos" na arena (não acessíveis); isso mantém os
    /// `NodeId` existentes estáveis.
    pub fn delete_from(&mut self, id: NodeId) -> Option<NodeId> {
        let parent = self.node(id).parent?;
        self.nodes[parent.0].children.retain(|c| *c != id);
        Some(parent)
    }

    /// Número do lance para exibição (`1`, `2`, ...) do lance que leva a `id`.
    pub fn move_number(&self, id: NodeId) -> u32 {
        let parent = self.node(id).parent.unwrap_or(NodeId::ROOT);
        self.position(parent).fullmoves().get()
    }

    /// `true` se o lance que leva a `id` foi jogado pelas brancas.
    pub fn is_white_move(&self, id: NodeId) -> bool {
        let parent = self.node(id).parent.unwrap_or(NodeId::ROOT);
        self.position(parent).turn().is_white()
    }

    /// Quantidade total de nós alcançáveis (incluindo a raiz).
    pub fn len(&self) -> usize {
        let mut count = 0;
        let mut stack = vec![NodeId::ROOT];
        while let Some(n) = stack.pop() {
            count += 1;
            stack.extend_from_slice(&self.node(n).children);
        }
        count
    }

    /// `true` se a partida não tem nenhum lance.
    pub fn is_empty(&self) -> bool {
        self.node(NodeId::ROOT).children.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(game: &mut Game, from: NodeId, moves: &[&str]) -> NodeId {
        moves
            .iter()
            .fold(from, |cur, san| game.add_san(cur, san).unwrap())
    }

    #[test]
    fn mainline_and_san() {
        let mut g = Game::new();
        play(
            &mut g,
            NodeId::ROOT,
            &["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6", "Qxf7"],
        );
        let line = g.mainline();
        assert_eq!(line.len(), 7);
        assert_eq!(g.node(*line.last().unwrap()).san(), "Qxf7#");
        assert_eq!(g.move_number(line[2]), 2);
        assert!(g.is_white_move(line[2]));
    }

    #[test]
    fn adding_same_move_reuses_node() {
        let mut g = Game::new();
        let a = g.add_san(NodeId::ROOT, "e4").unwrap();
        let b = g.add_san(NodeId::ROOT, "e4").unwrap();
        assert_eq!(a, b);
        assert_eq!(g.node(NodeId::ROOT).children().len(), 1);
    }

    #[test]
    fn variations_and_promotion() {
        let mut g = Game::new();
        let e4 = g.add_san(NodeId::ROOT, "e4").unwrap();
        let d4 = g.add_san(NodeId::ROOT, "d4").unwrap();
        assert!(g.is_mainline(e4));
        assert!(!g.is_mainline(d4));

        g.promote_variation(d4);
        assert!(g.is_mainline(d4));
        assert!(!g.is_mainline(e4));
    }

    #[test]
    fn delete_subtree() {
        let mut g = Game::new();
        let end = play(&mut g, NodeId::ROOT, &["e4", "e5", "Nf3"]);
        let e5 = g.node(end).parent().unwrap();
        assert_eq!(g.delete_from(e5), Some(g.mainline()[0]));
        assert_eq!(g.mainline().len(), 1);
        assert_eq!(g.len(), 2);
        assert_eq!(g.delete_from(NodeId::ROOT), None);
    }

    fn uci(moves: &[&str]) -> Vec<UciMove> {
        moves.iter().map(|m| m.parse().unwrap()).collect()
    }

    #[test]
    fn uci_line_becomes_variation_and_reuses_existing_moves() {
        let mut g = Game::new();
        let end = play(&mut g, NodeId::ROOT, &["e4", "e5", "Nf3"]);
        let e4 = g.mainline()[0];

        // A linha começa igual à partida (1...e5) e depois diverge (2.Bc4).
        let last = g.add_uci_line(e4, &uci(&["e7e5", "f1c4", "g8f6"])).unwrap();
        assert_eq!(g.node(last).san(), "Nf6");
        let e5 = g.mainline()[1];
        assert_eq!(g.node(e5).children().len(), 2, "Bc4 vira variante de Nf3");
        assert_eq!(g.mainline().last(), Some(&end), "linha principal intacta");
        assert!(!g.is_mainline(last));

        // Sem continuação, a linha vira a própria continuação principal.
        let tail = g.add_uci_line(end, &uci(&["b8c6", "f1b5"])).unwrap();
        assert!(g.is_mainline(tail));
    }

    #[test]
    fn uci_line_stops_at_illegal_move() {
        let mut g = Game::new();
        let err = g
            .add_uci_line(NodeId::ROOT, &uci(&["e2e4", "e2e4"]))
            .unwrap_err();
        assert!(matches!(err, CoreError::IllegalMove { .. }));
        assert_eq!(g.mainline().len(), 1, "o lance válido fica inserido");
    }

    #[test]
    fn illegal_move_is_rejected() {
        let mut g = Game::new();
        assert!(matches!(
            g.add_san(NodeId::ROOT, "e5"),
            Err(CoreError::IllegalMove { .. })
        ));
    }

    #[test]
    fn from_fen_sets_headers() {
        let fen = "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1";
        let g = Game::from_fen(fen).unwrap();
        assert_eq!(g.headers.get("SetUp"), Some("1"));
        assert_eq!(g.headers.get("FEN"), Some(fen));
        assert!(Game::new().headers.get("FEN").is_none());
    }

    #[test]
    fn nag_toggle_is_exclusive_per_category() {
        let mut g = Game::new();
        let e4 = g.add_san(NodeId::ROOT, "e4").unwrap();
        let n = g.node_mut(e4);
        n.toggle_nag(Nag::GOOD_MOVE);
        n.toggle_nag(Nag::BRILLIANT_MOVE);
        n.toggle_nag(Nag::WHITE_SLIGHT_ADVANTAGE);
        assert_eq!(
            n.nags,
            vec![Nag::BRILLIANT_MOVE, Nag::WHITE_SLIGHT_ADVANTAGE]
        );
        n.toggle_nag(Nag::BRILLIANT_MOVE);
        assert_eq!(n.nags, vec![Nag::WHITE_SLIGHT_ADVANTAGE]);
    }
}
