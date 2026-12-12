//! NNUE evaluation, used in place of the handcrafted evaluation when the engine is built
//! with `--features nnue`.
//!
//! The network has the simple architecture of the bullet trainer (see trainer/):
//! (768 -> HIDDEN)x2 -> 1 with SCReLU activation, where the output layer has one set of
//! weights per output bucket (by the number of pieces). The 768 inputs are the pieces on their
//! squares, seen from both sides: each side has its own hidden layer ("accumulator"), in
//! which its own pieces come first and the board is mirrored vertically for Black. The
//! accumulators are updated incrementally along the search path (AccumulatorStack).

use crate::{board::{castling_rook_squares, mailbox_piece, Board}, constants::*, movegen::moves::Move};

/// Size of the hidden layer; must match the trained network (trainer/src/main.rs).
pub const HIDDEN: usize = 256;
/// Number of output buckets, chosen by the number of pieces on the board; must match the
/// trained network (trainer/src/main.rs).
pub const OUTPUT_BUCKETS: usize = 8;
/// Quantisation of the feature weights and biases.
const QA: i32 = 255;
/// Quantisation of the output weights.
const QB: i32 = 64;
/// Centipawns per unit of the network output (the eval scale of the training).
const SCALE: i32 = 400;

const INPUTS: usize = 768;

/// The hidden layer of one side; a column of the feature weights has the same shape.
#[derive(Clone, Copy)]
#[repr(C, align(64))]
pub struct Accumulator {
    vals: [i16; HIDDEN],
}

/// The quantised network as bullet writes it (quantised.bin): little-endian i16 values,
/// padded to a multiple of 64 bytes, which the alignment of Accumulator reproduces.
#[repr(C)]
pub struct Network {
    /// One column per input feature; quantised by QA.
    feature_weights: [Accumulator; INPUTS],
    /// Quantised by QA.
    feature_bias: Accumulator,
    /// Per output bucket: the weights of the side to move first, then those of the other
    /// side; quantised by QB.
    output_weights: [[i16; 2 * HIDDEN]; OUTPUT_BUCKETS],
    /// Per output bucket; quantised by QA * QB.
    output_bias: [i16; OUTPUT_BUCKETS],
}

/// The network built into the engine. Does not compile if the file does not match the
/// architecture above (the sizes differ).
#[cfg(feature = "nnue")]
pub static NETWORK: Network = unsafe { std::mem::transmute(*include_bytes!("../nets/nnue.bin")) };

/// Input index of a piece seen from White: white pieces first.
#[inline(always)]
fn white_index(color: Color, piece: PieceType, sq: usize) -> usize {
    color * 384 + piece * 64 + sq
}

/// The same input seen from Black: colors swapped and the board mirrored vertically.
#[inline(always)]
fn black_index(white_index: usize) -> usize {
    ((white_index + 384) % INPUTS) ^ 56
}

#[inline(always)]
fn index(perspective: Color, white_index: usize) -> usize {
    if perspective == WHITE { white_index } else { black_index(white_index) }
}

impl Network {
    /// The hidden layer of `perspective`, computed from scratch.
    fn refresh(&self, board: &Board, perspective: Color) -> Accumulator {
        let mut acc = self.feature_bias;
        for color in [WHITE, BLACK] {
            for piece in PAWN..=KING {
                let mut bb = board.pieces[color][piece];
                while bb != 0 {
                    let sq = bb.trailing_zeros() as usize;
                    bb &= bb - 1;
                    let column = &self.feature_weights[index(perspective, white_index(color, piece, sq))];
                    for (v, &w) in acc.vals.iter_mut().zip(&column.vals) {
                        *v = v.wrapping_add(w);
                    }
                }
            }
        }
        acc
    }

    /// Evaluation in centipawns from the hidden layers of the side to move and the other side.
    #[inline(always)]
    fn output(&self, us: &Accumulator, them: &Accumulator, bucket: usize) -> i32 {
        let weights = &self.output_weights[bucket];
        let sum = screlu_dot(us, &weights[..HIDDEN]) + screlu_dot(them, &weights[HIDDEN..]);
        let eval = (sum / QA + i32::from(self.output_bias[bucket])) * SCALE / (QA * QB);
        // Keep clear of mate scores.
        eval.clamp(-(MATE - MAX_PLY) + 1, MATE - MAX_PLY - 1)
    }
}

/// The output bucket of a position, as bullet's MaterialCount computes it: by the number of
/// pieces on the board (kings included), from 2 to 32.
#[inline(always)]
fn output_bucket(board: &Board) -> usize {
    (board.occupied.count_ones() as usize - 2) / 32usize.div_ceil(OUTPUT_BUCKETS)
}

/// The sum of screlu(x) * w over the hidden layer, with screlu(x) = clamp(x, 0, QA)^2.
/// Computed as (v * w) * v with v = clamp(x, 0, QA): v * w fits in an i16, as training
/// clips the weights to |w| <= 1.98 (127 after quantisation), so the compiler can use
/// 16-bit multiplies.
#[inline(always)]
fn screlu_dot(acc: &Accumulator, weights: &[i16]) -> i32 {
    let mut sum = 0i32;
    for (&x, &w) in acc.vals.iter().zip(weights) {
        let v = x.clamp(0, QA as i16);
        sum += i32::from(v.wrapping_mul(w)) * i32::from(v);
    }
    sum
}

/// out = input + added - removed, in one pass.
#[inline(always)]
fn add_sub(out: &mut Accumulator, input: &Accumulator, add: &Accumulator, sub: &Accumulator) {
    for i in 0..HIDDEN {
        out.vals[i] = input.vals[i].wrapping_add(add.vals[i]).wrapping_sub(sub.vals[i]);
    }
}

#[inline(always)]
fn add_sub_sub(out: &mut Accumulator, input: &Accumulator, add: &Accumulator, sub1: &Accumulator, sub2: &Accumulator) {
    for i in 0..HIDDEN {
        out.vals[i] = input.vals[i].wrapping_add(add.vals[i]).wrapping_sub(sub1.vals[i]).wrapping_sub(sub2.vals[i]);
    }
}

#[inline(always)]
fn add_add_sub_sub(out: &mut Accumulator, input: &Accumulator, add1: &Accumulator, add2: &Accumulator, sub1: &Accumulator, sub2: &Accumulator) {
    for i in 0..HIDDEN {
        out.vals[i] = input.vals[i].wrapping_add(add1.vals[i]).wrapping_add(add2.vals[i])
            .wrapping_sub(sub1.vals[i]).wrapping_sub(sub2.vals[i]);
    }
}

/// The inputs a move turns on and off, seen from White (see white_index).
#[derive(Clone, Copy, Default)]
struct Delta {
    add: [u16; 2],
    sub: [u16; 2],
    adds: u8,
    subs: u8,
}

impl Delta {
    #[inline(always)]
    fn add(&mut self, index: usize) {
        self.add[self.adds as usize] = index as u16;
        self.adds += 1;
    }

    #[inline(always)]
    fn sub(&mut self, index: usize) {
        self.sub[self.subs as usize] = index as u16;
        self.subs += 1;
    }
}

#[derive(Clone, Copy)]
struct Entry {
    /// Hidden layers by side (White, Black); valid only once `computed`.
    acc: [Accumulator; 2],
    /// Changes from the entry below.
    delta: Delta,
    computed: bool,
}

/// The hidden layers of the positions on the current search path. A move only records
/// which inputs it changes; the hidden layers are computed when a position is evaluated,
/// so positions that are never evaluated (TT cutoffs, cached evaluations) cost nothing.
pub struct AccumulatorStack {
    entries: Vec<Entry>,
    top: usize,
}

impl Default for AccumulatorStack {
    fn default() -> Self {
        Self::new()
    }
}

impl AccumulatorStack {
    pub fn new() -> Self {
        let empty = Entry { acc: [Accumulator { vals: [0; HIDDEN] }; 2], delta: Delta::default(), computed: false };
        // A search path is at most MAX_PLY moves long.
        Self { entries: vec![empty; MAX_PLY as usize + 1], top: 0 }
    }

    /// Starts a new search path at `board`.
    pub fn reset(&mut self, net: &Network, board: &Board) {
        self.top = 0;
        let root = &mut self.entries[0];
        root.acc = [net.refresh(board, WHITE), net.refresh(board, BLACK)];
        root.computed = true;
    }

    /// Records the changes of `mv`; call it before `board.make_move(mv)`.
    #[inline(always)]
    pub fn push(&mut self, board: &Board, mv: Move) {
        let us = board.side_to_move;
        let from = mv.from();
        let to = mv.to();
        let piece = mailbox_piece(board.mailbox[from]);

        let mut delta = Delta::default();
        delta.sub(white_index(us, piece, from));
        delta.add(white_index(us, if mv.is_promotion() { mv.promoted() } else { piece }, to));
        if mv.is_en_passant() {
            let captured_sq = if us == WHITE { to - 8 } else { to + 8 };
            delta.sub(white_index(us ^ 1, PAWN, captured_sq));
        } else if mv.is_capture() {
            delta.sub(white_index(us ^ 1, mv.captured(), to));
        } else if mv.is_castling() {
            let (rook_from, rook_to) = castling_rook_squares(to);
            delta.sub(white_index(us, ROOK, rook_from));
            delta.add(white_index(us, ROOK, rook_to));
        }

        self.top += 1;
        let entry = &mut self.entries[self.top];
        entry.delta = delta;
        entry.computed = false;
    }

    /// Takes back the last `push`; call it with `board.unmake_move`.
    #[inline(always)]
    pub fn pop(&mut self) {
        self.top -= 1;
    }

    /// Evaluation in centipawns of `board`, the position on top, from the view of its side to move.
    #[inline(always)]
    pub fn evaluate(&mut self, net: &Network, board: &Board) -> i32 {
        self.compute(net);
        let acc = &self.entries[self.top].acc;
        let us = board.side_to_move;
        net.output(&acc[us], &acc[us ^ 1], output_bucket(board))
    }

    /// Computes the hidden layers up to the top, from the last computed entry on.
    fn compute(&mut self, net: &Network) {
        let mut first = self.top;
        while !self.entries[first].computed {
            first -= 1;
        }
        for i in first + 1..=self.top {
            let (below, rest) = self.entries.split_at_mut(i);
            let previous = &below[i - 1];
            let entry = &mut rest[0];
            let d = entry.delta;
            for perspective in [WHITE, BLACK] {
                let column = |white_index: u16| &net.feature_weights[index(perspective, white_index as usize)];
                let (out, input) = (&mut entry.acc[perspective], &previous.acc[perspective]);
                match (d.adds, d.subs) {
                    (1, 1) => add_sub(out, input, column(d.add[0]), column(d.sub[0])),
                    (1, 2) => add_sub_sub(out, input, column(d.add[0]), column(d.sub[0]), column(d.sub[1])),
                    _ => add_add_sub_sub(out, input, column(d.add[0]), column(d.add[1]), column(d.sub[0]), column(d.sub[1])),
                }
            }
            entry.computed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{context::Ctx, movegen::{generate_legal_moves, moves::MoveList}};
    use rand::{rngs::StdRng, Rng, SeedableRng};

    /// A network with random weights in the ranges of a trained one.
    fn random_network(seed: u64) -> Box<Network> {
        let mut rng = StdRng::seed_from_u64(seed);
        // SAFETY: all-zero bytes are a valid Network (it holds only integers).
        let mut net: Box<Network> = unsafe { Box::new_zeroed().assume_init() };
        for column in net.feature_weights.iter_mut() {
            column.vals.iter_mut().for_each(|v| *v = rng.random_range(-100..=100));
        }
        net.feature_bias.vals.iter_mut().for_each(|v| *v = rng.random_range(-50..=150));
        net.output_weights.iter_mut().flatten().for_each(|v| *v = rng.random_range(-127..=127));
        net.output_bias.iter_mut().for_each(|v| *v = rng.random_range(-2000..=2000));
        net
    }

    fn fresh_eval(net: &Network, board: &Board) -> i32 {
        let mut stack = AccumulatorStack::new();
        stack.reset(net, board);
        stack.evaluate(net, board)
    }

    /// screlu_dot needs |w| <= 127 (see there).
    #[cfg(feature = "nnue")]
    #[test]
    fn embedded_network_has_clipped_output_weights() {
        assert!(NETWORK.output_weights.iter().flatten().all(|w| w.abs() <= 127));
    }

    #[test]
    fn output_buckets_cover_all_piece_counts() {
        assert_eq!(output_bucket(&Board::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1")), 0);
        assert_eq!(output_bucket(&Board::startpos()), OUTPUT_BUCKETS - 1);
    }

    #[test]
    fn network_has_the_size_of_the_bullet_file() {
        let values = INPUTS * HIDDEN + HIDDEN + OUTPUT_BUCKETS * (2 * HIDDEN + 1);
        assert_eq!(std::mem::size_of::<Network>(), (2 * values).div_ceil(64) * 64);
    }

    /// The inputs as bullet's Chess768 computes them: the board is first made relative to
    /// the side to move (colors swapped and ranks mirrored if Black is to move), then
    /// stm = [0, 384][color] + 64 * piece + sq and ntm = [384, 0][color] + 64 * piece + (sq ^ 56).
    fn bullet_inputs(board: &Board) -> (Vec<usize>, Vec<usize>) {
        let (mut stm, mut ntm) = (Vec::new(), Vec::new());
        for color in [WHITE, BLACK] {
            for piece in PAWN..=KING {
                let mut bb = board.pieces[color][piece];
                while bb != 0 {
                    let mut sq = bb.trailing_zeros() as usize;
                    bb &= bb - 1;
                    let mut c = color;
                    if board.side_to_move == BLACK {
                        c ^= 1;
                        sq ^= 56;
                    }
                    stm.push([0, 384][c] + 64 * piece + sq);
                    ntm.push([384, 0][c] + 64 * piece + (sq ^ 56));
                }
            }
        }
        (stm, ntm)
    }

    #[test]
    fn inputs_match_bullet_chess768() {
        let net = random_network(1);
        for fen in [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 b - - 0 1",
        ] {
            let board = Board::from_fen(fen);
            let us = board.side_to_move;
            let mut stack = AccumulatorStack::new();
            stack.reset(&net, &board);
            let (stm, ntm) = bullet_inputs(&board);
            for (inputs, acc) in [(stm, &stack.entries[0].acc[us]), (ntm, &stack.entries[0].acc[us ^ 1])] {
                let mut expected = net.feature_bias;
                for i in inputs {
                    for (v, &w) in expected.vals.iter_mut().zip(&net.feature_weights[i].vals) {
                        *v = v.wrapping_add(w);
                    }
                }
                assert_eq!(expected.vals, acc.vals, "{fen}");
            }
        }
    }

    #[test]
    fn mirrored_position_has_the_same_eval() {
        let net = random_network(2);
        let fen = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        let mirrored = "r3k2r/pppbbppp/2n2q1P/1P2p3/3pn3/BN2PNP1/P1PPQPB1/R3K2R b KQkq - 0 1";
        assert_eq!(fresh_eval(&net, &Board::from_fen(fen)), fresh_eval(&net, &Board::from_fen(mirrored)));
    }

    /// Random games: after every move (and after taking moves back), the incrementally
    /// updated evaluation equals one computed from scratch.
    #[test]
    fn incremental_updates_match_refresh() {
        let ctx = Ctx::init();
        let net = random_network(3);
        let mut rng = StdRng::seed_from_u64(4);
        for fen in [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1",
        ] {
            for _ in 0..20 {
                let mut board = Board::from_fen(fen);
                let mut stack = AccumulatorStack::new();
                stack.reset(&net, &board);
                let mut played = Vec::new();
                for ply in 0..60 {
                    let mut moves = MoveList::default();
                    generate_legal_moves(&ctx, &board, &mut moves);
                    if moves.len == 0 {
                        break;
                    }
                    let mv = moves.moves[rng.random_range(0..moves.len)];
                    stack.push(&board, mv);
                    played.push((mv, board.make_move(mv)));
                    // Leave some positions unevaluated, to test the lazy updates.
                    if ply % 3 != 1 {
                        assert_eq!(stack.evaluate(&net, &board), fresh_eval(&net, &board), "{board}");
                    }
                }
                while let Some((mv, state)) = played.pop() {
                    board.unmake_move(mv, state);
                    stack.pop();
                    if played.len() % 4 == 0 {
                        assert_eq!(stack.evaluate(&net, &board), fresh_eval(&net, &board), "{board}");
                    }
                }
            }
        }
    }
}
