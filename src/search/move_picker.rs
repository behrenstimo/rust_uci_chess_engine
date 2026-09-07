use crate::{
    board::{mailbox_piece, Board},
    constants::*,
    context::Ctx,
    movegen::{
        attacks::{KING_ATTACKS, KNIGHT_ATTACKS, PAWN_ATTACKS},
        moves::{Move, MoveList},
    },
};

pub struct SearchHeuristics {
    pub killers: [[Move; 2]; MAX_PLY as usize],
    pub history: [[[i32; 64]; 6]; 2],
    pub countermoves: Vec<Move>,
    // [previous piece][previous destination][side][piece][destination]
    pub continuation: Vec<i16>,
    pub capture_history: [[[i32; 64]; 6]; 6],
}

impl SearchHeuristics {
    pub fn new() -> Self {
        Self {
            killers: [[Move::NULL; 2]; MAX_PLY as usize],
            history: [[[0; 64]; 6]; 2],
            countermoves: vec![Move::NULL; 1 << 16],
            continuation: vec![0; 6 * 64 * 2 * 6 * 64],
            capture_history: [[[0; 64]; 6]; 6],
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Stage {
    TtMove,
    GoodCaptures,
    Killer1,
    Killer2,
    Countermove,
    Quiets,
    BadCaptures,
    Done,
}

#[derive(Copy, Clone)]
struct ScoredMove {
    mv: Move,
    score: i32,
}

impl ScoredMove {
    const EMPTY: Self = Self {
        mv: Move::NULL,
        score: NO_SCORE,
    };
}

pub struct MovePicker {
    tt_move: Move,
    killers: [Move; 2],
    countermove: Move,
    stage: Stage,
    good_captures: [ScoredMove; MAX_MOVES],
    good_capture_len: usize,
    good_capture_idx: usize,
    quiets: [ScoredMove; MAX_MOVES],
    quiet_len: usize,
    quiet_idx: usize,
    bad_captures: [ScoredMove; MAX_MOVES],
    bad_capture_len: usize,
    bad_capture_idx: usize,
}

impl MovePicker {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        ctx: &Ctx,
        board: &Board,
        moves: &MoveList,
        tt_move: Move,
        killers: [Move; 2],
        countermove: Move,
        previous_move: Move,
        history: &[[[i32; 64]; 6]; 2],
        continuation: &[i16],
        capture_history: &[[[i32; 64]; 6]; 6],
    ) -> Self {
        let mut picker = Self {
            tt_move: legal_or_null(moves, tt_move),
            killers,
            countermove: legal_or_null(moves, countermove),
            stage: Stage::TtMove,
            good_captures: [ScoredMove::EMPTY; MAX_MOVES],
            good_capture_len: 0,
            good_capture_idx: 0,
            quiets: [ScoredMove::EMPTY; MAX_MOVES],
            quiet_len: 0,
            quiet_idx: 0,
            bad_captures: [ScoredMove::EMPTY; MAX_MOVES],
            bad_capture_len: 0,
            bad_capture_idx: 0,
        };

        for killer in &mut picker.killers {
            if !move_exists(moves, *killer)
                || killer.is_capture()
                || killer.is_promotion()
                || *killer == picker.tt_move
            {
                *killer = Move::NULL;
            }
        }
        if picker.killers[0] == picker.killers[1] {
            picker.killers[1] = Move::NULL;
        }
        if picker.countermove == picker.tt_move
            || picker.countermove == picker.killers[0]
            || picker.countermove == picker.killers[1]
            || picker.countermove.is_capture()
            || picker.countermove.is_promotion()
        {
            picker.countermove = Move::NULL;
        }

        let side = board.side_to_move;
        let previous = if previous_move == Move::NULL {
            None
        } else {
            Some((
                mailbox_piece(board.mailbox[previous_move.to()]),
                previous_move.to(),
            ))
        };

        for mv in moves.moves[..moves.len].iter().copied() {
            if mv == picker.tt_move {
                continue;
            }
            let moving_piece = mailbox_piece(board.mailbox[mv.from()]);
            if mv.is_capture() || mv.is_promotion() {
                let see_score = see(ctx, board, mv);
                let mut score = see_score;
                if mv.is_capture() {
                    score += capture_history[moving_piece][mv.captured()][mv.to()];
                }
                if mv.is_promotion() {
                    score += PROMOTION_BONUS + PIECE_VALUE[mv.promoted()];
                }
                let (list, len) = if mv.is_promotion() || see_score >= 0 {
                    (&mut picker.good_captures, &mut picker.good_capture_len)
                } else {
                    (&mut picker.bad_captures, &mut picker.bad_capture_len)
                };
                list[*len] = ScoredMove { mv, score };
                *len += 1;
            } else if mv != picker.killers[0] && mv != picker.killers[1] && mv != picker.countermove
            {
                let continuation_score = previous.map_or(0, |(piece, to)| {
                    continuation[continuation_index(piece, to, side, moving_piece, mv.to())] as i32
                });
                picker.quiets[picker.quiet_len] = ScoredMove {
                    mv,
                    score: history[side][moving_piece][mv.to()] + continuation_score,
                };
                picker.quiet_len += 1;
            }
        }
        picker
    }

    pub fn next(&mut self) -> Option<Move> {
        loop {
            match self.stage {
                Stage::TtMove => {
                    self.stage = Stage::GoodCaptures;
                    if self.tt_move != Move::NULL {
                        return Some(self.tt_move);
                    }
                }
                Stage::GoodCaptures => {
                    if let Some(mv) = next_scored(
                        &mut self.good_captures,
                        &mut self.good_capture_idx,
                        self.good_capture_len,
                    ) {
                        return Some(mv);
                    } else {
                        self.stage = Stage::Killer1;
                    }
                }
                Stage::Killer1 => {
                    self.stage = Stage::Killer2;
                    if self.killers[0] != Move::NULL {
                        return Some(self.killers[0]);
                    }
                }
                Stage::Killer2 => {
                    self.stage = Stage::Countermove;
                    if self.killers[1] != Move::NULL {
                        return Some(self.killers[1]);
                    }
                }
                Stage::Countermove => {
                    self.stage = Stage::Quiets;
                    if self.countermove != Move::NULL {
                        return Some(self.countermove);
                    }
                }
                Stage::Quiets => {
                    if let Some(mv) =
                        next_scored(&mut self.quiets, &mut self.quiet_idx, self.quiet_len)
                    {
                        return Some(mv);
                    } else {
                        self.stage = Stage::BadCaptures;
                    }
                }
                Stage::BadCaptures => {
                    if let Some(mv) = next_scored(
                        &mut self.bad_captures,
                        &mut self.bad_capture_idx,
                        self.bad_capture_len,
                    ) {
                        return Some(mv);
                    } else {
                        self.stage = Stage::Done;
                    }
                }
                Stage::Done => return None,
            }
        }
    }
}

fn see(ctx: &Ctx, board: &Board, mv: Move) -> i32 {
    if !mv.is_capture() {
        return 0;
    }
    let us = board.side_to_move;
    let them = us ^ 1;
    let to = mv.to();
    let from = mv.from();
    let mut pieces = board.pieces;
    let mut occupied = board.occupied;
    let moving_piece = mailbox_piece(board.mailbox[from]);
    let placed_piece = if mv.is_promotion() {
        mv.promoted()
    } else {
        moving_piece
    };
    let captured_square = if mv.is_en_passant() {
        if us == WHITE {
            to - 8
        } else {
            to + 8
        }
    } else {
        to
    };
    let captured_piece = if mv.is_en_passant() {
        PAWN
    } else {
        mv.captured()
    };
    let mut gain = [0i32; 32];
    gain[0] = PIECE_VALUE[captured_piece]
        + if mv.is_promotion() {
            PIECE_VALUE[placed_piece] - PIECE_VALUE[PAWN]
        } else {
            0
        };

    pieces[us][moving_piece] &= !(1u64 << from);
    pieces[them][captured_piece] &= !(1u64 << captured_square);
    pieces[us][placed_piece] |= 1u64 << to;
    occupied &= !(1u64 << from);
    occupied &= !(1u64 << captured_square);
    occupied |= 1u64 << to;

    let mut side = them;
    let mut occupant_side = us;
    let mut occupant_piece = placed_piece;
    let mut depth = 0usize;
    while depth + 1 < gain.len() {
        let attackers = attackers_to(ctx, &pieces, to, occupied, side);
        let Some((attacker_square, attacker_piece)) =
            least_valuable_attacker(attackers, &pieces[side])
        else {
            break;
        };
        depth += 1;
        gain[depth] = PIECE_VALUE[occupant_piece] - gain[depth - 1];
        pieces[occupant_side][occupant_piece] &= !(1u64 << to);
        pieces[side][attacker_piece] &= !(1u64 << attacker_square);
        pieces[side][attacker_piece] |= 1u64 << to;
        occupied &= !(1u64 << attacker_square);
        occupant_side = side;
        occupant_piece = attacker_piece;
        side ^= 1;
    }
    while depth > 0 {
        depth -= 1;
        gain[depth] = -(-gain[depth]).max(gain[depth + 1]);
    }
    gain[0]
}

fn attackers_to(
    ctx: &Ctx,
    pieces: &[[u64; 6]; 2],
    square: usize,
    occupied: u64,
    side: usize,
) -> u64 {
    let bishops = pieces[side][BISHOP] | pieces[side][QUEEN];
    let rooks = pieces[side][ROOK] | pieces[side][QUEEN];
    pieces[side][PAWN] & PAWN_ATTACKS[side ^ 1][square]
        | pieces[side][KNIGHT] & KNIGHT_ATTACKS[square]
        | bishops & ctx.magic.bishop_attacks(square, occupied)
        | rooks & ctx.magic.rook_attacks(square, occupied)
        | pieces[side][KING] & KING_ATTACKS[square]
}

fn least_valuable_attacker(attackers: u64, pieces: &[u64; 6]) -> Option<(usize, usize)> {
    for piece in PAWN..=KING {
        let candidates = attackers & pieces[piece];
        if candidates != 0 {
            return Some((candidates.trailing_zeros() as usize, piece));
        }
    }
    None
}

#[inline(always)]
fn next_scored(moves: &mut [ScoredMove; MAX_MOVES], index: &mut usize, len: usize) -> Option<Move> {
    if *index >= len {
        return None;
    }
    let mut best = *index;
    for candidate in *index + 1..len {
        if moves[candidate].score > moves[best].score {
            best = candidate;
        }
    }
    moves.swap(*index, best);
    let mv = moves[*index].mv;
    *index += 1;
    Some(mv)
}

#[inline(always)]
fn legal_or_null(moves: &MoveList, mv: Move) -> Move {
    if move_exists(moves, mv) {
        mv
    } else {
        Move::NULL
    }
}

#[inline(always)]
fn move_exists(moves: &MoveList, target: Move) -> bool {
    target != Move::NULL && moves.moves[..moves.len].contains(&target)
}

#[inline(always)]
pub(crate) fn continuation_index(
    previous_piece: usize,
    previous_to: usize,
    side: usize,
    piece: usize,
    to: usize,
) -> usize {
    ((((previous_piece * 64 + previous_to) * 2 + side) * 6 + piece) * 64) + to
}
