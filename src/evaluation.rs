mod eval_score;
mod masks;
mod params;

pub use eval_score::EvalScore;
pub use params::PARAMS;

use crate::{board::Board, constants::*, context::Ctx, movegen::attacks::{KING_ATTACKS, KNIGHT_ATTACKS, PAWN_ATTACKS}};
use masks::*;

/// The game phase goes from MAX_PHASE (all pieces on the board) down to 0 (pawn endgame).
pub const MAX_PHASE: i32 = 24;
const PHASE_WEIGHT: [i32; 6] = [0, 1, 1, 2, 4, 0];

/// The evaluation is multiplied by scale / FULL_SCALE (drawish endgames are scaled down).
pub const FULL_SCALE: i32 = 128;
/// Material in pawns, for recognizing drawish endgames.
const MATERIAL: [i32; 6] = [1, 3, 3, 5, 9, 0];
const LIGHT_SQUARES: u64 = 0x55AA_55AA_55AA_55AA;

/// All weights of the evaluation, by name. `EvalParams` holds the weights; a `Trace`
/// counts how often each weight was used in a position (White minus Black), which is
/// what the tuner needs: the evaluation is the sum of weight * count.
///
/// Only `T`s and arrays of `T`, so with repr(C) the struct is also a flat `[T]` (see `as_slice`).
/// Arrays indexed by rank use the rank from the pawn owner's view (0 = own back rank).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EvalTerms<T> {
    pub piece_value: [T; 6],
    /// Laid out as seen from White, a8 first.
    pub psqt: [[T; 64]; 6],

    /// Pawn without enemy pawns in front of it on its own or an adjacent file.
    pub passed_pawn: [T; 8],
    /// Per square of distance between the own king and the square in front of a passed pawn.
    pub passed_own_king_distance: [T; 8],
    /// Per square of distance between the enemy king and the square in front of a passed pawn.
    pub passed_enemy_king_distance: [T; 8],
    /// Pawn without own pawns on the adjacent files.
    pub isolated_pawn: T,
    /// Pawn with an own pawn in front of it on the same file.
    pub doubled_pawn: T,
    /// Pawn protected by an own pawn or with an own pawn next to it.
    pub connected_pawn: [T; 8],

    /// By the number of squares a piece attacks that are neither occupied by own
    /// pieces nor attacked by enemy pawns.
    pub knight_mobility: [T; 9],
    pub bishop_mobility: [T; 14],
    pub rook_mobility: [T; 15],
    pub queen_mobility: [T; 28],
    pub bishop_pair: T,
    /// Rook on a file without pawns.
    pub rook_open_file: T,
    /// Rook on a file without own pawns, but with enemy pawns.
    pub rook_semi_open_file: T,

    /// Per square around the enemy king attacked by a piece of this type, if at least
    /// two pieces attack the squares around the king.
    pub king_zone_attack: [T; 6],
    /// Own pawns in front of the king on its own and the adjacent files:
    /// [one rank ahead, two ranks ahead].
    pub pawn_shield: [T; 2],
    /// King on a file without own pawns.
    pub king_open_file: T,

    /// Bonus for the side to move.
    pub tempo: T,
}

pub type EvalParams = EvalTerms<EvalScore>;
pub type Trace = EvalTerms<i16>;

impl<T> EvalTerms<T> {
    pub const LEN: usize = size_of::<Self>() / size_of::<T>();

    pub fn as_slice(&self) -> &[T] {
        // SAFETY: repr(C) struct of arrays of T: no padding, LEN consecutive Ts.
        unsafe { std::slice::from_raw_parts(self as *const Self as *const T, Self::LEN) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        // SAFETY: see as_slice.
        unsafe { std::slice::from_raw_parts_mut(self as *mut Self as *mut T, Self::LEN) }
    }
}

impl Trace {
    pub fn new() -> Self {
        // SAFETY: all fields are integers, for which zero is valid.
        unsafe { std::mem::zeroed() }
    }
}

/// Material + piece-square value of a piece on a square, from White's view (negative
/// for Black). The board keeps the sum over all pieces up to date in make_move.
pub static PSQT: [[[EvalScore; 64]; 6]; 2] = build_psqt();

const fn build_psqt() -> [[[EvalScore; 64]; 6]; 2] {
    let mut table = [[[EvalScore::ZERO; 64]; 6]; 2];
    let mut piece = 0;
    while piece < 6 {
        let value = PARAMS.piece_value[piece];
        let mut sq = 0;
        while sq < 64 {
            // The tables are laid out from White's view with a8 first (index 0),
            // squares are numbered from a1 = 0, so White's squares are flipped.
            let white = PARAMS.psqt[piece][sq ^ 56];
            let black = PARAMS.psqt[piece][sq];
            table[WHITE][piece][sq] = EvalScore { mg: value.mg + white.mg, eg: value.eg + white.eg };
            table[BLACK][piece][sq] = EvalScore { mg: -(value.mg + black.mg), eg: -(value.eg + black.eg) };
            sq += 1;
        }
        piece += 1;
    }
    table
}

/// Cache of the pawn structure evaluation: most positions of a search share their pawns.
pub struct PawnTable {
    entries: Vec<PawnEntry>,
}

#[derive(Clone, Copy, Default)]
struct PawnEntry {
    key: u64,
    /// Score of the pawn structure terms from White's view.
    score: EvalScore,
    /// Passed pawns of both colors.
    passed: u64,
}

const PAWN_TABLE_SIZE: usize = 1 << 14;

impl PawnTable {
    pub fn new() -> Self {
        // Key 0 (no pawns) with score 0 and no passed pawns is a correct entry.
        Self { entries: vec![PawnEntry::default(); PAWN_TABLE_SIZE] }
    }
}

/// Result of `Evaluation::trace`.
pub struct TracedEval {
    /// The evaluation from White's view.
    pub score: i32,
    pub phase: i32,
    pub scale: i32,
    pub trace: Trace,
}

pub struct Evaluation;

impl Evaluation {
    /// Static evaluation in centipawns from the view of the side to move.
    pub fn evaluate(ctx: &Ctx, board: &Board, pawn_table: &mut PawnTable) -> i32 {
        let (score, _, _) = Evaluator::<false> { ctx, board, score: EvalScore::ZERO, pawn_table: Some(pawn_table), trace: None }.run();
        if board.side_to_move == WHITE { score } else { -score }
    }

    /// The evaluation together with the count of every weight used (for tuning).
    pub fn trace(ctx: &Ctx, board: &Board) -> TracedEval {
        let mut trace = Trace::new();
        let (score, phase, scale) = Evaluator::<true> { ctx, board, score: EvalScore::ZERO, pawn_table: None, trace: Some(&mut trace) }.run();
        TracedEval { score, phase, scale, trace }
    }

    /// Blends the middlegame and endgame score by game phase and applies the scale.
    #[inline(always)]
    pub fn taper(score: EvalScore, phase: i32, scale: i32) -> i32 {
        (score.mg * phase + score.eg * (MAX_PHASE - phase)) / MAX_PHASE * scale / FULL_SCALE
    }

    /// Material and piece-square sum of all pieces, computed from scratch
    /// (when a board is set up; make_move updates it incrementally).
    pub fn psqt(pieces: &[[u64; 6]; 2]) -> EvalScore {
        let mut score = EvalScore::ZERO;
        for color in 0..2 {
            for piece in 0..6 {
                let mut bb = pieces[color][piece];
                while bb != 0 {
                    let sq = bb.trailing_zeros() as usize;
                    bb &= bb - 1;
                    score += PSQT[color][piece][sq];
                }
            }
        }
        score
    }

    pub fn game_phase(board: &Board) -> i32 {
        let mut phase = 0;
        for color in 0..2 {
            for piece in KNIGHT..=QUEEN {
                phase += PHASE_WEIGHT[piece] * board.pieces[color][piece].count_ones() as i32;
            }
        }
        phase.min(MAX_PHASE)
    }
}

/// Adds the weight `PARAMS.<path>` `count` times for `color` (subtracted for Black)
/// and, when tracing, counts it.
macro_rules! term {
    ($ev:ident, $color:expr, $count:expr, $($path:tt)+) => {{
        let n: i32 = if $color == WHITE { $count } else { -($count) };
        $ev.score += PARAMS.$($path)+ * n;
        if TRACE {
            if let Some(trace) = $ev.trace.as_mut() {
                trace.$($path)+ += n as i16;
            }
        }
    }};
}

/// One evaluation. With TRACE = false all trace code is compiled out.
struct Evaluator<'a, const TRACE: bool> {
    ctx: &'a Ctx,
    board: &'a Board,
    /// Sum of all terms from White's view.
    score: EvalScore,
    /// None when tracing: the trace needs every term counted.
    pawn_table: Option<&'a mut PawnTable>,
    trace: Option<&'a mut Trace>,
}

impl<const TRACE: bool> Evaluator<'_, TRACE> {
    /// Returns the evaluation from White's view, the game phase and the scale.
    fn run(mut self) -> (i32, i32, i32) {
        if TRACE {
            self.trace_psqt();
        }
        self.score += self.board.psqt;

        self.pawn_structure();
        self.pieces(WHITE);
        self.pieces(BLACK);
        self.king_shelter(WHITE);
        self.king_shelter(BLACK);
        term!(self, self.board.side_to_move, 1, tempo);

        let phase = Evaluation::game_phase(self.board);
        let scale = self.scale();
        (Evaluation::taper(self.score, phase, scale), phase, scale)
    }

    /// How much of the evaluation the stronger side can turn into a win.
    fn scale(&self) -> i32 {
        let pieces = &self.board.pieces;
        let strong = if self.score.eg >= 0 { WHITE } else { BLACK };
        let weak = strong ^ 1;
        let material = |color: Color| -> i32 {
            (KNIGHT..=QUEEN).map(|piece| MATERIAL[piece] * pieces[color][piece].count_ones() as i32).sum()
        };

        if pieces[strong][PAWN] == 0 {
            let (strong_material, weak_material) = (material(strong), material(weak));
            // A lone minor piece, or two knights against a bare king, cannot force mate.
            let only_knights = pieces[strong][BISHOP] | pieces[strong][ROOK] | pieces[strong][QUEEN] == 0;
            if strong_material <= MATERIAL[BISHOP]
                || (only_knights && strong_material <= 2 * MATERIAL[KNIGHT] && weak_material == 0 && pieces[weak][PAWN] == 0)
            {
                return 0;
            }
            // At most a minor piece ahead without pawns (rook vs minor, rook + minor vs rook): mostly a draw.
            if strong_material - weak_material <= MATERIAL[BISHOP] {
                return FULL_SCALE / 8;
            }
        }

        // Only opposite-colored bishops and pawns: mostly a draw even with a pawn or two more.
        let others = |color: Color| pieces[color][KNIGHT] | pieces[color][ROOK] | pieces[color][QUEEN];
        let (white_bishops, black_bishops) = (pieces[WHITE][BISHOP], pieces[BLACK][BISHOP]);
        if others(WHITE) | others(BLACK) == 0
            && white_bishops.count_ones() == 1
            && black_bishops.count_ones() == 1
            && ((white_bishops & LIGHT_SQUARES == 0) != (black_bishops & LIGHT_SQUARES == 0))
        {
            return FULL_SCALE / 2;
        }

        FULL_SCALE
    }

    fn pieces(&mut self, us: Color) {
        let them = us ^ 1;
        let board = self.board;
        let magic = &self.ctx.magic;
        let occupied = board.occupied;
        let own_pawns = board.pieces[us][PAWN];
        let enemy_pawns = board.pieces[them][PAWN];
        // Squares a piece can usefully go to.
        let mobility_area = !board.by_color[us] & !pawn_attacks(them, enemy_pawns);

        let enemy_king = board.pieces[them][KING].trailing_zeros() as usize;
        let king_zone = KING_ATTACKS[enemy_king] | (1u64 << enemy_king);
        let mut king_attackers = 0;
        // Squares around the enemy king attacked, by piece type.
        let mut king_zone_attacks = [0; 6];
        let mut attack_king = |piece: PieceType, attacks: u64| {
            let hits = (attacks & king_zone).count_ones() as i32;
            if hits > 0 {
                king_attackers += 1;
                king_zone_attacks[piece] += hits;
            }
        };

        let mut bb = board.pieces[us][KNIGHT];
        while bb != 0 {
            let sq = bb.trailing_zeros() as usize;
            bb &= bb - 1;
            let attacks = KNIGHT_ATTACKS[sq];
            attack_king(KNIGHT, attacks);
            let mobility = (attacks & mobility_area).count_ones() as usize;
            term!(self, us, 1, knight_mobility[mobility]);
        }

        let bishops = board.pieces[us][BISHOP];
        if bishops.count_ones() >= 2 {
            term!(self, us, 1, bishop_pair);
        }
        let mut bb = bishops;
        while bb != 0 {
            let sq = bb.trailing_zeros() as usize;
            bb &= bb - 1;
            let attacks = magic.bishop_attacks(sq, occupied);
            attack_king(BISHOP, attacks);
            let mobility = (attacks & mobility_area).count_ones() as usize;
            term!(self, us, 1, bishop_mobility[mobility]);
        }

        let mut bb = board.pieces[us][ROOK];
        while bb != 0 {
            let sq = bb.trailing_zeros() as usize;
            bb &= bb - 1;
            let attacks = magic.rook_attacks(sq, occupied);
            attack_king(ROOK, attacks);
            let mobility = (attacks & mobility_area).count_ones() as usize;
            term!(self, us, 1, rook_mobility[mobility]);

            if FILE[sq] & own_pawns == 0 {
                if FILE[sq] & enemy_pawns == 0 {
                    term!(self, us, 1, rook_open_file);
                } else {
                    term!(self, us, 1, rook_semi_open_file);
                }
            }
        }

        let mut bb = board.pieces[us][QUEEN];
        while bb != 0 {
            let sq = bb.trailing_zeros() as usize;
            bb &= bb - 1;
            let attacks = magic.queen_attacks(sq, occupied);
            attack_king(QUEEN, attacks);
            let mobility = (attacks & mobility_area).count_ones() as usize;
            term!(self, us, 1, queen_mobility[mobility]);
        }

        // A single attacker is rarely dangerous.
        if king_attackers >= 2 {
            for piece in KNIGHT..=QUEEN {
                if king_zone_attacks[piece] > 0 {
                    term!(self, us, king_zone_attacks[piece], king_zone_attack[piece]);
                }
            }
        }
    }

    fn king_shelter(&mut self, us: Color) {
        let king = self.board.pieces[us][KING].trailing_zeros() as usize;
        let own_pawns = self.board.pieces[us][PAWN];
        let files = FILE[king] | ADJACENT_FILES[king];
        let rank = relative_rank(us, king);

        for ahead in 1..=2 {
            if rank + ahead <= 7 {
                let shield_rank = if us == WHITE { rank + ahead } else { 7 - rank - ahead };
                let shield = (own_pawns & files & (RANK_1 << (8 * shield_rank))).count_ones() as i32;
                if shield > 0 {
                    term!(self, us, shield, pawn_shield[ahead - 1]);
                }
            }
        }

        if FILE[king] & own_pawns == 0 {
            term!(self, us, 1, king_open_file);
        }
    }

    /// Pawn structure terms (from the pawn table if possible), then the passed pawn
    /// terms that depend on the kings.
    fn pawn_structure(&mut self) {
        let passed = match self.pawn_table.take() {
            Some(table) => {
                let key = self.board.pawn_key;
                let entry = &mut table.entries[key as usize & (PAWN_TABLE_SIZE - 1)];
                if entry.key == key {
                    self.score += entry.score;
                } else {
                    let before = self.score;
                    let passed = self.pawns(WHITE) | self.pawns(BLACK);
                    *entry = PawnEntry { key, score: self.score - before, passed };
                }
                let passed = entry.passed;
                self.pawn_table = Some(table);
                passed
            }
            None => self.pawns(WHITE) | self.pawns(BLACK),
        };
        self.passed_pawns(WHITE, passed);
        self.passed_pawns(BLACK, passed);
    }

    fn passed_pawns(&mut self, us: Color, passed: u64) {
        let own_king = self.board.pieces[us][KING].trailing_zeros() as usize;
        let enemy_king = self.board.pieces[us ^ 1][KING].trailing_zeros() as usize;
        let mut bb = passed & self.board.pieces[us][PAWN];
        while bb != 0 {
            let sq = bb.trailing_zeros() as usize;
            bb &= bb - 1;
            let rank = relative_rank(us, sq);
            let stop = if us == WHITE { sq + 8 } else { sq - 8 };
            term!(self, us, distance(own_king, stop), passed_own_king_distance[rank]);
            term!(self, us, distance(enemy_king, stop), passed_enemy_king_distance[rank]);
        }
    }

    /// Terms that depend only on the pawns. Returns the passed pawns of `us`.
    fn pawns(&mut self, us: Color) -> u64 {
        let them = us ^ 1;
        let own_pawns = self.board.pieces[us][PAWN];
        let enemy_pawns = self.board.pieces[them][PAWN];
        let mut passed = 0;

        let mut bb = own_pawns;
        while bb != 0 {
            let sq = bb.trailing_zeros() as usize;
            bb &= bb - 1;
            let rank = relative_rank(us, sq);

            if ADJACENT_FILES[sq] & own_pawns == 0 {
                term!(self, us, 1, isolated_pawn);
            }

            let doubled = FORWARD_FILE[us][sq] & own_pawns != 0;
            if doubled {
                term!(self, us, 1, doubled_pawn);
            }

            // Protected by a pawn, or a pawn next to it on the same rank.
            let neighbors = PAWN_ATTACKS[them][sq] | (ADJACENT_FILES[sq] & RANKS[sq]);
            if neighbors & own_pawns != 0 {
                term!(self, us, 1, connected_pawn[rank]);
            }

            // Of doubled pawns only the front one counts as passed.
            if !doubled && PASSED_SPAN[us][sq] & enemy_pawns == 0 {
                term!(self, us, 1, passed_pawn[rank]);
                passed |= 1u64 << sq;
            }
        }
        passed
    }

    /// The material and piece-square part comes from the incrementally updated
    /// `board.psqt`; for the trace its terms are counted here.
    fn trace_psqt(&mut self) {
        let Some(trace) = self.trace.as_mut() else { return };
        for color in 0..2 {
            let n = if color == WHITE { 1 } else { -1 };
            for piece in 0..6 {
                let mut bb = self.board.pieces[color][piece];
                while bb != 0 {
                    let sq = bb.trailing_zeros() as usize;
                    bb &= bb - 1;
                    let index = if color == WHITE { sq ^ 56 } else { sq };
                    trace.piece_value[piece] += n;
                    trace.psqt[piece][index] += n;
                }
            }
        }
    }
}
