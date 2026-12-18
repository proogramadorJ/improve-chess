//! Widget do tabuleiro: desenho, seleção e lances por clique ou arraste.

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
}

impl BoardState {
    pub fn new(flipped: bool) -> Self {
        Self {
            flipped,
            ..Self::default()
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.dragging = None;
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

/// Desenha o tabuleiro. Retorna o lance feito pelo usuário, se houver.
pub fn show(
    ui: &mut egui::Ui,
    state: &mut BoardState,
    pos: &Chess,
    last_move: Option<UciMove>,
    arrows: &[Arrow],
) -> Option<Move> {
    let avail = ui.available_size();
    let side = avail.x.min(avail.y).max(200.0);
    let (outer, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
    let margin = (side * 0.04).max(14.0);
    let board = outer.shrink(margin);
    let geo = Geometry {
        board,
        square: board.width() / 8.0,
        flipped: state.flipped,
    };
    let painter = ui.painter_at(outer);

    // Moldura e coordenadas.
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

    handle_input(state, pos, &legal, &geo, &response)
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
        if let Some(to) = target
            && let Some(m) = find_move(legal, from, to)
        {
            state.selected = None;
            return Some(m);
        }
        return None;
    }

    if response.clicked()
        && let Some(sq) = response
            .interact_pointer_pos()
            .and_then(|p| geo.square_at(p))
    {
        if let Some(from) = state.selected
            && let Some(m) = find_move(legal, from, sq)
        {
            state.selected = None;
            return Some(m);
        }
        state.selected = if own_piece(sq) && state.selected != Some(sq) {
            Some(sq)
        } else {
            None
        };
    }
    None
}

/// Casa onde o lance "termina" visualmente (para roque, a casa final do rei).
fn display_target(m: Move) -> Square {
    match m.to_uci(CastlingMode::Standard) {
        UciMove::Normal { to, .. } => to,
        _ => m.to(),
    }
}

/// Encontra o lance legal `from → to`. Aceita roque clicando na casa final do rei
/// ou na torre. Promoções escolhem a dama (TODO: diálogo de promoção).
fn find_move(legal: &shakmaty::MoveList, from: Square, to: Square) -> Option<Move> {
    let mut candidates = legal
        .iter()
        .filter(|m| m.from() == Some(from) && (display_target(**m) == to || m.to() == to));
    let first = *candidates.next()?;
    if first.is_promotion() {
        return legal
            .iter()
            .find(|m| m.from() == Some(from) && m.to() == to && m.promotion() == Some(Role::Queen))
            .copied();
    }
    Some(first)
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
