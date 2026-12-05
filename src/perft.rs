use crate::{board::Board, context::Ctx, movegen::{generate_legal_moves, moves::MoveList}};

/// Counts the leaf nodes of the legal move tree up to `depth`.
/// Uses bulk counting: at depth 1 the moves are counted instead of being played.
pub fn perft(ctx: &Ctx, board: &mut Board, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }

    let mut moves = MoveList::default();
    generate_legal_moves(ctx, board, &mut moves);

    if depth == 1 {
        return moves.len as u64;
    }

    let mut nodes = 0;
    for &mv in &moves.moves[..moves.len] {
        let state = board.make_move(mv);
        nodes += perft(ctx, board, depth - 1);
        board.unmake_move(mv, state);
    }
    nodes
}

/// Perft split by root move, e.g. for comparing against another engine's `go perft`.
pub fn perft_divide(ctx: &Ctx, board: &mut Board, depth: u32) -> Vec<(String, u64)> {
    let mut moves = MoveList::default();
    generate_legal_moves(ctx, board, &mut moves);

    let mut result = Vec::with_capacity(moves.len);
    for &mv in &moves.moves[..moves.len] {
        let state = board.make_move(mv);
        let nodes = if depth > 1 { perft(ctx, board, depth - 1) } else { 1 };
        board.unmake_move(mv, state);
        result.push((mv.to_uci(), nodes));
    }
    result
}
