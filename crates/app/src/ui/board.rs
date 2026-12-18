//! Widget do tabuleiro: desenho, seleção, lances por clique ou arraste e
//! escolha da peça de promoção.

use egui::{Align2, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2, pos2, vec2};
use shakmaty::{
    CastlingMode, Chess, Color, File, Move, Piece, Position, Rank, Role, Square, uci::UciMove,
};

use crate::theme::{self, PIECE_FONT};

/// Estado de interação do tabuleiro, mantido entre frames.
#[derive(Debug, Default)]
pub struct BoardState {
    pub flipped: bool,
    selected: Option<Square>,
    dragging: Option<Square>,
    /// Promoção aguardando a escolha da peça: `(origem, destino)`.
    promotion: Option<(Square, Square)>,
}

impl BoardState {
    pub fn new(flipped: bool) -> Self {
        Self {
            flipped,
            ..Self::default()
        }
    }

    /// Desenvolvimento: abre o seletor de promoção para `from → to`.
    #[cfg(debug_assertions)]
    pub fn dev_open_promotion(&mut self, from: Square, to: Square) {
        self.promotion = Some((from, to));
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.dragging = None;
        self.promotion = None;
    }
}

/// Seta desenhada sobre o tabuleiro (ex.: melhor lance da engine).
#[derive(Debug, Clone, Copy)]
pub struct Arrow {
    pub from: Square,
    pub to: Square,
}

/// Geometria do tabuleiro para um frame.
struct Geometry {
    board: Rect,
    square: f32,
    flipped: bool,
}

impl Geometry {
    fn square_rect(&self, sq: Square) -> Rect {
        let (f, r) = (u32::from(sq.file()), u32::from(sq.rank()));
        let (col, row) = if self.flipped { (7 - f, r) } else { (f, 7 - r) };
        #[expect(clippy::cast_precision_loss, reason = "valores 0..8")]
        let min = self.board.min + vec2(col as f32 * self.square, row as f32 * self.square);
        Rect::from_min_size(min, Vec2::splat(self.square))
    }

    fn square_at(&self, p: Pos2) -> Option<Square> {
        if !self.board.contains(p) {
            return None;
        }
        let rel = (p - self.board.min) / self.square;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "limitado a 0..8"
        )]
        let (col, row) = ((rel.x as u32).min(7), (rel.y as u32).min(7));
        let (f, r) = if self.flipped {
            (7 - col, row)
        } else {
            (col, 7 - row)
        };
        Some(Square::from_coords(File::new(f), Rank::new(r)))
    }
}

/// Largura da moldura (coordenadas) para um tabuleiro de lado `side`.
pub fn frame_margin(side: f32) -> f32 {
    (side * 0.04).max(14.0)
}

/// Desenha o tabuleiro com lado `side` (incluindo a moldura). Retorna o lance
/// feito pelo usuário, se houver.
pub fn show(
    ui: &mut egui::Ui,
    side: f32,
    state: &mut BoardState,
    pos: &Chess,
    last_move: Option<UciMove>,
    arrows: &[Arrow],
) -> Option<Move> {
    let (outer, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
    let margin = frame_margin(side);
    let board = outer.shrink(margin);
    let geo = Geometry {
        board,
        square: board.width() / 8.0,
        flipped: state.flipped,
    };
    let painter = ui.painter_at(outer);

    draw_frame(&painter, &geo, outer, margin);

    // Casas e destaques.
    let last = last_move.and_then(|m| match m {
        UciMove::Normal { from, to, .. } => Some((from, to)),
        _ => None,
    });
    let check_sq = pos
        .is_check()
        .then(|| pos.board().king_of(pos.turn()))
        .flatten();
    for sq in Square::ALL {
        let rect = geo.square_rect(sq);
        let light = (u32::from(sq.file()) + u32::from(sq.rank())) % 2 == 1;
        painter.rect_filled(
            rect,
            0.0,
            if light {
                theme::board::LIGHT
            } else {
                theme::board::DARK
            },
        );
        if last.is_some_and(|(a, b)| a == sq || b == sq) {
            painter.rect_filled(rect, 0.0, theme::board::LAST_MOVE);
        }
        if state.selected == Some(sq) {
            painter.rect_filled(rect, 0.0, theme::board::SELECTED);
        }
        if check_sq == Some(sq) {
            painter.circle_filled(rect.center(), geo.square * 0.48, theme::board::CHECK);
        }
    }

    // Lances legais da peça selecionada.
    let legal = pos.legal_moves();
    if let Some(from) = state.selected {
        for m in legal.iter().filter(|m| m.from() == Some(from)) {
            let to = display_target(*m);
            let rect = geo.square_rect(to);
            if pos.board().piece_at(to).is_some() && !m.is_castle() {
                painter.circle_stroke(
                    rect.center(),
                    geo.square * 0.45,
                    Stroke::new(geo.square * 0.07, theme::board::LEGAL_DOT),
                );
            } else {
                painter.circle_filled(rect.center(), geo.square * 0.15, theme::board::LEGAL_DOT);
            }
        }
    }

    // Peças.
    let cursor = response
        .interact_pointer_pos()
        .or_else(|| ui.ctx().pointer_hover_pos());
    for (sq, piece) in pos.board() {
        if state.dragging == Some(sq) {
            continue;
        }
        draw_piece(&painter, piece, geo.square_rect(sq).center(), geo.square);
    }

    for arrow in arrows {
        draw_arrow(&painter, &geo, *arrow);
    }

    // Peça arrastada por cima de tudo.
    if let (Some(sq), Some(p)) = (state.dragging, cursor)
        && let Some(piece) = pos.board().piece_at(sq)
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let top = ui
            .ctx()
            .layer_painter(egui::LayerId::new(egui::Order::Tooltip, response.id));
        draw_piece(&top, piece, p, geo.square);
    }

    if let Some((from, to)) = state.promotion {
        return promotion_picker(ui, state, pos, &legal, &geo, &response, from, to);
    }

    handle_input(state, pos, &legal, &geo, &response)
}

/// Moldura de madeira com as coordenadas (A–H, 1–8).
fn draw_frame(painter: &egui::Painter, geo: &Geometry, outer: Rect, margin: f32) {
    let board = geo.board;
    painter.rect_filled(outer, 4.0, theme::board::FRAME);
    let coord_font = FontId::proportional(margin * 0.6);
    for i in 0..8u32 {
        let file_sq = geo.square_rect(Square::from_coords(File::new(i), Rank::First));
        let rank_sq = geo.square_rect(Square::from_coords(File::A, Rank::new(i)));
        painter.text(
            pos2(file_sq.center().x, board.max.y + margin * 0.5),
            Align2::CENTER_CENTER,
            File::new(i).char().to_ascii_uppercase(),
            coord_font.clone(),
            theme::board::COORD,
        );
        painter.text(
            pos2(board.min.x - margin * 0.5, rank_sq.center().y),
            Align2::CENTER_CENTER,
            Rank::new(i).char(),
            coord_font.clone(),
            theme::board::COORD,
        );
    }
}

/// Peças oferecidas na promoção, na ordem exibida (da casa de promoção para o centro).
const PROMOTION_ROLES: [Role; 4] = [Role::Queen, Role::Knight, Role::Rook, Role::Bishop];

/// Casas ocupadas pelo seletor: a casa de promoção e as três seguintes na mesma
/// coluna, em direção ao centro do tabuleiro (vale também com o tabuleiro girado).
fn promotion_squares(to: Square) -> [(Role, Square); 4] {
    let file = to.file();
    let rank_at = |i: u32| {
        if to.rank() == Rank::Eighth {
            Rank::new(7 - i)
        } else {
            Rank::new(i)
        }
    };
    let mut out = [(Role::Queen, to); 4];
    for (i, (slot, role)) in (0u32..).zip(out.iter_mut().zip(PROMOTION_ROLES)) {
        *slot = (role, Square::from_coords(file, rank_at(i)));
    }
    out
}

/// Desenha o seletor de promoção e trata a escolha. Clique fora ou `Esc` cancela.
#[expect(
    clippy::too_many_arguments,
    reason = "contexto de desenho do tabuleiro"
)]
fn promotion_picker(
    ui: &egui::Ui,
    state: &mut BoardState,
    pos: &Chess,
    legal: &shakmaty::MoveList,
    geo: &Geometry,
    response: &egui::Response,
    from: Square,
    to: Square,
) -> Option<Move> {
    // Mesma camada do tabuleiro, desenhado por último: fica acima das peças,
    // mas abaixo de janelas abertas.
    let painter = ui.painter_at(geo.board);
    painter.rect_filled(geo.board, 0.0, theme::board::PROMOTION_DIM);

    let hovered = ui.ctx().pointer_hover_pos().and_then(|p| geo.square_at(p));
    let choices = promotion_squares(to);
    for (role, sq) in choices {
        let rect = geo.square_rect(sq);
        let bg = if hovered == Some(sq) {
            theme::board::PROMOTION_HOVER
        } else {
            theme::board::PROMOTION_BG
        };
        painter.rect_filled(rect, 0.0, theme::board::PROMOTION_SQUARE);
        painter.circle_filled(rect.center(), geo.square * 0.46, bg);
        let piece = Piece {
            color: pos.turn(),
            role,
        };
        draw_piece(&painter, piece, rect.center(), geo.square);
    }
    if hovered.is_some_and(|h| choices.iter().any(|(_, sq)| *sq == h)) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.promotion = None;
        return None;
    }
    if !response.clicked() {
        return None;
    }
    state.promotion = None;
    let clicked = response
        .interact_pointer_pos()
        .and_then(|p| geo.square_at(p))?;
    let (role, _) = choices.into_iter().find(|(_, sq)| *sq == clicked)?;
    legal
        .iter()
        .find(|m| m.from() == Some(from) && m.to() == to && m.promotion() == Some(role))
        .copied()
}

fn handle_input(
    state: &mut BoardState,
    pos: &Chess,
    legal: &shakmaty::MoveList,
    geo: &Geometry,
    response: &egui::Response,
) -> Option<Move> {
    let own_piece = |sq: Square| {
        pos.board()
            .piece_at(sq)
            .is_some_and(|p| p.color == pos.turn())
    };

    if response.drag_started()
        && let Some(sq) = response
            .interact_pointer_pos()
            .and_then(|p| geo.square_at(p))
        && own_piece(sq)
    {
        state.dragging = Some(sq);
        state.selected = Some(sq);
    }

    if response.drag_stopped()
        && let Some(from) = state.dragging.take()
    {
        let target = response
            .interact_pointer_pos()
            .and_then(|p| geo.square_at(p));
        if let Some(to) = target {
            return apply_target(state, find_move(legal, from, to));
        }
        return None;
    }

    if response.clicked()
        && let Some(sq) = response
            .interact_pointer_pos()
            .and_then(|p| geo.square_at(p))
    {
        if let Some(from) = state.selected
            && let Some(target) = find_move(legal, from, sq)
        {
            return apply_target(state, Some(target));
        }
        state.selected = if own_piece(sq) && state.selected != Some(sq) {
            Some(sq)
        } else {
            None
        };
    }
    None
}

/// Executa o lance ou abre o seletor de promoção.
fn apply_target(state: &mut BoardState, target: Option<MoveTarget>) -> Option<Move> {
    match target? {
        MoveTarget::Move(m) => {
            state.selected = None;
            Some(m)
        }
        MoveTarget::Promotion { from, to } => {
            state.selected = None;
            state.promotion = Some((from, to));
            None
        }
    }
}

/// Resultado de soltar/clicar uma peça em uma casa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MoveTarget {
    Move(Move),
    /// Promoção: a peça ainda precisa ser escolhida.
    Promotion {
        from: Square,
        to: Square,
    },
}

/// Casa onde o lance "termina" visualmente (para roque, a casa final do rei).
fn display_target(m: Move) -> Square {
    match m.to_uci(CastlingMode::Standard) {
        UciMove::Normal { to, .. } => to,
        _ => m.to(),
    }
}

/// Encontra o lance legal `from → to`. Aceita roque clicando na casa final do rei
/// ou na torre. Em promoções, devolve [`MoveTarget::Promotion`] para o usuário
/// escolher a peça.
fn find_move(legal: &shakmaty::MoveList, from: Square, to: Square) -> Option<MoveTarget> {
    let first = *legal
        .iter()
        .find(|m| m.from() == Some(from) && (display_target(**m) == to || m.to() == to))?;
    if first.is_promotion() {
        Some(MoveTarget::Promotion { from, to })
    } else {
        Some(MoveTarget::Move(first))
    }
}

fn piece_glyphs(role: Role) -> (char, char) {
    // (glifo preenchido, glifo vazado)
    match role {
        Role::King => ('♚', '♔'),
        Role::Queen => ('♛', '♕'),
        Role::Rook => ('♜', '♖'),
        Role::Bishop => ('♝', '♗'),
        Role::Knight => ('♞', '♘'),
        Role::Pawn => ('♟', '♙'),
    }
}

fn draw_piece(painter: &egui::Painter, piece: Piece, center: Pos2, square: f32) {
    let font = FontId::new(square * 0.82, FontFamily::Name(PIECE_FONT.into()));
    let (filled, outline) = piece_glyphs(piece.role);
    let center = center + vec2(0.0, square * 0.02);
    match piece.color {
        Color::White => {
            // Silhueta branca + contorno com os detalhes internos.
            painter.text(
                center,
                Align2::CENTER_CENTER,
                filled,
                font.clone(),
                egui::Color32::WHITE,
            );
            painter.text(
                center,
                Align2::CENTER_CENTER,
                outline,
                font,
                egui::Color32::BLACK,
            );
        }
        Color::Black => {
            // Halo claro sutil para destacar a peça preta nas casas escuras.
            let halo = egui::Color32::from_rgba_premultiplied(255, 255, 255, 60);
            for d in [
                vec2(1.0, 0.0),
                vec2(-1.0, 0.0),
                vec2(0.0, 1.0),
                vec2(0.0, -1.0),
            ] {
                painter.text(
                    center + d,
                    Align2::CENTER_CENTER,
                    filled,
                    font.clone(),
                    halo,
                );
            }
            painter.text(
                center,
                Align2::CENTER_CENTER,
                filled,
                font,
                egui::Color32::BLACK,
            );
        }
    }
}

fn draw_arrow(painter: &egui::Painter, geo: &Geometry, arrow: Arrow) {
    let a = geo.square_rect(arrow.from).center();
    let b = geo.square_rect(arrow.to).center();
    let dir = (b - a).normalized();
    let width = geo.square * 0.14;
    let head_len = geo.square * 0.38;
    let head_w = geo.square * 0.32;
    let shaft_end = b - dir * head_len;
    let normal = vec2(-dir.y, dir.x);

    painter.line_segment([a, shaft_end], Stroke::new(width, theme::board::ARROW));
    painter.add(Shape::convex_polygon(
        vec![b, shaft_end + normal * head_w, shaft_end - normal * head_w],
        theme::board::ARROW,
        Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legal(fen: &str) -> (Chess, shakmaty::MoveList) {
        let pos = ic_core::fen::parse_fen(fen).unwrap();
        let moves = pos.legal_moves();
        (pos, moves)
    }

    #[test]
    fn promotion_requires_choice() {
        let (_, moves) = legal("8/4P3/8/8/8/8/k7/4K3 w - - 0 1");
        assert_eq!(
            find_move(&moves, Square::E7, Square::E8),
            Some(MoveTarget::Promotion {
                from: Square::E7,
                to: Square::E8
            })
        );
    }

    #[test]
    fn capture_promotion_requires_choice() {
        let (_, moves) = legal("3r4/4P3/8/8/8/8/k7/4K3 w - - 0 1");
        assert!(matches!(
            find_move(&moves, Square::E7, Square::D8),
            Some(MoveTarget::Promotion { .. })
        ));
    }

    #[test]
    fn normal_move_and_castling() {
        let (_, moves) = legal("4k3/8/8/8/8/8/4P3/4K2R w K - 0 1");
        assert!(matches!(
            find_move(&moves, Square::E2, Square::E4),
            Some(MoveTarget::Move(_))
        ));
        // Roque clicando na casa final do rei ou na torre.
        for to in [Square::G1, Square::H1] {
            let Some(MoveTarget::Move(m)) = find_move(&moves, Square::E1, to) else {
                panic!("roque esperado");
            };
            assert!(m.is_castle());
        }
        assert_eq!(find_move(&moves, Square::E2, Square::E5), None);
    }

    #[test]
    fn picker_squares_go_toward_center() {
        let white = promotion_squares(Square::E8);
        assert_eq!(
            white.map(|(_, sq)| sq),
            [Square::E8, Square::E7, Square::E6, Square::E5]
        );
        assert_eq!(white[0].0, Role::Queen);
        let black = promotion_squares(Square::A1);
        assert_eq!(
            black.map(|(_, sq)| sq),
            [Square::A1, Square::A2, Square::A3, Square::A4]
        );
    }
}
