//! Painel de notação: cabeçalho da partida, lances com variantes e barra de anotações.

use egui::{RichText, Sense};
use ic_core::{Game, Nag, NodeId};

use crate::{i18n::Strings, theme};

/// Ação solicitada pelo usuário no painel de notação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotationAction {
    Select(NodeId),
    ToggleNag(Nag),
    EditComment,
    PromoteVariation,
    DeleteFrom,
}

/// Elemento visual da notação.
enum Token {
    Move {
        id: NodeId,
        text: String,
        depth: usize,
    },
    Comment(String),
    Open(usize),
    Close(usize),
    Result(String),
}

/// Um parágrafo da notação; variantes de primeiro nível ganham parágrafo próprio, recuado.
struct Paragraph {
    indent: usize,
    tokens: Vec<Token>,
}

struct Builder<'g> {
    game: &'g Game,
    paragraphs: Vec<Paragraph>,
}

impl Builder<'_> {
    fn push(&mut self, token: Token) {
        if let Some(p) = self.paragraphs.last_mut() {
            p.tokens.push(token);
        }
    }

    fn new_paragraph(&mut self, indent: usize) {
        self.paragraphs.push(Paragraph {
            indent,
            tokens: Vec::new(),
        });
    }

    fn move_token(&mut self, id: NodeId, force_number: bool, depth: usize) {
        let node = self.game.node(id);
        if let Some(c) = &node.starting_comment {
            self.push(Token::Comment(c.clone()));
        }
        let number = self.game.move_number(id);
        let mut text = if self.game.is_white_move(id) {
            format!("{number}.{}", node.san())
        } else if force_number || node.starting_comment.is_some() {
            format!("{number}...{}", node.san())
        } else {
            node.san().to_owned()
        };
        for nag in &node.nags {
            if !nag.is_move_assessment() {
                text.push(' ');
            }
            text.push_str(&nag.display());
        }
        self.push(Token::Move { id, text, depth });
        if let Some(c) = &node.comment {
            self.push(Token::Comment(c.clone()));
        }
    }

    fn line(&mut self, parent: NodeId, mut force_number: bool, depth: usize) {
        let mut cur = parent;
        loop {
            let children = self.game.node(cur).children();
            let Some((&main, variations)) = children.split_first() else {
                break;
            };
            self.move_token(main, force_number, depth);
            force_number = self.game.node(main).comment.is_some();

            if !variations.is_empty() {
                // Variantes da linha principal: novo parágrafo recuado (estilo ChessBase).
                let own_paragraph = depth == 0;
                if own_paragraph {
                    self.new_paragraph(1);
                }
                for &var in variations {
                    self.push(Token::Open(depth + 1));
                    self.move_token(var, true, depth + 1);
                    let forced = self.game.node(var).comment.is_some();
                    self.line(var, forced, depth + 1);
                    self.push(Token::Close(depth + 1));
                }
                if own_paragraph {
                    self.new_paragraph(0);
                }
                force_number = true;
            }
            cur = main;
        }
    }
}

fn build(game: &Game) -> Vec<Paragraph> {
    let mut b = Builder {
        game,
        paragraphs: Vec::new(),
    };
    b.new_paragraph(0);
    if let Some(c) = &game.game_comment {
        b.push(Token::Comment(c.clone()));
    }
    b.line(NodeId::ROOT, true, 0);
    b.push(Token::Result(game.headers.result().to_owned()));
    b.paragraphs.retain(|p| !p.tokens.is_empty());
    b.paragraphs
}

/// Cabeçalho centralizado: jogadores, resultado, abertura e evento.
/// Cabeçalho: jogadores, abertura (até o lance atual) e dados do evento.
pub fn header(ui: &mut egui::Ui, game: &Game, opening: &ic_core::Opening) {
    let h = &game.headers;
    let elo = |tag: &str| h.get(tag).map(|e| format!(" ({e})")).unwrap_or_default();
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(format!(
                "{}{} – {}{}   {}",
                h.white(),
                elo("WhiteElo"),
                h.black(),
                elo("BlackElo"),
                h.result()
            ))
            .strong()
            .size(16.0),
        );
        let label = opening.label();
        if !label.is_empty() {
            ui.label(RichText::new(label).color(theme::notation::OPENING));
        }
        let mut info = Vec::new();
        for tag in ["Event", "Site", "Date", "Round"] {
            if let Some(v) = h.get(tag).filter(|v| !v.is_empty() && !v.starts_with('?')) {
                info.push(v.to_owned());
            }
        }
        if !info.is_empty() {
            ui.label(info.join("  ·  "));
        }
    });
}

/// Lista de lances. Retorna a ação de clique, se houver.
/// `scroll_to_current`: rola até o lance atual (use apenas quando ele mudar).
pub fn moves(
    ui: &mut egui::Ui,
    game: &Game,
    current: NodeId,
    scroll_to_current: bool,
) -> Option<NotationAction> {
    let mut action = None;
    let paragraphs = build(game);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (i, para) in paragraphs.iter().enumerate() {
                let mut render = |ui: &mut egui::Ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for token in &para.tokens {
                            if let Some(a) = render_token(ui, token, current, scroll_to_current) {
                                action = Some(a);
                            }
                        }
                    });
                };
                if para.indent > 0 {
                    ui.indent(("var", i), render);
                } else {
                    render(ui);
                }
            }
        });
    action
}

fn render_token(
    ui: &mut egui::Ui,
    token: &Token,
    current: NodeId,
    scroll_to_current: bool,
) -> Option<NotationAction> {
    match token {
        Token::Move { id, text, depth } => {
            let mut rt = RichText::new(text).size(if *depth == 0 { 15.0 } else { 13.5 });
            rt = match depth {
                0 => rt.strong(),
                1 => rt.color(theme::notation::VARIATION),
                _ => rt.color(theme::notation::VARIATION).italics(),
            };
            if *id == current {
                rt = rt
                    .background_color(theme::notation::CURRENT_BG)
                    .color(theme::notation::CURRENT_FG);
            }
            let resp = ui.add(egui::Label::new(rt).sense(Sense::click()));
            if *id == current && scroll_to_current {
                resp.scroll_to_me(None);
            }
            if resp.clicked() {
                return Some(NotationAction::Select(*id));
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        Token::Comment(c) => {
            ui.label(RichText::new(c).color(theme::notation::COMMENT));
        }
        Token::Open(depth) => {
            ui.label(RichText::new(if *depth > 1 { "(" } else { "[" }).weak());
        }
        Token::Close(depth) => {
            ui.label(RichText::new(if *depth > 1 { ")" } else { "]" }).weak());
        }
        Token::Result(r) => {
            ui.label(RichText::new(r).strong());
        }
    }
    None
}

/// NAGs disponíveis na barra de anotações, na ordem da barra do ChessBase.
const TOOLBAR_NAGS: &[Nag] = &[
    Nag::BRILLIANT_MOVE,
    Nag::GOOD_MOVE,
    Nag::SPECULATIVE_MOVE,
    Nag::DUBIOUS_MOVE,
    Nag::MISTAKE,
    Nag::BLUNDER,
    Nag::ONLY_MOVE,
    Nag::DRAWISH,
    Nag::UNCLEAR,
    Nag::WHITE_SLIGHT_ADVANTAGE,
    Nag::BLACK_SLIGHT_ADVANTAGE,
    Nag::WHITE_MODERATE_ADVANTAGE,
    Nag::BLACK_MODERATE_ADVANTAGE,
    Nag::WHITE_DECISIVE_ADVANTAGE,
    Nag::BLACK_DECISIVE_ADVANTAGE,
    Nag::NOVELTY,
];

/// Barra de anotações. Desabilitada na posição inicial (não há lance a anotar).
pub fn toolbar(
    ui: &mut egui::Ui,
    tr: &Strings,
    game: &Game,
    current: NodeId,
) -> Option<NotationAction> {
    let mut action = None;
    let has_move = current != NodeId::ROOT;
    let nags = if has_move {
        game.node(current).nags.clone()
    } else {
        Vec::new()
    };
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(has_move, |ui| {
            for &nag in TOOLBAR_NAGS {
                let label = RichText::new(nag.display()).strong();
                if ui.selectable_label(nags.contains(&nag), label).clicked() {
                    action = Some(NotationAction::ToggleNag(nag));
                }
            }
            ui.separator();
            if ui
                .button("{ }")
                .on_hover_text(tr.comment_hint_button)
                .clicked()
            {
                action = Some(NotationAction::EditComment);
            }
            let in_variation = has_move && !game.is_mainline(current);
            if ui
                .add_enabled(in_variation, egui::Button::new(tr.promote))
                .on_hover_text(tr.promote_hint)
                .clicked()
            {
                action = Some(NotationAction::PromoteVariation);
            }
            if ui.button(tr.delete).on_hover_text(tr.delete_hint).clicked() {
                action = Some(NotationAction::DeleteFrom);
            }
        });
    });
    action
}
